#![allow(clippy::too_many_arguments)]

use bevy::{prelude::*, render::view::RenderLayers, window::WindowResized};
use bevy_ecs_tilemap::prelude::*;
use bevy_persistent::Persistent;
use rand::Rng;

use crate::{
    config::GameScore,
    load::StartAssets,
    speed::RunAltered,
    tilemap::{
        play_to_real_size, tile_to_pos, EndTile, ForegroundTile, LevelSize, PathTile, RiverEditor,
        StartTile, TilemapLayer, TilesAvailable, MAP_SIZE,
    },
    GameState, INITIAL_RESOLUTION,
};

struct Milestones {
    opening: &'static [u32],
    interval: u32,
}

impl Milestones {
    const fn next_score(&self, spawned: usize) -> u32 {
        let last = self.opening.len() - 1;
        if spawned <= last {
            self.opening[spawned]
        } else {
            self.opening[last] + (spawned - last) as u32 * self.interval
        }
    }
}

const ENTRANCES: Milestones = Milestones {
    opening: &[
        0, 5, 25, 50, 100, 130, 160, 220, 260, 300, 400, 500, 700, 900, 1200, 1500,
    ],
    interval: 300,
};

const WELLS: Milestones = Milestones {
    opening: &[0, 70, 200, 350, 600, 1000],
    interval: 600,
};

const FLOW_RAMP_START: u32 = 1000;
const FLOW_RAMP_SPAN: f32 = 3000.0;
const FLOW_MAX_BONUS: f32 = 0.35;

/// Scales river movement and well drain rate upward after 1,000 souls so late-game
/// throughput keeps pace with escalating entrance pressure instead of stalling out.
pub fn flow_scale(score: u32) -> f32 {
    if score <= FLOW_RAMP_START {
        return 1.0;
    }
    let progress = ((score - FLOW_RAMP_START) as f32 / FLOW_RAMP_SPAN).min(1.0);
    1.0 + FLOW_MAX_BONUS * progress
}

/// Raise this whenever scoring, spawning or board rules change. It is stored with every
/// run, so an online leaderboard can avoid ranking scores from different balances together.
pub const RULES_VERSION: u32 = 1;

pub struct CharonPlugin;

impl Plugin for CharonPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(SpawnedCount::default())
            .add_systems(OnEnter(GameState::Play), init_game)
            .add_systems(
                Update,
                (
                    zoom_camera.after(crate::tilemap::edit_river),
                    spawn_start_end,
                )
                    .run_if(in_state(GameState::Play)),
            )
            .add_systems(OnExit(GameState::Play), pause_game)
            .add_systems(OnEnter(GameState::End), reset_score);
    }
}

// ·········
// Resources
// ·········

#[derive(Resource, Default)]
pub(crate) struct SpawnedCount {
    start: usize,
    end: usize,
}

// ··········
// Components
// ··········

#[derive(Component, Default)]
pub struct GameCam {
    target_zoom: f32,
}

#[derive(Component)]
pub struct TutorialText;

// ·······
// Systems
// ·······

fn init_game(mut cmd: Commands, mut cam: Query<&mut Camera, With<GameCam>>) {
    if cam.iter().count() == 0 {
        cmd.spawn((
            Camera2dBundle::default(),
            RenderLayers::layer(0),
            GameCam::default(),
        ));
    }

    for mut cam in cam.iter_mut() {
        cam.is_active = true;
    }
}

fn pause_game(mut cam: Query<&mut Camera, With<GameCam>>) {
    for mut cam in cam.iter_mut() {
        cam.is_active = false;
    }
}

pub(crate) fn reset_score(
    mut score: ResMut<Persistent<GameScore>>,
    mut count: ResMut<SpawnedCount>,
    altered: Option<Res<RunAltered>>,
    mut cam: Query<&mut GameCam>,
    mut cmd: Commands,
    hints: Query<Entity, With<TutorialText>>,
) {
    for hint in &hints {
        cmd.entity(hint).despawn_recursive();
    }
    let altered = altered.is_some_and(|altered| altered.0);
    score
        .update(|score| {
            score.last_score = score.score;
            if !altered {
                score.best_score = score.score.max(score.best_score);
            }
            score.score = 0;
        })
        .expect("Failed to update score");

    *count = SpawnedCount::default();

    for mut cam in cam.iter_mut() {
        cam.target_zoom = 0.;
    }
}

fn spawn_start_end(
    mut cmd: Commands,
    score: Res<Persistent<GameScore>>,
    assets: Res<StartAssets>,
    mut level_size: ResMut<LevelSize>,
    mut available: ResMut<TilesAvailable>,
    mut count: ResMut<SpawnedCount>,
    tilemap: Query<(
        &TilemapLayer,
        &TilemapGridSize,
        &TilemapType,
        &TileStorage,
        &Transform,
    )>,
    starts: Query<&TilePos, With<StartTile>>,
    ends: Query<&TilePos, With<EndTile>>,
    paths: Query<(), With<PathTile>>,
    mut visible: Query<&mut TileVisible>,
    mut cam: Query<&mut GameCam>,
    tutorial: Query<Entity, With<TutorialText>>,
) {
    // A replay starts at zero, and the score may have reset many menu frames ago.
    // Always place the first pair on a fresh board. Only check later milestones
    // when the score has changed since this system last ran in Play.
    if count.start != 0 && !score.is_changed() {
        return;
    }

    if score.score >= 1 {
        for entity in tutorial.iter() {
            cmd.entity(entity).despawn_recursive();
        }
    }

    let is_start = score.score >= ENTRANCES.next_score(count.start);
    let is_end = score.score >= WELLS.next_score(count.end);

    if !is_start && !is_end {
        return;
    };

    // Grow on the first entrance and every fourth entrance thereafter (up to MAP_SIZE).
    let next_start_count = count.start + usize::from(is_start);
    if is_start && (next_start_count + 3) % 4 == 0 && level_size.0.x < MAP_SIZE.x {
        level_size.0.x += 2;
        level_size.0.y += 2;
        if next_start_count > 1 {
            available.0 += 4;
        }
        if let Ok(mut cam) = cam.get_single_mut() {
            cam.target_zoom += 0.3;
        }
    }
    let (offset, size) = play_to_real_size(&level_size);
    let mut occupied: Vec<TilePos> = starts.iter().chain(ends.iter()).copied().collect();
    let river_storage = tilemap.iter().find_map(|(layer, _, _, storage, _)| {
        matches!(layer, TilemapLayer::RiverStix).then_some(storage)
    });

    let is_river = |pos: &TilePos| {
        river_storage
            .and_then(|s| s.get(pos))
            .is_some_and(|e| paths.contains(e))
    };

    let mut spawn_fun = |is_start: bool, count: &mut SpawnedCount| {
        let next_index = if is_start {
            count.start + 1
        } else {
            count.end + 1
        };

        // Get spawn position
        let spawn_pos = {
            if is_start {
                if next_index <= 1 {
                    Some(TilePos {
                        x: offset.x + 1,
                        y: offset.y + size.y / 2,
                    })
                } else {
                    get_spawn_pos(&offset, &size, &occupied, &is_river)
                }
            } else if next_index <= 1 {
                Some(TilePos {
                    x: offset.x + size.x - 2,
                    y: offset.y + size.y / 2,
                })
            } else {
                get_spawn_pos(&offset, &size, &occupied, &is_river)
            }
        };

        if let Some(pos) = spawn_pos {
            occupied.push(pos);
            if is_start {
                count.start += 1;
            } else {
                count.end += 1;
            }
            for (layer, grid_size, map_type, storage, trans) in tilemap.iter() {
                match layer {
                    // Insert the logical tile in the river
                    TilemapLayer::RiverStix => {
                        if let Some(entity) = storage.get(&pos) {
                            // Also generate tutorial text
                            let world_pos = (tile_to_pos(&pos, grid_size, map_type, trans)
                                + Vec2::new(0., 96.))
                            .extend(10.);
                            let style = TextStyle {
                                font: assets.font.clone(),
                                font_size: 32.,
                                color: Color::rgb(0.9, 0.9, 0.7),
                            };

                            if is_start {
                                cmd.entity(entity)
                                    .insert((StartTile::default(), PathTile::default()));

                                if count.start == 1 {
                                    cmd.spawn((
                                        Text2dBundle {
                                            text: Text::from_section(
                                                "Draw from here",
                                                style.clone(),
                                            ),
                                            transform: Transform::from_translation(world_pos),
                                            ..default()
                                        },
                                        TutorialText,
                                    ));
                                }
                            } else {
                                cmd.entity(entity).insert((EndTile, PathTile::default()));

                                if count.end == 1 {
                                    cmd.spawn((
                                        Text2dBundle {
                                            text: Text::from_section("to here", style),
                                            transform: Transform::from_translation(world_pos),
                                            ..default()
                                        },
                                        TutorialText,
                                    ));
                                }
                            }
                            if let Ok(mut visible) = visible.get_mut(entity) {
                                visible.0 = true;
                            }
                        }
                    }
                    // Add the graphics element to the foreground
                    TilemapLayer::Foreground => {
                        if let Some(entity) = storage.get(&pos) {
                            cmd.entity(entity).insert(if is_start {
                                ForegroundTile::Start
                            } else {
                                ForegroundTile::End
                            });
                            if let Ok(mut visible) = visible.get_mut(entity) {
                                visible.0 = true;
                            }
                        }
                    }
                    _ => continue,
                }
            }
            let start_tiles = if level_size.0.x >= 16 { 3 } else { 2 };
            available.0 += if is_start { start_tiles } else { 4 };
        }
    };

    if is_start {
        spawn_fun(true, &mut count);
    }
    if is_end {
        spawn_fun(false, &mut count);
    }
}

fn zoom_camera(
    editor: Res<RiverEditor>,
    mut cam: Query<(&mut OrthographicProjection, &GameCam)>,
    mut win: Query<&mut Window>,
    mut on_resize: EventReader<WindowResized>,
    mut base_scale: Local<f32>,
) {
    if *base_scale == 0. {
        *base_scale = 0.9;
    }

    for e in on_resize.read() {
        *base_scale = (INITIAL_RESOLUTION.x / e.width) * 0.9;
        if let Ok(mut win) = win.get_single_mut() {
            win.resolution.set(e.width, e.height);
        }
    }

    // Keep the grid under the cursor still until the player finishes a stroke.
    if editor.active() {
        return;
    }
    if let Ok((mut proj, cam)) = cam.get_single_mut() {
        proj.scale = lerp(proj.scale, *base_scale + cam.target_zoom, 0.01);
    }
}

// ·····
// Extra
// ·····

fn get_spawn_pos(
    offset: &TilemapSize,
    size: &TilemapSize,
    occupied: &[TilePos],
    is_river_world: impl Fn(&TilePos) -> bool,
) -> Option<TilePos> {
    let local_occupied: Vec<TilePos> = occupied
        .iter()
        .map(|pos| TilePos {
            x: pos.x - offset.x,
            y: pos.y - offset.y,
        })
        .collect();

    let is_clear = |p: &TilePos, min_dist: u32| {
        local_occupied
            .iter()
            .all(|occ| tile_distance(p, occ) > min_dist)
    };
    let is_river = |p: &TilePos| {
        is_river_world(&TilePos {
            x: p.x + offset.x,
            y: p.y + offset.y,
        })
    };

    // 1. Prefer the current playable border with spacing > 2.
    let mut border = Vec::new();
    for i in 0..size.x {
        border.push(TilePos { x: i, y: 0 });
        border.push(TilePos {
            x: i,
            y: size.y - 1,
        });
    }
    for i in 1..size.y.saturating_sub(1) {
        border.push(TilePos { x: 0, y: i });
        border.push(TilePos {
            x: size.x - 1,
            y: i,
        });
    }
    border.retain(|p| is_clear(p, 2));
    let candidates = if !border.is_empty() {
        border
    } else {
        // 2. Fallback to interior cells when the border fills up on very long runs,
        // preferring open tiles with spacing > 2 before touching river tiles or tighter spacing.
        let mut interior_open = Vec::new();
        let mut interior_any = Vec::new();
        for x in 0..size.x {
            for y in 0..size.y {
                let p = TilePos { x, y };
                if is_clear(&p, 2) {
                    if !is_river(&p) {
                        interior_open.push(p);
                    }
                    interior_any.push(p);
                }
            }
        }
        if !interior_open.is_empty() {
            interior_open
        } else if !interior_any.is_empty() {
            interior_any
        } else {
            let mut tight = Vec::new();
            for x in 0..size.x {
                for y in 0..size.y {
                    let p = TilePos { x, y };
                    if is_clear(&p, 1) {
                        tight.push(p);
                    }
                }
            }
            tight
        }
    };

    if candidates.is_empty() {
        return None;
    }

    let selected = candidates[rand::thread_rng().gen_range(0..candidates.len())];
    Some(TilePos {
        x: selected.x + offset.x,
        y: selected.y + offset.y,
    })
}

fn tile_distance(a: &TilePos, b: &TilePos) -> u32 {
    ((a.x as i32 - b.x as i32).abs() + (a.y as i32 - b.y as i32).abs()) as u32
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn milestones_preserve_opening_and_keep_two_to_one_cadence() {
        assert_eq!(ENTRANCES.next_score(0), 0);
        assert_eq!(WELLS.next_score(0), 0);
        assert_eq!(ENTRANCES.next_score(14), 1200);
        assert_eq!(ENTRANCES.next_score(15), 1500);
        assert_eq!(WELLS.next_score(5), 1000);
        assert_eq!(WELLS.next_score(6), 1600);

        for i in 0..20 {
            assert_eq!(ENTRANCES.next_score(15 + i), 1500 + 300 * i as u32);
            assert_eq!(WELLS.next_score(5 + i), 1000 + 600 * i as u32);
        }
    }

    #[test]
    fn flow_scale_is_flat_in_opening_and_caps_smoothly() {
        assert_eq!(flow_scale(0), 1.0);
        assert_eq!(flow_scale(1000), 1.0);
        assert!(flow_scale(2500) > 1.15 && flow_scale(2500) < 1.20);
        assert!((flow_scale(4000) - 1.35).abs() < 1e-6);
        assert!((flow_scale(10000) - 1.35).abs() < 1e-6);
    }

    #[test]
    fn spawn_pos_falls_back_to_interior_when_border_is_saturated() {
        let offset = TilemapSize { x: 0, y: 0 };
        let size = TilemapSize { x: 9, y: 9 };
        // Saturate the entire outer border so every border tile is within distance 2.
        let mut occupied = Vec::new();
        for i in (0..9).step_by(2) {
            occupied.push(TilePos { x: i, y: 0 });
            occupied.push(TilePos { x: i, y: 8 });
            occupied.push(TilePos { x: 0, y: i });
            occupied.push(TilePos { x: 8, y: i });
        }
        let pos = get_spawn_pos(&offset, &size, &occupied, |_| false)
            .expect("should fall back to an interior cell");
        assert!(pos.x > 0 && pos.x < 8 && pos.y > 0 && pos.y < 8);
        assert!(occupied.iter().all(|occ| tile_distance(&pos, occ) > 2));
    }
}
