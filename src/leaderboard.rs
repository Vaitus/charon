//! Finished runs, ranked and stored on this device.
//!
//! To put scores online later, upload the `RunRecord` with the id in `LastRun` when the
//! player leaves the end screen, because they can still edit their name until then. The id
//! is stable, so a server can treat a repeated upload as the same run. Scores come from the
//! client, so a public board also needs its own plausibility checks.

#![allow(clippy::too_many_arguments)]
#![allow(clippy::type_complexity)]

use bevy::{
    input::{keyboard::KeyboardInput, ButtonState},
    prelude::*,
};
use bevy_persistent::Persistent;
use serde::{Deserialize, Serialize};

use crate::{
    config::{GameOptions, GameScore},
    game::{reset_score, RULES_VERSION},
    speed::RunAltered,
    ui::*,
    GameState,
};

const MAX_RUNS: usize = 10;
const MAX_NAME: usize = 16;
const UNNAMED: &str = "Unnamed";

// ······
// Plugin
// ······

pub struct LeaderboardPlugin;

impl Plugin for LeaderboardPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RunClock>()
            .init_resource::<NameEdit>()
            .add_systems(
                Update,
                (
                    tick_run.run_if(in_state(GameState::Play)),
                    (edit_name, show_name).chain(),
                ),
            )
            .add_systems(OnEnter(GameState::End), record_run.before(reset_score));
    }
}

// ·········
// Resources
// ·········

#[derive(Serialize, Deserialize, Reflect, Clone, Debug, PartialEq)]
pub struct RunRecord {
    pub id: String,
    pub name: String,
    pub score: u32,
    /// Play time without pauses. Zero if unknown.
    pub seconds: u32,
    /// `RULES_VERSION` at the time, or zero if unknown.
    pub rules: u32,
}

impl RunRecord {
    pub fn new(name: String, score: u32, seconds: f32) -> Self {
        Self {
            id: format!("{:032x}", rand::random::<u128>()),
            name,
            score,
            seconds: seconds as u32,
            rules: RULES_VERSION,
        }
    }

    /// A best score from a version that did not record runs.
    pub fn legacy(score: u32) -> Self {
        Self {
            rules: 0,
            ..Self::new(String::new(), score, 0.)
        }
    }
}

#[derive(Resource, Serialize, Deserialize, Reflect, Default)]
#[serde(default)]
pub struct Leaderboard {
    /// Best first.
    pub runs: Vec<RunRecord>,
}

impl Leaderboard {
    /// Earlier runs win ties. Runs that don't make the board are dropped.
    pub fn insert(&mut self, run: RunRecord) {
        let index = self.runs.partition_point(|other| other.score >= run.score);
        self.runs.insert(index, run);
        self.runs.truncate(MAX_RUNS);
    }

    /// Place on the board, starting at 1.
    pub fn rank(&self, id: &str) -> Option<usize> {
        self.runs.iter().position(|run| run.id == id).map(|i| i + 1)
    }
}

/// The run shown on the end screen.
#[derive(Resource)]
pub struct LastRun {
    pub id: String,
    pub score: u32,
    pub seconds: u32,
    pub new_best: bool,
    /// Sped up for testing, so not on the leaderboard.
    pub altered: bool,
}

/// Seconds played in the current run.
#[derive(Resource, Default)]
pub(crate) struct RunClock(f32);

/// The name being typed, if any.
#[derive(Resource, Default)]
pub struct NameEdit(Option<String>);

impl NameEdit {
    pub fn active(&self) -> bool {
        self.0.is_some()
    }
}

// ··········
// Components
// ··········

#[derive(Component)]
pub struct NameField;

// ·······
// Systems
// ·······

fn tick_run(time: Res<Time>, mut clock: ResMut<RunClock>) {
    clock.0 += time.delta_seconds();
}

pub(crate) fn record_run(
    mut cmd: Commands,
    mut clock: ResMut<RunClock>,
    mut board: ResMut<Persistent<Leaderboard>>,
    score: Res<Persistent<GameScore>>,
    opts: Res<Persistent<GameOptions>>,
    altered: Res<RunAltered>,
) {
    let run = RunRecord::new(opts.player_name.clone(), score.score, clock.0);
    cmd.insert_resource(LastRun {
        id: run.id.clone(),
        score: run.score,
        seconds: run.seconds,
        new_best: run.score > score.best_score && !altered.0,
        altered: altered.0,
    });
    if run.score > 0 && !altered.0 {
        board
            .update(|board| board.insert(run.clone()))
            .unwrap_or_else(|e| error!("Failed to save run: {}", e));
    }
    clock.0 = 0.;
}

pub(crate) fn edit_name(
    mut edit: ResMut<NameEdit>,
    mut opts: ResMut<Persistent<GameOptions>>,
    mut board: ResMut<Persistent<Leaderboard>>,
    state: Res<State<GameState>>,
    last_run: Option<Res<LastRun>>,
    fields: Query<&Interaction, With<NameField>>,
    mouse: Res<Input<MouseButton>>,
    mut chars: EventReader<ReceivedCharacter>,
    mut keys: EventReader<KeyboardInput>,
) {
    let pressed = fields.iter().any(|inter| *inter == Interaction::Pressed);
    if edit.0.is_none() {
        chars.clear();
        keys.clear();
        if pressed {
            edit.0 = Some(opts.player_name.clone());
        }
        return;
    }

    // Clicking elsewhere or leaving the screen keeps the name. Only Escape discards it.
    let mut done = fields.is_empty() || (mouse.just_pressed(MouseButton::Left) && !pressed);
    if let Some(name) = edit.0.as_mut() {
        let mut typed: Vec<char> = chars.read().map(|event| event.char).collect();
        // Read events instead of `Input` so that holding the key repeats.
        for event in keys.read() {
            if event.state != ButtonState::Pressed {
                continue;
            }
            match event.key_code {
                Some(KeyCode::Back) => {
                    name.pop();
                }
                Some(KeyCode::Return | KeyCode::NumpadEnter) => {
                    // In browsers winit 0.28 reports this key as the first letter of "Enter".
                    if cfg!(target_arch = "wasm32") && typed.last() == Some(&'E') {
                        typed.pop();
                    }
                    done = true;
                }
                Some(KeyCode::Escape) => {
                    edit.0 = None;
                    return;
                }
                _ => {}
            }
        }
        for c in typed {
            push_char(name, c);
        }
    }
    if !done {
        return;
    }

    let name = edit.0.take().unwrap_or_default().trim().to_string();
    if name == opts.player_name {
        return;
    }
    opts.update(|opts| opts.player_name = name.clone())
        .unwrap_or_else(|e| error!("Failed to save name: {}", e));

    // On the end screen the name also belongs to the run that just finished.
    let id = last_run.filter(|_| *state.get() == GameState::End);
    if let Some(id) = id.map(|run| run.id.clone()) {
        board
            .update(|board| {
                if let Some(run) = board.runs.iter_mut().find(|run| run.id == id) {
                    run.name = name.clone();
                }
            })
            .unwrap_or_else(|e| error!("Failed to save run name: {}", e));
    }
}

fn show_name(
    edit: Res<NameEdit>,
    opts: Res<Persistent<GameOptions>>,
    fields: Query<&Children, With<NameField>>,
    mut text: Query<&mut Text>,
) {
    if !edit.is_changed() && !opts.is_changed() {
        return;
    }
    for child in fields.iter().flatten() {
        if let Ok(mut text) = text.get_mut(*child) {
            text.sections[0].value = match &edit.0 {
                Some(name) => format!("{name}|"),
                None => name_label(&opts.player_name),
            };
        }
    }
}

// ·····
// Extra
// ·····

// The font covers Latin letters. Anything else would show up as an empty box.
fn push_char(name: &mut String, c: char) {
    let printable = c == ' ' || c.is_ascii_graphic() || ('\u{c0}'..='\u{17f}').contains(&c);
    if printable && name.chars().count() < MAX_NAME {
        name.push(c);
    }
}

fn name_label(name: &str) -> String {
    if name.is_empty() {
        "Click to add".to_string()
    } else {
        name.to_string()
    }
}

pub fn format_time(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

pub fn layout_name_field(parent: &mut ChildBuilder, style: &UIStyle, name: &str) {
    UIOption::new(style, "Your name").add(parent, |row| {
        UIButton::new(style, &name_label(name), Some(NameField))
            .with_width(Val::Px(220.))
            .add(row);
    });
}

pub fn layout_leaderboard(
    parent: &mut ChildBuilder,
    style: &UIStyle,
    board: &Leaderboard,
    last_run: Option<&LastRun>,
) {
    UIText::simple(style, "Leaderboard")
        .with_title()
        .add(parent);
    if board.runs.is_empty() {
        UIText::simple(style, "Finish a run to see it here").add(parent);
        return;
    }
    UIText::simple(style, "Best runs on this device").add(parent);

    parent
        .spawn((
            NodeBundle {
                style: Style {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(4.),
                    margin: UiRect::vertical(Val::Px(8.)),
                    ..default()
                },
                ..default()
            },
            UI_LAYER,
        ))
        .with_children(|table| {
            for (i, run) in board.runs.iter().enumerate() {
                let latest = last_run.is_some_and(|last| last.id == run.id);
                let name = if run.name.is_empty() {
                    UNNAMED
                } else {
                    &run.name
                };
                let time = if run.seconds == 0 {
                    "-".to_string()
                } else {
                    format_time(run.seconds)
                };
                table
                    .spawn((
                        NodeBundle {
                            style: Style {
                                width: Val::Px(480.),
                                padding: UiRect::axes(Val::Px(12.), Val::Px(3.)),
                                ..default()
                            },
                            background_color: VIOLET
                                .with_a(if latest { 0.55 } else { 0.15 })
                                .into(),
                            ..default()
                        },
                        UI_LAYER,
                    ))
                    .with_children(|row| {
                        for (text, width) in [
                            (format!("{}", i + 1), 44.),
                            (name.to_string(), 232.),
                            (format!("{}", run.score), 100.),
                            (time, 80.),
                        ] {
                            UIText::simple(style, &text)
                                .with_style(Style {
                                    width: Val::Px(width),
                                    ..default()
                                })
                                .add(row);
                        }
                    });
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scores(board: &Leaderboard) -> Vec<u32> {
        board.runs.iter().map(|run| run.score).collect()
    }

    #[test]
    fn board_keeps_the_best_ten_and_earlier_runs_win_ties() {
        let mut board = Leaderboard::default();
        for score in [30, 10, 20] {
            board.insert(RunRecord::new("a".into(), score, 1.));
        }
        assert_eq!(scores(&board), [30, 20, 10]);

        let tie = RunRecord::new("b".into(), 20, 1.);
        let id = tie.id.clone();
        board.insert(tie);
        assert_eq!(board.rank(&id), Some(3));

        for _ in 0..7 {
            board.insert(RunRecord::new("c".into(), 50, 1.));
        }
        assert_eq!(board.runs.len(), MAX_RUNS);
        let low = RunRecord::new("d".into(), 1, 1.);
        let id = low.id.clone();
        board.insert(low);
        assert_eq!(board.rank(&id), None);
        assert_eq!(board.runs.len(), MAX_RUNS);
    }

    #[test]
    fn names_are_limited_to_characters_the_font_can_show() {
        let mut name = String::new();
        for c in "Zoë\u{8}\r👻 日1".chars() {
            push_char(&mut name, c);
        }
        assert_eq!(name, "Zoë 1");
        for _ in 0..40 {
            push_char(&mut name, 'x');
        }
        assert_eq!(name.chars().count(), MAX_NAME);
    }
}
