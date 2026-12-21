use std::collections::VecDeque;

use super::*;

// Fill skipped cells in a fast drag. A diagonal must include a corner
// because spirits can only cross shared edges.
fn stroke_tiles(from: TilePos, to: TilePos) -> Vec<TilePos> {
    let mut pos = from;
    let dx = to.x.abs_diff(from.x);
    let dy = to.y.abs_diff(from.y);
    let mut tiles = Vec::with_capacity((dx + dy) as usize);
    while pos != to {
        // Cross the next grid boundary along the line. Break ties in
        // opposite order on the way back so erasing retraces the stroke.
        let x_crossing = (2 * pos.x.abs_diff(from.x) + 1) * dy;
        let y_crossing = (2 * pos.y.abs_diff(from.y) + 1) * dx;
        if x_crossing < y_crossing || (x_crossing == y_crossing && from.x < to.x) {
            if pos.x < to.x {
                pos.x += 1;
            } else {
                pos.x -= 1;
            }
        } else if pos.y < to.y {
            pos.y += 1;
        } else {
            pos.y -= 1;
        }
        tiles.push(pos);
    }
    tiles
}

#[derive(Resource, Default)]
pub(crate) struct RiverEditor {
    stroke: Option<Stroke>,
    history: VecDeque<Edit>,
}

struct Stroke {
    bind: Bind,
    draw: bool,
    tap: bool,
    // Remember which steps actually spent a tile, including across existing junctions.
    trail: Vec<(TilePos, bool)>,
}

impl Stroke {
    fn extend_to(&mut self, pos: TilePos, set: &mut impl FnMut(TilePos, bool) -> bool) {
        let last = self.trail.last().unwrap().0;
        if last == pos {
            return;
        }
        self.tap = false;
        let mut steps = stroke_tiles(last, pos);
        // A fast diagonal return can skip a corner that was sampled on the way out.
        // Prefer the actual stroke when it is a shortest route back to the cursor.
        let n = self.trail.len();
        if self.draw && n > steps.len() && self.trail[n - steps.len() - 1].0 == pos {
            for (step, &(previous, _)) in steps.iter_mut().zip(self.trail.iter().rev().skip(1)) {
                *step = previous;
            }
        }
        for step in steps {
            let n = self.trail.len();
            if self.draw && n >= 2 && self.trail[n - 2].0 == step {
                let (back, placed) = self.trail.pop().unwrap();
                if placed {
                    set(back, false);
                }
            } else {
                self.trail.push((step, set(step, self.draw)));
            }
        }
    }
}

struct Edit {
    draw: bool,
    cells: Vec<TilePos>,
}

impl RiverEditor {
    pub fn active(&self) -> bool {
        self.stroke.is_some()
    }

    pub fn erasing(&self) -> bool {
        self.stroke.as_ref().is_some_and(|stroke| !stroke.draw)
    }

    pub fn finish(&mut self) {
        let Some(stroke) = self.stroke.take() else {
            return;
        };
        let cells: Vec<_> = stroke
            .trail
            .into_iter()
            .filter_map(|(pos, changed)| changed.then_some(pos))
            .collect();
        if !cells.is_empty() {
            if self.history.len() == 32 {
                self.history.pop_front();
            }
            self.history.push_back(Edit {
                draw: stroke.draw,
                cells,
            });
        }
    }

    fn update(
        &mut self,
        pos: Option<TilePos>,
        input: &ButtonInput<Bind>,
        keys: &Keybinds,
        undo: bool,
        mut set: impl FnMut(TilePos, bool) -> bool,
    ) {
        if undo {
            self.finish();
            if let Some(edit) = self.history.pop_back() {
                for cell in edit.cells {
                    set(cell, !edit.draw);
                }
            }
            return;
        }

        let Some(pos) = pos else {
            // Leaving the board cancels a pending tap and prevents a line across the map.
            self.finish();
            return;
        };
        let pressed = keys
            .interact
            .iter()
            .map(|&bind| (bind, true))
            .chain(keys.erase.iter().map(|&bind| (bind, false)))
            .find(|(bind, _)| input.just_pressed(*bind) && !keys.pause.contains(bind));
        if let Some((bind, draw)) = pressed {
            self.finish();
            let changed = set(pos, draw);
            self.stroke = Some(Stroke {
                bind,
                draw,
                // Defer removing an existing river until we know this was a click.
                tap: draw && !changed,
                trail: vec![(pos, changed)],
            });
        }

        let Some(stroke) = &mut self.stroke else {
            return;
        };
        stroke.extend_to(pos, &mut set);
        if !input.pressed(stroke.bind) {
            if stroke.tap && input.just_released(stroke.bind) && set(pos, false) {
                stroke.draw = false;
                stroke.trail[0].1 = true;
            }
            self.finish();
        }
    }
}

pub(crate) fn edit_river(
    mut cmd: Commands,
    selected: Res<SelectedPos>,
    tilemap: Query<(&TilemapLayer, &TileStorage)>,
    mut tiles: Query<&mut TileVisible, (Without<StartTile>, Without<EndTile>)>,
    input: Res<ButtonInput<Bind>>,
    keyboard: Res<ButtonInput<KeyCode>>,
    keys: Res<ButtonInput<Key>>,
    keybinds: Res<Persistent<Keybinds>>,
    mut available: ResMut<TilesAvailable>,
    mut editor: ResMut<RiverEditor>,
) {
    let Some((_, storage)) = tilemap
        .iter()
        .find(|(layer, _)| matches!(layer, TilemapLayer::RiverStix))
    else {
        return;
    };
    // The letter depends on the keyboard layout
    let undo = keys.just_pressed(Key::Character("z".into()))
        && keyboard.any_pressed([
            KeyCode::ControlLeft,
            KeyCode::ControlRight,
            KeyCode::SuperLeft,
            KeyCode::SuperRight,
        ]);
    editor.update(selected.0, &input, &keybinds, undo, |pos, draw| {
        let Some(id) = storage.get(&pos) else {
            return false;
        };
        let Ok(mut visible) = tiles.get_mut(id) else {
            return false;
        };
        // TileVisible is updated immediately, while component changes are deferred.
        if visible.0 == draw || (draw && available.0 == 0) {
            return false;
        }
        if draw {
            cmd.entity(id).insert(PathTile::default());
            available.0 -= 1;
        } else {
            cmd.entity(id).remove::<PathTile>();
            available.0 += 1;
        }
        visible.0 = draw;
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const DRAW: Bind = Bind::Mouse(MouseButton::Left);
    const ERASE: Bind = Bind::Mouse(MouseButton::Right);

    #[derive(Default)]
    struct Board {
        editor: RiverEditor,
        input: ButtonInput<Bind>,
        cells: HashSet<TilePos>,
        budget: usize,
    }

    impl Board {
        fn frame(&mut self, pos: Option<TilePos>, undo: bool) {
            self.editor
                .update(pos, &self.input, &Keybinds::default(), undo, |pos, draw| {
                    if draw {
                        self.cells.len() < self.budget && self.cells.insert(pos)
                    } else {
                        self.cells.remove(&pos)
                    }
                });
            self.input.clear();
        }

        fn drag(&mut self, bind: Bind, from: TilePos, to: TilePos) {
            self.input.press(bind);
            self.frame(Some(from), false);
            self.input.release(bind);
            self.frame(Some(to), false);
        }
    }

    #[test]
    fn drag_from_existing_river_branches_and_click_removes_one() {
        let junction = TilePos::new(1, 1);
        let tip = TilePos::new(1, 3);
        let mut board = Board {
            budget: 3,
            cells: HashSet::from([junction]),
            ..default()
        };
        board.drag(DRAW, junction, tip);
        assert_eq!(
            board.cells,
            HashSet::from([junction, TilePos::new(1, 2), tip])
        );
        board.drag(DRAW, tip, tip);
        assert_eq!(board.cells, HashSet::from([junction, TilePos::new(1, 2)]));
        board.frame(None, true);
        assert!(board.cells.contains(&tip));
        board.frame(None, true);
        assert_eq!(board.cells, HashSet::from([junction]));
    }

    #[test]
    fn backtrack_refunds_new_cells_and_preserves_a_crossing() {
        let start = TilePos::new(0, 0);
        let crossing = TilePos::new(2, 0);
        let mut board = Board {
            budget: 4,
            cells: HashSet::from([start, crossing]),
            ..default()
        };
        board.input.press(DRAW);
        board.frame(Some(start), false);
        board.frame(Some(TilePos::new(5, 0)), false);
        assert_eq!(board.cells.len(), 4);
        board.frame(Some(TilePos::new(1, 0)), false);
        assert_eq!(
            board.cells,
            HashSet::from([start, crossing, TilePos::new(1, 0)])
        );
        board.input.release(DRAW);
        board.frame(Some(TilePos::new(1, 1)), false);
        assert!(board.cells.contains(&TilePos::new(1, 1)));
        board.frame(None, true);
        assert_eq!(board.cells, HashSet::from([start, crossing]));
    }

    #[test]
    fn fast_diagonal_retrace_uses_the_corner_drawn_on_the_way_out() {
        let start = TilePos::new(0, 0);
        let mut board = Board {
            budget: 4,
            cells: HashSet::from([start]),
            ..default()
        };
        board.input.press(DRAW);
        board.frame(Some(start), false);
        board.frame(Some(TilePos::new(0, 1)), false);
        board.frame(Some(TilePos::new(1, 1)), false);
        board.input.release(DRAW);
        board.frame(Some(start), false);
        assert_eq!(board.cells, HashSet::from([start]));
        assert!(board.editor.history.is_empty());
    }

    #[test]
    fn erase_across_gaps_and_undo_restore_only_the_original_tiles() {
        let original = HashSet::from([TilePos::new(1, 0), TilePos::new(3, 0)]);
        let mut board = Board {
            budget: 2,
            cells: original.clone(),
            ..default()
        };
        board.drag(ERASE, TilePos::new(0, 0), TilePos::new(4, 0));
        assert!(board.cells.is_empty());
        board.frame(None, true);
        assert_eq!(board.cells, original);
    }

    #[test]
    fn leaving_the_board_cancels_pending_click() {
        let cell = TilePos::new(2, 0);
        let mut board = Board {
            budget: 6,
            cells: HashSet::from([cell]),
            ..default()
        };
        board.input.press(DRAW);
        board.frame(Some(cell), false);
        board.frame(None, false);
        board.input.release(DRAW);
        board.frame(Some(TilePos::new(5, 0)), false);
        assert_eq!(board.cells, HashSet::from([cell]));
        assert!(board.editor.history.is_empty());
    }

    #[test]
    fn fast_drags_stay_connected_and_retrace_in_reverse() {
        let start = TilePos::new(4, 3);
        for x in 0..=8 {
            for y in 0..=6 {
                let end = TilePos::new(x, y);
                let mut forward = vec![start];
                forward.extend(stroke_tiles(start, end));
                let mut reverse = vec![end];
                reverse.extend(stroke_tiles(end, start));
                reverse.reverse();
                assert_eq!(forward, reverse);
                for pair in forward.windows(2) {
                    assert_eq!(
                        pair[0].x.abs_diff(pair[1].x) + pair[0].y.abs_diff(pair[1].y),
                        1
                    );
                }
            }
        }
    }
}
