#![allow(clippy::too_many_arguments)]
#![allow(clippy::type_complexity)]

use std::collections::HashMap;

use bevy::{input::keyboard::Key, picking::hover::Hovered, prelude::*};
use bevy_ecs_tilemap::{helpers::square_grid::neighbors::SquareDirection, prelude::*};
use bevy_persistent::Persistent;

use crate::{
    config::Keybinds,
    game::GameCam,
    input::Bind,
    load::TilemapAssets,
    spirits::{INITIAL_SPAWN_TIME, MAX_SPIRITS_IN_TILE},
    GameState,
};

mod editor;
pub(crate) use editor::{edit_river, RiverEditor};

pub const MAP_SIZE: TilemapSize = TilemapSize { x: 24, y: 19 };
const TILE_SIZE: TilemapTileSize = TilemapTileSize { x: 128., y: 128. };
const GRID_SIZE: TilemapGridSize = TilemapGridSize { x: 127.5, y: 127.5 };
// The origin of a map is the middle of its bottom left tile
const ANCHOR: TilemapAnchor = TilemapAnchor::None;
const INITIAL_TILES: u32 = 9;

// ······
// Plugin
// ······

pub struct TilePlugin;

impl Plugin for TilePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(NeedsReset)
            .init_resource::<RiverEditor>()
            .add_plugins(TilemapPlugin)
            .add_systems(
                OnEnter(GameState::Play),
                init_tilemap.run_if(resource_added::<NeedsReset>),
            )
            .add_systems(
                Update,
                (select_tile, edit_river)
                    .chain()
                    .run_if(in_state(GameState::Play)),
            )
            .add_systems(
                PostUpdate,
                (
                    autotile.run_if(resource_exists_and_changed::<TilesAvailable>),
                    highlight_tile,
                )
                    .chain()
                    .run_if(in_state(GameState::Play)),
            )
            .add_systems(
                OnExit(GameState::Play),
                |mut editor: ResMut<RiverEditor>| editor.finish(),
            )
            .add_systems(OnEnter(GameState::End), reset_tilemap);
    }
}

// ·········
// Resources
// ·········

#[derive(Resource)]
pub struct TilesAvailable(pub u32);

#[derive(Resource)]
pub struct SelectedPos(Option<TilePos>);

#[derive(Resource)]
pub struct LevelSize(pub TilemapSize);

#[derive(Resource)]
pub struct NeedsReset;

// ··········
// Components
// ··········

#[derive(Component)]
pub struct StartTile {
    pub completed_once: bool,
    pub spawn_timer: Timer,
    pub lose_counter: f32,
    pub lose_text: Option<Entity>,
}

impl Default for StartTile {
    fn default() -> Self {
        Self {
            completed_once: false,
            spawn_timer: Timer::new(INITIAL_SPAWN_TIME, TimerMode::Repeating),
            lose_counter: 0.,
            lose_text: None,
        }
    }
}

#[derive(Component)]
pub struct EndTile;

#[derive(Clone)]
pub enum PathShape {
    None,
    End,
    Straight,
    Turn,
    Junction,
    Crossing,
}

#[derive(Component, Clone)]
pub struct PathTile {
    pub cost: u32,
    pub count: u32,
    pub shape: PathShape,
    pub rot: u32,
}

impl Default for PathTile {
    fn default() -> Self {
        Self {
            cost: u32::MAX,
            count: 0,
            shape: PathShape::End,
            rot: 0,
        }
    }
}

#[derive(Component, Clone, Copy)]
pub enum TilemapLayer {
    Background,
    RiverStix,
    RiverPhlege,
    Foreground,
}
const TILEMAP_LAYERS: [TilemapLayer; 4] = [
    TilemapLayer::Background,
    TilemapLayer::RiverStix,
    TilemapLayer::RiverPhlege,
    TilemapLayer::Foreground,
];

#[derive(Component)]
pub enum ForegroundTile {
    Start,
    End,
}

// ·······
// Systems
// ·······

fn init_tilemap(mut cmd: Commands, tile_assets: Res<TilemapAssets>) {
    for (i, &layer) in TILEMAP_LAYERS.iter().enumerate() {
        let tilemap = cmd.spawn_empty().id();

        // Spawn tiles
        let mut storage = TileStorage::empty(MAP_SIZE);
        fill_tilemap(
            TilemapId(tilemap),
            MAP_SIZE,
            &mut storage,
            TileVisible(i == 0),
            &mut cmd,
        );

        // Create tilemap
        let map_type = TilemapType::default();
        cmd.entity(tilemap).insert((
            TilemapBundle {
                size: MAP_SIZE,
                tile_size: TILE_SIZE,
                grid_size: GRID_SIZE,
                map_type,
                storage,
                texture: TilemapTexture::Single(tile_assets.stix.clone()),
                anchor: ANCHOR,
                // Center the map in the world
                transform: Transform::from_xyz(
                    -((MAP_SIZE.x - 1) as f32) * GRID_SIZE.x / 2.,
                    -((MAP_SIZE.y - 1) as f32) * GRID_SIZE.y / 2.,
                    i as f32,
                ),
                ..default()
            },
            layer,
        ));
    }

    cmd.insert_resource(RiverEditor::default());
    cmd.insert_resource(TilesAvailable(INITIAL_TILES));
    cmd.insert_resource(SelectedPos(None));
    cmd.insert_resource(LevelSize(TilemapSize { x: 8, y: 3 }));
    cmd.remove_resource::<NeedsReset>();
}

fn reset_tilemap(
    mut cmd: Commands,
    tiles: Query<Entity, Or<(With<TilemapSize>, With<TilePos>, With<TileStorage>)>>,
) {
    for entity in tiles.iter() {
        if let Ok(mut entity) = cmd.get_entity(entity) {
            entity.despawn();
        }
    }
    cmd.insert_resource(NeedsReset);
}

fn select_tile(
    window: Query<&Window, With<bevy::window::PrimaryWindow>>,
    camera: Query<(&GlobalTransform, &Camera), With<GameCam>>,
    mut selected: ResMut<SelectedPos>,
    level_size: Res<LevelSize>,
    tilemap: Query<(
        &TilemapLayer,
        &TilemapSize,
        &TilemapGridSize,
        &TilemapType,
        &Transform,
    )>,
    buttons: Query<&Hovered>,
) {
    selected.0 = None;
    if buttons.iter().any(Hovered::get) {
        return;
    }
    let Ok((camera_transform, camera)) = camera.single() else {
        return;
    };
    let Some(mouse) = window
        .single()
        .ok()
        .filter(|window| window.focused)
        .and_then(Window::cursor_position)
        .and_then(|pos| camera.viewport_to_world_2d(camera_transform, pos).ok())
    else {
        return;
    };
    for (layer, size, grid, kind, transform) in &tilemap {
        if matches!(layer, TilemapLayer::RiverStix) {
            selected.0 = pos_to_tile(&mouse, size, grid, kind, transform)
                .filter(|pos| tile_in_level(pos, &level_size));
        }
    }
}

fn highlight_tile(
    mut tiles: Query<(
        &mut TileTextureIndex,
        &mut TileColor,
        &mut TileFlip,
        &TilePos,
        Option<&PathTile>,
        Option<&StartTile>,
        Has<EndTile>,
        Option<&ForegroundTile>,
    )>,
    level_size: Res<LevelSize>,
    sel_pos: Res<SelectedPos>,
    editor: Res<RiverEditor>,
    available: Res<TilesAvailable>,
    end_tiles: Query<(&TilePos, &PathTile), With<EndTile>>,
) {
    let full_exits: Vec<_> = end_tiles
        .iter()
        .filter(|(_, path)| path.count >= MAX_SPIRITS_IN_TILE)
        .map(|(pos, _)| *pos)
        .collect();

    for (mut tex, mut color, mut flip, pos, path, start, end, foreground) in tiles.iter_mut() {
        if let Some(sel_pos) = sel_pos.0 {
            if sel_pos == *pos && path.is_none() && foreground.is_none() {
                *tex = TileTextureIndex(1);
                *color = if editor.erasing() || available.0 == 0 {
                    TileColor(Color::linear_rgb(1., 0.48, 0.62))
                } else {
                    TileColor::default()
                };
                continue;
            }
        }

        if !tile_in_level(pos, &level_size) {
            *color = TileColor(Color::linear_rgb(0.2, 0.1, 0.35));
            continue;
        }

        if start.is_some() {
            *tex = TileTextureIndex(9);
            continue;
        }

        *color = TileColor::default();

        if let Some(fg) = foreground {
            match fg {
                ForegroundTile::Start => {
                    *tex = TileTextureIndex(12);
                }
                ForegroundTile::End => {
                    *tex = TileTextureIndex(11);
                    if full_exits.contains(pos) {
                        *color = TileColor(Color::linear_rgb(1.0, 0.4, 0.6));
                    }
                }
            }
            continue;
        }

        if let Some(path) = path {
            *tex = match path.shape {
                PathShape::None if end => TileTextureIndex(0),
                // An isolated river still costs a tile. Make it visible until connected.
                PathShape::None => {
                    *color = TileColor(Color::linear_rgb(0.35, 1., 0.65));
                    TileTextureIndex(1)
                }
                PathShape::End => TileTextureIndex(4),
                PathShape::Straight => TileTextureIndex(2),
                PathShape::Turn => TileTextureIndex(6),
                PathShape::Junction => TileTextureIndex(8),
                PathShape::Crossing => TileTextureIndex(9),
            };
            *flip = flip_from_rotation(path.rot);
        } else {
            *tex = TileTextureIndex(0);
        }
    }
}

fn autotile(
    tilemap: Query<(&TilemapLayer, &TilemapSize, &TileStorage)>,
    mut paths: Query<(&TilePos, &mut PathTile)>,
) {
    for (layer, size, storage) in tilemap.iter() {
        match layer {
            TilemapLayer::RiverStix => {}
            _ => continue,
        }

        let mut path_shapes = HashMap::new();

        for (pos, _) in paths.iter() {
            let neighbours = get_neighbours(pos, size)
                .filter_map(|pos| storage.get(&pos))
                .filter_map(|entity| {
                    if let Ok((pos, _)) = paths.get(entity) {
                        Some(pos)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();

            // Get the shape of the path
            let shape = match neighbours.len() {
                1 => PathShape::End,
                2 => {
                    if neighbours[0].x == neighbours[1].x || neighbours[0].y == neighbours[1].y {
                        PathShape::Straight
                    } else {
                        PathShape::Turn
                    }
                }
                3 => PathShape::Junction,
                4 => PathShape::Crossing,
                _ => PathShape::None,
            };

            // Get the rotation
            let rot = match shape {
                PathShape::End => {
                    if neighbours.is_empty() || neighbours[0].x < pos.x {
                        0
                    } else if neighbours[0].x > pos.x {
                        2
                    } else if neighbours[0].y < pos.y {
                        1
                    } else {
                        3
                    }
                }
                PathShape::Straight => {
                    if neighbours[0].x == neighbours[1].x {
                        1
                    } else {
                        0
                    }
                }
                PathShape::Turn => {
                    if neighbours[0].x < neighbours[1].x {
                        if neighbours[0].y > neighbours[1].y {
                            1
                        } else {
                            0
                        }
                    } else if neighbours[0].y > neighbours[1].y {
                        2
                    } else {
                        3
                    }
                }
                PathShape::Junction => {
                    if neighbours[0].y == neighbours[1].y {
                        if neighbours[0].y < neighbours[2].y {
                            0
                        } else {
                            2
                        }
                    } else if neighbours[0].x < neighbours[2].x {
                        1
                    } else {
                        3
                    }
                }
                _ => 0,
            };

            path_shapes.insert(*pos, (shape, rot));
        }

        for (pos, mut path) in paths.iter_mut() {
            let (shape, rot) = path_shapes.get(pos).unwrap();

            path.shape = shape.clone();
            path.rot = *rot;
        }
    }
}

// ·····
// Extra
// ·····

const DIRECTIONS: [SquareDirection; 4] = [
    // DONT CHANGE THE ORDER, BREAKS AUTOTILING
    SquareDirection::West,
    SquareDirection::East,
    SquareDirection::North,
    SquareDirection::South,
];

pub fn get_neighbours(pos: &TilePos, size: &TilemapSize) -> impl Iterator<Item = TilePos> {
    let (pos, size) = (*pos, *size);
    DIRECTIONS
        .iter()
        .filter_map(move |direction| pos.diamond_offset(direction, &size))
}

pub fn pos_to_tile(
    pos: &Vec2,
    map_size: &TilemapSize,
    grid_size: &TilemapGridSize,
    map_type: &TilemapType,
    trans: &Transform,
) -> Option<TilePos> {
    let pos = Vec4::new(pos.x, pos.y, 0., 1.);
    let pos_in_map = trans.to_matrix().inverse() * pos;
    TilePos::from_world_pos(
        &pos_in_map.xy(),
        map_size,
        grid_size,
        &TILE_SIZE,
        map_type,
        &ANCHOR,
    )
}

pub fn tile_to_pos(
    tile: &TilePos,
    grid_size: &TilemapGridSize,
    map_type: &TilemapType,
    trans: &Transform,
) -> Vec2 {
    let pos = tile
        .center_in_world(&MAP_SIZE, grid_size, &TILE_SIZE, map_type, &ANCHOR)
        .extend(0.)
        .extend(1.);
    let pos_in_map = trans.to_matrix() * pos;
    pos_in_map.xy()
}

pub fn flip_from_rotation(rot: u32) -> TileFlip {
    match rot {
        1 => TileFlip {
            x: false,
            y: true,
            d: true,
        },
        2 => TileFlip {
            x: true,
            y: true,
            d: false,
        },
        3 => TileFlip {
            x: true,
            y: false,
            d: true,
        },
        _ => TileFlip {
            x: false,
            y: false,
            d: false,
        },
    }
}

pub fn play_to_real_size(play_size: &LevelSize) -> (TilemapSize, TilemapSize) {
    (
        TilemapSize {
            x: (MAP_SIZE.x - play_size.0.x) / 2,
            y: (MAP_SIZE.y - play_size.0.y) / 2,
        },
        play_size.0,
    )
}

pub fn tile_in_level(pos: &TilePos, level_size: &LevelSize) -> bool {
    let (offset, _) = play_to_real_size(level_size);
    pos.x >= offset.x
        && pos.x < offset.x + level_size.0.x
        && pos.y >= offset.y
        && pos.y < offset.y + level_size.0.y
}

pub fn fill_tilemap(
    tilemap_id: TilemapId,
    size: TilemapSize,
    storage: &mut TileStorage,
    visible: TileVisible,
    commands: &mut Commands,
) {
    commands.entity(tilemap_id.0).with_children(|parent| {
        for x in 0..size.x {
            for y in 0..size.y {
                let tile_pos = TilePos { x, y };
                let tile_entity = parent
                    .spawn(TileBundle {
                        position: tile_pos,
                        tilemap_id,
                        visible,
                        ..Default::default()
                    })
                    .id();
                storage.set(&tile_pos, tile_entity);
            }
        }
    });
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::{
        config::{GameScore, StorageFormat},
        game::{CharonPlugin, TutorialText},
        load::StartAssets,
    };

    fn enter(app: &mut App, state: GameState) {
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(state);
        app.update();
        app.update();
    }

    #[track_caller]
    fn assert_fresh_board(world: &mut World) {
        assert_eq!(world.query::<&StartTile>().iter(world).count(), 1);
        assert_eq!(world.query::<&EndTile>().iter(world).count(), 1);
        assert_eq!(world.query::<&ForegroundTile>().iter(world).count(), 2);
        assert_eq!(world.query::<&TutorialText>().iter(world).count(), 2);
        assert_eq!(world.query::<&PathTile>().iter(world).count(), 2);
        assert_eq!(world.resource::<TilesAvailable>().0, 15);
        let size = world.resource::<LevelSize>().0;
        assert_eq!((size.x, size.y), (10, 5));
        assert_eq!(world.resource::<Persistent<GameScore>>().score, 0);
    }

    #[test]
    fn replay_initializes_the_board_and_resume_preserves_it() {
        let path =
            std::env::temp_dir().join(format!("charon-score-{}.toml", rand::random::<u64>()));
        let score = Persistent::<GameScore>::builder()
            .name("score")
            .path(&path)
            .format(StorageFormat::Toml)
            .default(GameScore::default())
            .build()
            .unwrap();
        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>()
            .add_message::<bevy::window::WindowResized>()
            .insert_resource(score)
            .insert_resource(StartAssets {
                bevy_icon: default(),
                font: default(),
            })
            .insert_resource(TilemapAssets { stix: default() })
            .insert_resource(NeedsReset)
            .add_systems(
                OnEnter(GameState::Play),
                init_tilemap.run_if(resource_added::<NeedsReset>),
            )
            .add_systems(OnEnter(GameState::End), reset_tilemap)
            .add_plugins(CharonPlugin);

        enter(&mut app, GameState::Menu);
        enter(&mut app, GameState::Play);
        assert_fresh_board(app.world_mut());
        let start = app
            .world_mut()
            .query_filtered::<Entity, With<StartTile>>()
            .single(app.world())
            .unwrap();
        app.world_mut()
            .resource_mut::<Persistent<GameScore>>()
            .score = 4;
        app.world_mut().resource_mut::<TilesAvailable>().0 = 3;
        app.update();
        enter(&mut app, GameState::Menu);
        enter(&mut app, GameState::Play);
        assert!(app.world_mut().get::<StartTile>(start).is_some());
        assert_eq!(app.world_mut().resource::<Persistent<GameScore>>().score, 4);
        assert_eq!(app.world_mut().resource::<TilesAvailable>().0, 3);

        // Replay after both a scored run and a zero-score run.
        for _ in 0..2 {
            enter(&mut app, GameState::End);
            enter(&mut app, GameState::Menu);
            enter(&mut app, GameState::Play);
            assert_fresh_board(app.world_mut());
            assert_eq!(
                app.world_mut()
                    .resource::<Persistent<GameScore>>()
                    .best_score,
                4
            );
        }
        // The next score milestone still adds exactly one entrance on a replay.
        app.world_mut()
            .resource_mut::<Persistent<GameScore>>()
            .score = 5;
        app.update();
        app.update();
        assert_eq!(
            app.world_mut()
                .query::<&StartTile>()
                .iter(app.world())
                .count(),
            2
        );
        assert_eq!(app.world_mut().resource::<TilesAvailable>().0, 17);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn active_ui_button_clears_selected_tile() {
        let mut app = App::new();
        app.insert_resource(SelectedPos(Some(TilePos { x: 10, y: 10 })))
            .insert_resource(LevelSize(TilemapSize { x: 8, y: 3 }))
            .add_systems(Update, select_tile);
        app.world_mut().spawn(Hovered(true));

        app.update();

        assert_eq!(app.world_mut().resource::<SelectedPos>().0, None);
    }
}
