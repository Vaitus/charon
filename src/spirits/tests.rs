use super::*;

fn tile(x: u32) -> TilePos {
    TilePos { x, y: 0 }
}

fn river(length: u32, exits: &[u32]) -> (App, Vec<Entity>) {
    let mut app = App::new();
    let size = TilemapSize { x: length, y: 1 };
    let mut storage = TileStorage::empty(size);
    let mut tiles = Vec::new();
    for x in 0..length {
        let mut entity = app.world_mut().spawn((tile(x), PathTile::default()));
        if exits.contains(&x) {
            entity.insert(EndTile);
        }
        storage.set(&tile(x), entity.id());
        tiles.push(entity.id());
    }
    app.world_mut().spawn((
        TilemapLayer::RiverStix,
        size,
        TilemapGridSize { x: 128., y: 128. },
        TilemapType::default(),
        storage,
        Transform::default(),
    ));
    app.add_systems(
        Update,
        (update_reservations, pathfinding, next_tile_spirit).chain(),
    );
    (app, tiles)
}

fn ghost(app: &mut App, x: u32) -> Entity {
    let pos = Vec2::new(128. * x as f32, 0.);
    app.world_mut()
        .spawn((
            Spirit::new(tile(x), pos),
            Transform::from_translation(pos.extend(5.)),
        ))
        .id()
}

#[test]
fn deleting_next_tile_cancels_the_move_then_rebuilding_reopens_it() {
    let (mut app, tiles) = river(4, &[3]);
    let spirit = ghost(&mut app, 0);
    app.update();
    assert_eq!(
        app.world_mut().get::<Spirit>(spirit).unwrap().next_tile,
        Some(tile(1))
    );
    app.world_mut().entity_mut(tiles[1]).remove::<PathTile>();
    app.update();
    let waiting = app.world_mut().get::<Spirit>(spirit).unwrap();
    assert_eq!(waiting.next_tile, None);
    assert_eq!(waiting.next_pos, Vec2::ZERO);
    assert_eq!(app.world_mut().get::<PathTile>(tiles[0]).unwrap().count, 1);
    app.world_mut()
        .entity_mut(tiles[1])
        .insert(PathTile::default());
    app.update();
    assert_eq!(
        app.world_mut().get::<Spirit>(spirit).unwrap().next_tile,
        Some(tile(1))
    );
    assert_eq!(app.world_mut().get::<PathTile>(tiles[1]).unwrap().count, 1);
}

#[test]
fn full_nearby_exit_does_not_block_a_longer_route() {
    let (mut app, _) = river(10, &[0, 9]);
    let spirit = ghost(&mut app, 2);
    app.update();
    assert_eq!(
        app.world_mut().get::<Spirit>(spirit).unwrap().next_tile,
        Some(tile(1))
    );
    app.world_mut()
        .get_mut::<Transform>(spirit)
        .unwrap()
        .translation
        .x = 128.;
    for _ in 0..MAX_SPIRITS_IN_TILE {
        ghost(&mut app, 0);
    }
    app.update();
    assert_eq!(
        app.world_mut().get::<Spirit>(spirit).unwrap().next_tile,
        Some(tile(2))
    );
}

#[test]
fn reservations_follow_capacity_and_release_when_a_spirit_leaves() {
    let (mut app, tiles) = river(2, &[1]);
    let waiting = ghost(&mut app, 0);
    let mut arrivals = Vec::new();
    for _ in 0..MAX_SPIRITS_IN_TILE {
        arrivals.push(ghost(&mut app, 1));
    }
    app.update();
    assert_eq!(
        app.world_mut().get::<Spirit>(waiting).unwrap().next_tile,
        None
    );
    app.world_mut().despawn(arrivals[0]);
    app.update();
    assert_eq!(
        app.world_mut().get::<Spirit>(waiting).unwrap().next_tile,
        Some(tile(1))
    );
    // No motion between updates. The in-flight ghost must still reserve exactly one slot.
    app.update();
    assert_eq!(app.world_mut().get::<PathTile>(tiles[0]).unwrap().count, 0);
    assert_eq!(
        app.world_mut().get::<PathTile>(tiles[1]).unwrap().count,
        MAX_SPIRITS_IN_TILE
    );
}

#[test]
fn a_new_entrance_cannot_be_used_as_a_bridge() {
    let (mut app, tiles) = river(4, &[3]);
    app.world_mut()
        .entity_mut(tiles[0])
        .insert(StartTile::default());
    let spirit = ghost(&mut app, 0);
    app.update();
    assert!(
        app.world_mut()
            .get::<StartTile>(tiles[0])
            .unwrap()
            .completed_once
    );
    app.world_mut()
        .entity_mut(tiles[1])
        .insert(StartTile::default());
    app.update();
    assert_eq!(
        app.world_mut().get::<Spirit>(spirit).unwrap().next_tile,
        None
    );
    assert_eq!(
        app.world_mut().get::<PathTile>(tiles[0]).unwrap().cost,
        u32::MAX
    );
    assert!(
        app.world_mut()
            .get::<StartTile>(tiles[1])
            .unwrap()
            .completed_once
    );
}

#[test]
fn a_spirit_can_leave_an_erased_tile_but_cannot_jump_a_gap() {
    let (mut app, tiles) = river(5, &[4]);
    app.world_mut().entity_mut(tiles[1]).remove::<PathTile>();
    app.world_mut().entity_mut(tiles[3]).remove::<PathTile>();
    let spirit = ghost(&mut app, 1);
    app.update();
    assert_eq!(
        app.world_mut().get::<Spirit>(spirit).unwrap().next_tile,
        None
    );
    app.world_mut()
        .entity_mut(tiles[3])
        .insert(PathTile::default());
    app.update();
    assert_eq!(
        app.world_mut().get::<Spirit>(spirit).unwrap().next_tile,
        Some(tile(2))
    );
}

#[test]
fn frame_lerp_matches_60fps_and_composes_across_frame_rates() {
    assert!((frame_lerp(0.1, 1.0 / 60.0) - 0.1).abs() < 1e-6);
    // Two 60 FPS steps should equal one 30 FPS step.
    let one_30 = 1.0 - frame_lerp(0.1, 1.0 / 30.0);
    let two_60 = (1.0 - frame_lerp(0.1, 1.0 / 60.0)).powi(2);
    assert!((one_30 - two_60).abs() < 1e-6);
}

#[test]
fn lose_counter_tracks_seconds_regardless_of_spawn_interval() {
    let mut fresh = StartTile::default();
    let mut maxed = StartTile {
        spawn_timer: Timer::new(MIN_SPAWN_TIME, TimerMode::Repeating),
        ..default()
    };
    let step = Duration::from_millis(50);
    let mut fresh_loss_time = None;
    let mut maxed_loss_time = None;
    for i in 1..=600 {
        let t = i as f32 * 0.05;
        for (tile, out) in [
            (&mut fresh, &mut fresh_loss_time),
            (&mut maxed, &mut maxed_loss_time),
        ] {
            if out.is_none() && tile.spawn_timer.tick(step).just_finished() {
                tile.record_miss();
                if tile.lose_counter >= LOSE_SECONDS {
                    *out = Some(t);
                }
            }
        }
    }
    let fresh_t = fresh_loss_time.expect("fresh start should time out");
    let maxed_t = maxed_loss_time.expect("maxed start should time out");
    assert!((fresh_t - LOSE_SECONDS).abs() <= 1.25, "fresh={fresh_t}");
    assert!((maxed_t - LOSE_SECONDS).abs() <= 0.55, "maxed={maxed_t}");
}

#[test]
fn successful_spawns_recover_and_accelerate_to_min_spawn_time() {
    let mut start = StartTile {
        lose_counter: 2.4,
        ..default()
    };
    start.record_success();
    assert!((start.lose_counter - 1.2).abs() < 1e-5);
    assert_eq!(start.spawn_timer.duration(), Duration::from_millis(1195));
    for _ in 1..140 {
        start.record_success();
    }
    assert_eq!(start.spawn_timer.duration(), MIN_SPAWN_TIME);
    start.record_success();
    assert_eq!(start.spawn_timer.duration(), MIN_SPAWN_TIME);
    assert_eq!(start.lose_counter, 0.);
}

#[test]
fn time_until_loss_tracks_sub_tick_elapsed_time() {
    let mut start = StartTile {
        spawn_timer: Timer::new(MIN_SPAWN_TIME, TimerMode::Repeating),
        lose_counter: 19.5,
        ..default()
    };
    assert!((start.time_until_loss() - 0.5).abs() < 1e-5);
    start.spawn_timer.tick(Duration::from_millis(300));
    assert!((start.time_until_loss() - 0.2).abs() < 1e-5);
    start.lose_counter = LOSE_SECONDS;
    assert_eq!(start.time_until_loss(), 0.);
}

// Play a straight river for a minute with a fixed frame time.
fn souls_saved_in_a_minute(frame: f32, flow_score: u32) -> u32 {
    let (mut app, tiles) = river(8, &[7]);
    let path =
        |name| std::env::temp_dir().join(format!("charon-{name}-{}.toml", rand::random::<u64>()));
    let (score_path, opts_path) = (path("score"), path("options"));
    let mut score = Persistent::<GameScore>::builder()
        .name("score")
        .format(bevy_persistent::StorageFormat::Toml)
        .path(&score_path)
        .default(GameScore::default())
        .build()
        .unwrap();
    score.score = flow_score;
    let opts = Persistent::<GameOptions>::builder()
        .name("options")
        .format(bevy_persistent::StorageFormat::Toml)
        .path(&opts_path)
        .default(GameOptions::default())
        .build()
        .unwrap();
    // Keep the board but not the partial schedule that `river` sets up.
    let mut app = {
        let mut sim = App::new();
        *sim.world_mut() = std::mem::take(app.world_mut());
        sim
    };
    app.add_plugins(bevy::state::app::StatesPlugin)
        .init_state::<GameState>()
        .insert_resource(score)
        .insert_resource(opts)
        .insert_resource(SpiritAssets {
            stix: default(),
            stix_layout: default(),
            disc: default(),
        })
        .insert_resource(StartAssets {
            bevy_icon: default(),
            font: default(),
        })
        .init_resource::<Time>()
        .add_plugins(SpiritPlugin);
    let mut start = StartTile::default();
    start.spawn_timer.set_duration(MIN_SPAWN_TIME);
    app.world_mut()
        .entity_mut(tiles[0])
        .insert((start, TileColor::default()));
    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(GameState::Play);

    for _ in 0..(60. / frame) as u32 {
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(frame));
        app.update();
    }
    std::fs::remove_file(score_path).unwrap();
    std::fs::remove_file(opts_path).unwrap();
    app.world_mut().resource::<Persistent<GameScore>>().score - flow_score
}

#[test]
fn fast_forward_saves_as_many_souls_as_normal_speed() {
    for flow_score in [0, 4000] {
        let normal = souls_saved_in_a_minute(1. / 60., flow_score);
        assert!(normal > 80, "only {normal} souls at normal speed");
        let fast = souls_saved_in_a_minute(crate::speed::MAX_STEP, flow_score);
        println!("flow {flow_score}: normal {normal}, fast {fast}");
        assert!(
            normal.abs_diff(fast) * 20 <= normal,
            "normal {normal}, fast {fast}"
        );
    }
}

#[test]
fn countdown_stays_readable_when_zoomed_out() {
    let on_screen = |zoom| COUNTDOWN_SIZE * countdown_scale(zoom, 8., false) / zoom;
    assert_eq!(on_screen(0.9), COUNTDOWN_SIZE);
    assert_eq!(on_screen(2.5), COUNTDOWN_SIZE);
    // It never hides more than the entrance and a bit around it
    assert_eq!(
        COUNTDOWN_SIZE * countdown_scale(10., 8., false),
        COUNTDOWN_MAX_WORLD_SIZE
    );
    // The last seconds pulse, unless flashing is reduced
    assert!(countdown_scale(1., 3.9, false) > countdown_scale(1., 3.1, false));
    assert_eq!(countdown_scale(1., 3.9, true), 1.);
}
