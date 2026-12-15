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
        let mut entity = app.world.spawn((tile(x), PathTile::default()));
        if exits.contains(&x) {
            entity.insert(EndTile);
        }
        storage.set(&tile(x), entity.id());
        tiles.push(entity.id());
    }
    app.world.spawn((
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
    app.world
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
        app.world.get::<Spirit>(spirit).unwrap().next_tile,
        Some(tile(1))
    );
    app.world.entity_mut(tiles[1]).remove::<PathTile>();
    app.update();
    let waiting = app.world.get::<Spirit>(spirit).unwrap();
    assert_eq!(waiting.next_tile, None);
    assert_eq!(waiting.next_pos, Vec2::ZERO);
    assert_eq!(app.world.get::<PathTile>(tiles[0]).unwrap().count, 1);
    app.world.entity_mut(tiles[1]).insert(PathTile::default());
    app.update();
    assert_eq!(
        app.world.get::<Spirit>(spirit).unwrap().next_tile,
        Some(tile(1))
    );
    assert_eq!(app.world.get::<PathTile>(tiles[1]).unwrap().count, 1);
}

#[test]
fn full_nearby_exit_does_not_block_a_longer_route() {
    let (mut app, _) = river(10, &[0, 9]);
    let spirit = ghost(&mut app, 2);
    app.update();
    assert_eq!(
        app.world.get::<Spirit>(spirit).unwrap().next_tile,
        Some(tile(1))
    );
    app.world
        .get_mut::<Transform>(spirit)
        .unwrap()
        .translation
        .x = 128.;
    for _ in 0..MAX_SPIRITS_IN_TILE {
        ghost(&mut app, 0);
    }
    app.update();
    assert_eq!(
        app.world.get::<Spirit>(spirit).unwrap().next_tile,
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
    assert_eq!(app.world.get::<Spirit>(waiting).unwrap().next_tile, None);
    app.world.despawn(arrivals[0]);
    app.update();
    assert_eq!(
        app.world.get::<Spirit>(waiting).unwrap().next_tile,
        Some(tile(1))
    );
    // No motion between updates. The in-flight ghost must still reserve exactly one slot.
    app.update();
    assert_eq!(app.world.get::<PathTile>(tiles[0]).unwrap().count, 0);
    assert_eq!(
        app.world.get::<PathTile>(tiles[1]).unwrap().count,
        MAX_SPIRITS_IN_TILE
    );
}

#[test]
fn a_new_entrance_cannot_be_used_as_a_bridge() {
    let (mut app, tiles) = river(4, &[3]);
    app.world.entity_mut(tiles[0]).insert(StartTile::default());
    let spirit = ghost(&mut app, 0);
    app.update();
    assert!(app.world.get::<StartTile>(tiles[0]).unwrap().completed_once);
    app.world.entity_mut(tiles[1]).insert(StartTile::default());
    app.update();
    assert_eq!(app.world.get::<Spirit>(spirit).unwrap().next_tile, None);
    assert_eq!(app.world.get::<PathTile>(tiles[0]).unwrap().cost, u32::MAX);
    assert!(app.world.get::<StartTile>(tiles[1]).unwrap().completed_once);
}

#[test]
fn a_spirit_can_leave_an_erased_tile_but_cannot_jump_a_gap() {
    let (mut app, tiles) = river(5, &[4]);
    app.world.entity_mut(tiles[1]).remove::<PathTile>();
    app.world.entity_mut(tiles[3]).remove::<PathTile>();
    let spirit = ghost(&mut app, 1);
    app.update();
    assert_eq!(app.world.get::<Spirit>(spirit).unwrap().next_tile, None);
    app.world.entity_mut(tiles[3]).insert(PathTile::default());
    app.update();
    assert_eq!(
        app.world.get::<Spirit>(spirit).unwrap().next_tile,
        Some(tile(2))
    );
}
