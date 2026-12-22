#![allow(clippy::too_many_arguments)]
#![allow(clippy::type_complexity)]

use std::{cmp::Reverse, collections::BinaryHeap, time::Duration};

use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::*;
use bevy_persistent::Persistent;
use rand::Rng;

use crate::{
    config::{GameOptions, GameScore},
    game::{flow_scale, GameCam},
    load::{SpiritAssets, StartAssets},
    tilemap::{
        get_neighbours, pos_to_tile, tile_to_pos, EndTile, PathTile, StartTile, TilemapLayer,
    },
    GameState,
};

const BASE_SPIRIT_SPEED: f32 = 200.;
const SPIRIT_SIZE: f32 = 50.;
pub const MAX_SPIRITS_IN_TILE: u32 = 3;

pub const INITIAL_SPAWN_TIME: Duration = Duration::from_millis(1200);
const MIN_SPAWN_TIME: Duration = Duration::from_millis(500);
const SPAWN_STEP: Duration = Duration::from_millis(5);
const BASE_END_TIME: f32 = 0.25;
const LOSE_SECONDS: f32 = 20.;
// The countdown keeps this diameter in pixels when the camera zooms out, up to a
// size in the world where it would cover the tiles around the entrance.
const COUNTDOWN_SIZE: f32 = 56.;
const COUNTDOWN_MAX_WORLD_SIZE: f32 = 160.;
const COUNTDOWN_SECONDS: f32 = 10.;
const URGENT_SECONDS: f32 = 5.;
const WARNING_COLOR: Color = Color::linear_rgb(1.0, 0.2, 0.5);

// ······
// Plugin
// ······

pub struct SpiritPlugin;

impl Plugin for SpiritPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(EndTimer::default())
            .add_systems(
                Update,
                (
                    update_reservations,
                    pathfinding,
                    next_tile_spirit,
                    spawn_spirit,
                    check_lose_count,
                    draw_countdown,
                    spirit_collision,
                    move_spirit,
                    animate_spirit,
                    integrate,
                )
                    .chain()
                    .run_if(in_state(GameState::Play)),
            )
            .add_systems(
                PostUpdate,
                clear_end_count.run_if(in_state(GameState::Play)),
            )
            .add_systems(OnEnter(GameState::End), reset_spirits);
    }
}

// ·········
// Resources
// ·········

#[derive(Resource)]
pub struct EndTimer(Timer);

impl Default for EndTimer {
    fn default() -> Self {
        Self(Timer::from_seconds(BASE_END_TIME, TimerMode::Repeating))
    }
}

// ··········
// Components
// ··········

#[derive(Component)]
pub struct Spirit {
    curr_tile: TilePos,
    next_tile: Option<TilePos>,
    next_pos: Vec2,
    vel: Vec2,
    animate_timer: Timer,
}

impl Spirit {
    pub fn new(curr_tile: TilePos, curr_pos: Vec2) -> Self {
        Self {
            curr_tile,
            next_tile: None,
            next_pos: curr_pos,
            vel: Vec2::ZERO,
            animate_timer: Timer::from_seconds(0.5, TimerMode::Repeating),
        }
    }
}

// Seconds left on the countdown of an entrance, while it is shown
#[derive(Component, Default)]
pub struct LoseText(Option<f32>);

impl StartTile {
    fn record_miss(&mut self) {
        self.lose_counter += self.spawn_timer.duration().as_secs_f32();
    }

    fn record_success(&mut self) {
        let period = self.spawn_timer.duration().as_secs_f32();
        self.lose_counter = (self.lose_counter - period).max(0.);
        let next = self.spawn_timer.duration().saturating_sub(SPAWN_STEP);
        self.spawn_timer.set_duration(next.max(MIN_SPAWN_TIME));
    }

    // Actual seconds remaining until loss if this entrance stays continuously blocked.
    pub(crate) fn time_until_loss(&self) -> f32 {
        let remaining = (LOSE_SECONDS - self.lose_counter).max(0.);
        if remaining <= 0. {
            return 0.;
        }
        let period = self.spawn_timer.duration().as_secs_f32();
        let ticks_left = (remaining / period).ceil();
        (ticks_left * period - self.spawn_timer.elapsed_secs()).max(0.)
    }
}

// ·······
// Systems
// ·······

fn reset_spirits(
    mut cmd: Commands,
    mut end_timer: ResMut<EndTimer>,
    mut spirits: Query<Entity, Or<(With<Spirit>, With<LoseText>)>>,
) {
    for entity in spirits.iter_mut() {
        cmd.entity(entity).despawn();
    }
    *end_timer = EndTimer::default();
}

fn spawn_spirit(
    mut cmd: Commands,
    time: Res<Time>,
    spirit_assets: Res<SpiritAssets>,
    mut start: Query<(&TilePos, &mut StartTile, &mut PathTile)>,
    tilemap: Query<(&TilemapLayer, &TilemapGridSize, &TilemapType, &Transform)>,
) {
    for (start_pos, mut start_tile, mut start_path) in start.iter_mut() {
        if start_tile.spawn_timer.tick(time.delta()).just_finished() {
            if !start_tile.completed_once || start_path.count >= 2 {
                start_tile.record_miss();
                continue;
            }

            for (layer, grid_size, map_type, trans) in tilemap.iter() {
                match layer {
                    TilemapLayer::RiverStix => {}
                    _ => continue,
                }

                // Calculate the spawn position
                let pos = tile_to_pos(start_pos, grid_size, map_type, trans);
                start_path.count += 1;

                // Spawn the entity at the start of the path
                cmd.spawn((
                    Sprite::from_atlas_image(
                        spirit_assets.stix.clone(),
                        TextureAtlas {
                            layout: spirit_assets.stix_layout.clone(),
                            index: (rand::random::<usize>() % 3) * 2,
                        },
                    ),
                    Transform::from_translation(pos.extend(5.)).with_scale(Vec3::splat(0.75)),
                    Spirit::new(*start_pos, pos),
                ));
                start_tile.record_success();
            }
        }
    }
}

fn check_lose_count(
    mut cmd: Commands,
    mut state: ResMut<NextState<GameState>>,
    assets: Res<StartAssets>,
    spirit_assets: Res<SpiritAssets>,
    end_timer: Res<EndTimer>,
    opts: Res<Persistent<GameOptions>>,
    mut start: Query<(&TilePos, &mut TileColor, &mut StartTile)>,
    mut text: Query<(&mut Text2d, &mut LoseText, Ref<ViewVisibility>)>,
    tilemap: Query<(&TilemapLayer, &TilemapGridSize, &TilemapType, &Transform)>,
) {
    for (pos, mut color, mut start) in start.iter_mut() {
        let lose_text = start.lose_text;

        if lose_text.is_none() {
            for (layer, grid_size, map_type, trans) in tilemap.iter() {
                match layer {
                    TilemapLayer::RiverStix => {}
                    _ => continue,
                }

                let pos = tile_to_pos(pos, grid_size, map_type, trans);
                start.lose_text = Some(
                    cmd.spawn((
                        Text2d::default(),
                        TextFont::from_font_size(34.).with_font(assets.font.clone()),
                        TextColor(Color::srgb(1., 0.96, 0.86)),
                        // Above the spirits
                        Transform::from_translation(pos.extend(10.)),
                        Visibility::Hidden,
                        LoseText::default(),
                        children![
                            (
                                countdown_disc(&spirit_assets, COUNTDOWN_SIZE),
                                Transform::from_xyz(0., 2.5, -0.2),
                            ),
                            (
                                countdown_disc(&spirit_assets, COUNTDOWN_SIZE - 8.),
                                Transform::from_xyz(0., 2.5, -0.1),
                            ),
                        ],
                    ))
                    .id(),
                );
            }
            continue;
        };

        if let Ok((mut text, mut countdown, view)) = text.get_mut(lose_text.unwrap()) {
            let remainder = start.time_until_loss();

            if remainder <= URGENT_SECONDS {
                if opts.reduce_flashing {
                    *color = TileColor(WARNING_COLOR);
                } else if end_timer.0.is_finished() {
                    *color = TileColor(if color.0 == Color::default() {
                        WARNING_COLOR
                    } else {
                        Color::default()
                    });
                }
            } else {
                *color = TileColor(Color::default());
            }

            countdown.0 =
                (start.lose_counter > 0. && remainder <= COUNTDOWN_SECONDS).then_some(remainder);
            if let Some(remainder) = countdown.0 {
                let label = (remainder.ceil() as u32).max(1).to_string();
                // Bevy skips the layout of a changed text while no text is on screen, so ask
                // for it again when this one comes into view
                if text.0 != label || view.is_changed() {
                    text.0 = label;
                }
            }
        }
        if start.lose_counter >= LOSE_SECONDS {
            state.set(GameState::End);
        }
    }
}

fn draw_countdown(
    opts: Res<Persistent<GameOptions>>,
    cam: Query<&Projection, With<GameCam>>,
    mut countdowns: Query<(&LoseText, &mut Transform, &mut Visibility, &Children)>,
    mut discs: Query<&mut Sprite>,
) {
    let zoom = match cam.single() {
        Ok(Projection::Orthographic(proj)) => proj.scale,
        _ => 1.,
    };

    for (countdown, mut trans, mut visible, children) in &mut countdowns {
        let Some(remaining) = countdown.0 else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        visible.set_if_neq(Visibility::Inherited);
        trans.scale = Vec3::splat(countdown_scale(zoom, remaining, opts.reduce_flashing));

        let urgent = remaining <= URGENT_SECONDS;
        let [edge, fill] = if urgent {
            [Color::srgb(1., 0.96, 0.86), Color::srgb(0.78, 0.08, 0.24)]
        } else {
            [Color::srgb(1., 0.48, 0.66), Color::srgb(0.08, 0.04, 0.14)]
        };
        for (disc, color) in children.iter().zip([edge, fill]) {
            if let Ok(mut disc) = discs.get_mut(disc) {
                disc.color = color;
            }
        }
    }
}

// A spirit occupies exactly one slot, on its destination while travelling and
// on its current tile while waiting. Rebuild slots after edits so cancelled
// moves and replaced tiles cannot leave queues permanently full.
fn update_reservations(
    mut spirits: Query<(&Transform, &mut Spirit)>,
    mut paths: Query<&mut PathTile>,
    starts: Query<(), With<StartTile>>,
    tilemap: Query<(
        &TilemapLayer,
        &TilemapSize,
        &TilemapGridSize,
        &TilemapType,
        &TileStorage,
        &Transform,
    )>,
) {
    for mut path in &mut paths {
        path.count = 0;
        path.cost = u32::MAX;
    }

    for (layer, size, grid, kind, storage, transform) in &tilemap {
        if !matches!(layer, TilemapLayer::RiverStix) {
            continue;
        }
        for (trans, mut spirit) in &mut spirits {
            if let Some(next) = spirit.next_tile {
                let valid = storage
                    .get(&next)
                    .is_some_and(|id| paths.contains(id) && !starts.contains(id));
                if !valid {
                    spirit.next_tile = None;
                } else if pos_to_tile(&trans.translation.xy(), size, grid, kind, transform)
                    == Some(next)
                {
                    spirit.curr_tile = next;
                    spirit.next_tile = None;
                }
            }

            let reserved = spirit.next_tile.unwrap_or(spirit.curr_tile);
            if let Some(id) = storage.get(&reserved) {
                if let Ok(mut path) = paths.get_mut(id) {
                    path.count += 1;
                }
            }
        }
    }
}

// One reverse Dijkstra search from all wells. Entering a full tile costs
// more than any simple open route, but still lets a queue form if every
// route is busy. Starts can send spirits but cannot carry through traffic.
fn pathfinding(
    tilemap: Query<(&TilemapLayer, &TilemapSize, &TileStorage)>,
    mut starts: Query<&mut StartTile>,
    ends: Query<&TilePos, With<EndTile>>,
    mut paths: Query<&mut PathTile>,
) {
    for (layer, size, storage) in &tilemap {
        if !matches!(layer, TilemapLayer::RiverStix) {
            continue;
        }
        let mut open = BinaryHeap::new();
        let entry_cost = |path: &PathTile| {
            if path.count >= MAX_SPIRITS_IN_TILE {
                size.x * size.y + 1
            } else {
                1
            }
        };
        for pos in &ends {
            let Some(id) = storage.get(pos) else { continue };
            let Ok(mut path) = paths.get_mut(id) else {
                continue;
            };
            path.cost = entry_cost(&path);
            open.push(Reverse((path.cost, pos.x, pos.y)));
        }

        while let Some(Reverse((cost, x, y))) = open.pop() {
            for next in get_neighbours(&TilePos { x, y }, size) {
                let Some(id) = storage.get(&next) else {
                    continue;
                };
                let Ok(mut path) = paths.get_mut(id) else {
                    continue;
                };
                // All incoming edges have the same weight for this tile,
                // so the first visit from the cheapest neighbour is optimal.
                if path.cost != u32::MAX {
                    continue;
                }
                path.cost = cost + entry_cost(&path);
                if let Ok(mut start) = starts.get_mut(id) {
                    start.completed_once = true;
                } else {
                    open.push(Reverse((path.cost, next.x, next.y)));
                }
            }
        }
    }
}

fn next_tile_spirit(
    mut cmd: Commands,
    mut spirits: Query<(Entity, &mut Spirit)>,
    mut paths: Query<&mut PathTile>,
    starts: Query<(), With<StartTile>>,
    ends: Query<(), With<EndTile>>,
    tilemap: Query<(
        &TilemapLayer,
        &TilemapSize,
        &TilemapGridSize,
        &TilemapType,
        &TileStorage,
        &Transform,
    )>,
) {
    for (layer, size, grid, kind, storage, transform) in &tilemap {
        if !matches!(layer, TilemapLayer::RiverStix) {
            continue;
        }
        for (entity, mut spirit) in &mut spirits {
            if spirit.next_tile.is_some() {
                continue;
            }

            let pos = spirit.curr_tile;
            let Some(current) = storage.get(&pos) else {
                continue;
            };
            spirit.next_pos = tile_to_pos(&pos, grid, kind, transform);
            if ends.contains(current) {
                continue;
            }

            let cost = paths.get(current).map_or(u32::MAX, |path| path.cost);
            let mut has_neighbour = false;
            let next = get_neighbours(&pos, size)
                .filter_map(|pos| {
                    let id = storage.get(&pos)?;
                    let path = paths.get(id).ok()?;
                    if starts.contains(id) {
                        return None;
                    }
                    has_neighbour = true;
                    (path.count < MAX_SPIRITS_IN_TILE && path.cost < cost)
                        .then_some((pos, id, path.cost, path.count))
                })
                .min_by_key(|&(_, _, cost, count)| (cost, count));

            if let Some((next, id, _, _)) = next {
                spirit.next_tile = Some(next);
                spirit.next_pos = tile_to_pos(&next, grid, kind, transform);
                paths.get_mut(id).unwrap().count += 1;
                if let Ok(mut path) = paths.get_mut(current) {
                    path.count -= 1;
                }
            } else if !has_neighbour && !paths.contains(current) {
                // The player erased the river under this spirit and all exits from it.
                cmd.entity(entity).despawn();
            }
        }
    }
}

fn clear_end_count(
    mut cmd: Commands,
    time: Res<Time>,
    mut score: ResMut<Persistent<GameScore>>,
    mut end: Query<(&mut PathTile, &TilePos), With<EndTile>>,
    spirits: Query<(Entity, &Spirit)>,
    mut timer: ResMut<EndTimer>,
) {
    let target_duration = Duration::from_secs_f32(BASE_END_TIME / flow_scale(score.score));
    if timer.0.duration() != target_duration {
        timer.0.set_duration(target_duration);
    }
    if !timer.0.tick(time.delta()).just_finished() {
        return;
    }
    for (mut end, end_pos) in end.iter_mut() {
        for (entity, spirit) in spirits.iter() {
            if spirit.curr_tile == *end_pos {
                cmd.get_entity(entity).unwrap().despawn();
                end.count = end.count.saturating_sub(1);
                score.score += 1;
                break;
            }
        }
    }
}

fn countdown_disc(assets: &SpiritAssets, size: f32) -> Sprite {
    Sprite {
        image: assets.disc.clone(),
        custom_size: Some(Vec2::splat(size)),
        ..default()
    }
}

// Cancel the zoom, so that the number is as easy to read on a large map as on a small one
fn countdown_scale(zoom: f32, remaining: f32, steady: bool) -> f32 {
    let scale = zoom.min(COUNTDOWN_MAX_WORLD_SIZE / COUNTDOWN_SIZE);
    if steady || remaining > URGENT_SECONDS {
        return scale;
    }
    // Jump on every new second and settle back
    scale * (1. + 0.25 * remaining.fract().powi(2))
}

fn frame_lerp(rate_at_60fps: f32, dt: f32) -> f32 {
    let clamped = rate_at_60fps.clamp(0.0, 1.0);
    if clamped >= 1.0 {
        1.0
    } else {
        1.0 - (1.0 - clamped).powf(dt * 60.0)
    }
}

fn move_spirit(
    time: Res<Time>,
    score: Option<Res<Persistent<GameScore>>>,
    mut spirits: Query<(&mut Spirit, &Transform)>,
) {
    let speed = BASE_SPIRIT_SPEED * flow_scale(score.map_or(0, |s| s.score));
    let alpha = frame_lerp(0.1, time.delta_secs());
    for (mut spirit, trans) in spirits.iter_mut() {
        // Move towards next tile
        let delta = spirit.next_pos - trans.translation.xy();
        let dir = delta.normalize_or_zero();
        spirit.vel = spirit
            .vel
            .lerp(dir * speed.min(delta.length_squared()), alpha);
    }
}

fn spirit_collision(
    time: Res<Time>,
    score: Option<Res<Persistent<GameScore>>>,
    mut spirits: Query<(&mut Spirit, &Transform)>,
) {
    let speed = BASE_SPIRIT_SPEED * flow_scale(score.map_or(0, |s| s.score));
    let dt = time.delta_secs();
    let mut iter = spirits.iter_combinations_mut();
    while let Some([(mut sa, ta), (mut sb, tb)]) = iter.fetch_next() {
        let delta = ta.translation.xy() - tb.translation.xy();
        let dist = delta.length();
        if dist < SPIRIT_SIZE {
            let dir = delta.normalize_or_zero();
            // Add random offset
            let r = rand::thread_rng().gen_range(-1.0..1.0);
            let dir = (dir + Vec2::new(r, r)).normalize_or_zero();
            let alpha = frame_lerp(3. / dist.max(3.), dt);
            sa.vel = sa.vel.lerp(dir * speed, alpha);
            sb.vel = sb.vel.lerp(-dir * speed, alpha);
        }
    }
}

fn integrate(mut spirits: Query<(&Spirit, &mut Transform)>, time: Res<Time>) {
    for (spirit, mut trans) in spirits.iter_mut() {
        // Ondulating motion
        let offset = (time.elapsed_secs() * 1.5).sin() * 0.05;
        let cross = spirit.vel.perp();

        // Update position
        trans.translation += (spirit.vel + cross * offset).extend(0.) * time.delta_secs();
    }
}

fn animate_spirit(time: Res<Time>, mut spirits: Query<(&mut Spirit, &mut Sprite)>) {
    for (mut spirit, mut sprite) in spirits.iter_mut() {
        if !spirit.animate_timer.tick(time.delta()).just_finished() {
            continue;
        }
        if let Some(atlas) = &mut sprite.texture_atlas {
            // The two frames of a spirit are next to each other
            atlas.index ^= 1;
        }
    }
}

#[cfg(test)]
mod tests;
