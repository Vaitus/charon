//! Fast forward for testing. Available in debug builds, and on the web with `?debug` in the
//! URL. Runs that used it are not saved.

use std::time::Duration;

use bevy::prelude::*;

use crate::{
    ui::{UIStyle, UiNode, UI_LAYER},
    GameState,
};

const SPEEDS: [f32; 4] = [1., 2., 4., 8.];

// Wells and entrances handle one spirit per tick, and ticks are at least 0.18 s apart. With
// longer frames they would fall behind, so on a slow machine the game slows down instead.
pub const MAX_STEP: f32 = 0.15;
const DEFAULT_MAX_DELTA: Duration = Duration::from_millis(250);

// ······
// Plugin
// ······

pub struct SpeedPlugin;

impl Plugin for SpeedPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RunAltered>()
            .add_systems(OnExit(GameState::End), |mut altered: ResMut<RunAltered>| {
                altered.0 = false
            });
        if !enabled() {
            return;
        }
        app.add_systems(OnEnter(GameState::Play), init_label)
            .add_systems(OnExit(GameState::Play), exit_label)
            .add_systems(
                Update,
                (change_speed, show_speed)
                    .chain()
                    .run_if(in_state(GameState::Play)),
            );
    }
}

// ·········
// Resources
// ·········

/// Whether the current run was sped up, which disqualifies it from the leaderboard.
#[derive(Resource, Default)]
pub struct RunAltered(pub bool);

// ··········
// Components
// ··········

#[derive(Component)]
struct SpeedLabel;

// ·······
// Systems
// ·······

fn init_label(mut cmd: Commands, style: Res<UIStyle>, node: Query<Entity, With<UiNode>>) {
    let Some(mut node) = node.get_single().ok().and_then(|node| cmd.get_entity(node)) else {
        return;
    };
    node.with_children(|parent| {
        parent.spawn((
            TextBundle::from_section("", style.text.clone()).with_style(Style {
                position_type: PositionType::Absolute,
                top: Val::Px(8.),
                ..default()
            }),
            SpeedLabel,
            UI_LAYER,
        ));
    });
}

fn exit_label(mut cmd: Commands, label: Query<Entity, With<SpeedLabel>>) {
    for entity in &label {
        cmd.entity(entity).despawn_recursive();
    }
}

fn change_speed(
    keyboard: Res<Input<KeyCode>>,
    mut time: ResMut<Time<Virtual>>,
    mut altered: ResMut<RunAltered>,
) {
    let speed = time.relative_speed();
    let next = if keyboard.just_pressed(KeyCode::Period) {
        step(speed, 1)
    } else if keyboard.just_pressed(KeyCode::Comma) {
        step(speed, -1)
    } else {
        speed
    };
    if next != speed {
        time.set_relative_speed(next);
        time.set_max_delta(max_delta(next));
    }
    // The speed carries over to the next run, so check it even without a key press.
    if next != 1. {
        altered.0 = true;
    }
}

fn show_speed(
    time: Res<Time<Virtual>>,
    altered: Res<RunAltered>,
    mut label: Query<&mut Text, With<SpeedLabel>>,
) {
    for mut text in &mut label {
        let saved = if altered.0 {
            "     ·     not saved"
        } else {
            ""
        };
        let value = format!("Speed {}x  ( , . ){saved}", time.relative_speed());
        if text.sections[0].value != value {
            text.sections[0].value = value;
        }
    }
}

// ·····
// Extra
// ·····

fn step(speed: f32, change: isize) -> f32 {
    let index = SPEEDS.iter().position(|s| *s == speed).unwrap_or(0);
    let last = SPEEDS.len() - 1;
    SPEEDS[index.saturating_add_signed(change).min(last)]
}

fn max_delta(speed: f32) -> Duration {
    if speed > 1. {
        Duration::from_secs_f32(MAX_STEP / speed)
    } else {
        DEFAULT_MAX_DELTA
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn enabled() -> bool {
    cfg!(debug_assertions)
}

#[cfg(target_arch = "wasm32")]
fn enabled() -> bool {
    cfg!(debug_assertions)
        || web_sys::window()
            .and_then(|window| window.location().search().ok())
            .is_some_and(|query| {
                query
                    .trim_start_matches('?')
                    .split('&')
                    .any(|param| param == "debug" || param.starts_with("debug="))
            })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_steps_stay_in_range_and_never_outrun_the_timers() {
        assert_eq!(step(1., -1), 1.);
        assert_eq!(step(1., 1), 2.);
        assert_eq!(step(8., 1), 8.);
        assert_eq!(step(8., -1), 4.);
        assert_eq!(max_delta(1.), DEFAULT_MAX_DELTA);
        for speed in &SPEEDS[1..] {
            assert!(max_delta(*speed).as_secs_f32() * speed <= MAX_STEP + 1e-4);
        }
    }

    #[test]
    fn a_run_stays_altered_after_returning_to_normal_speed() {
        let mut app = App::new();
        app.init_resource::<Time<Virtual>>()
            .init_resource::<Input<KeyCode>>()
            .init_resource::<RunAltered>()
            .add_systems(Update, change_speed);
        app.update();
        assert!(!app.world.resource::<RunAltered>().0);

        for (key, speed) in [(KeyCode::Period, 2.), (KeyCode::Comma, 1.)] {
            let mut keys = app.world.resource_mut::<Input<KeyCode>>();
            keys.reset_all();
            keys.press(key);
            app.update();
            assert_eq!(
                app.world.resource::<Time<Virtual>>().relative_speed(),
                speed
            );
            assert!(app.world.resource::<RunAltered>().0);
        }
    }
}
