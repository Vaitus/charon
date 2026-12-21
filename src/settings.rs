#![allow(clippy::type_complexity)]

use bevy::{
    prelude::*,
    ui::{FocusPolicy, RelativeCursorPosition},
};

use crate::{
    config::{ColorPalette, GameOptions, Persistent},
    leaderboard::layout_name_field,
    ui::*,
};

const SLIDER_STEP: f32 = 0.05;
const WIDGET_WIDTH: Val = Val::Px(220.);

// ······
// Plugin
// ······

// The systems update the widgets in place. Rebuilding the page on every change would
// restart the hover animation and drop the slider being dragged.
pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                (press_toggle, press_text_size, drag_slider),
                (show_toggles, show_sliders).run_if(resource_changed::<Persistent<GameOptions>>()),
            )
                .chain(),
        );
    }
}

// ··········
// Components
// ··········

#[derive(Component, Clone, Copy)]
enum Toggle {
    Sound,
    ShowHints,
    PauseUnfocused,
    ReduceFlashing,
}

impl Toggle {
    fn get(self, opts: &GameOptions) -> bool {
        match self {
            Toggle::Sound => !opts.muted,
            Toggle::ShowHints => opts.show_hints,
            Toggle::PauseUnfocused => opts.pause_unfocused,
            Toggle::ReduceFlashing => opts.reduce_flashing,
        }
    }

    fn flip(self, opts: &mut GameOptions) {
        let value = match self {
            Toggle::Sound => &mut opts.muted,
            Toggle::ShowHints => &mut opts.show_hints,
            Toggle::PauseUnfocused => &mut opts.pause_unfocused,
            Toggle::ReduceFlashing => &mut opts.reduce_flashing,
        };
        *value = !*value;
    }
}

#[derive(Component, Clone, Copy)]
enum Slider {
    Music,
    Effects,
}

impl Slider {
    fn get(self, opts: &GameOptions) -> f32 {
        match self {
            Slider::Music => opts.music_volume,
            Slider::Effects => opts.effects_volume,
        }
    }

    fn set(self, opts: &mut GameOptions, value: f32) {
        match self {
            Slider::Music => opts.music_volume = value,
            Slider::Effects => opts.effects_volume = value,
        }
    }
}

#[derive(Component)]
struct SliderFill(Slider);

#[derive(Component)]
struct SliderText(Slider);

#[derive(Component)]
struct TextSize;

// ·······
// Systems
// ·······

fn press_toggle(
    mut opts: ResMut<Persistent<GameOptions>>,
    buttons: Query<(&Interaction, &Toggle), Changed<Interaction>>,
) {
    for (inter, toggle) in &buttons {
        if *inter == Interaction::Pressed {
            opts.update(|opts| toggle.flip(opts))
                .unwrap_or_else(|e| error!("Failed to save options: {}", e));
        }
    }
}

fn press_text_size(
    mut opts: ResMut<Persistent<GameOptions>>,
    buttons: Query<&Interaction, (With<TextSize>, Changed<Interaction>)>,
) {
    if buttons.iter().any(|inter| *inter == Interaction::Pressed) {
        opts.update(|opts| opts.font_size = opts.font_size.next())
            .unwrap_or_else(|e| error!("Failed to save options: {}", e));
    }
}

fn drag_slider(
    mut opts: ResMut<Persistent<GameOptions>>,
    sliders: Query<(&Interaction, &RelativeCursorPosition, &Slider)>,
) {
    for (inter, cursor, slider) in &sliders {
        let Some(pos) = cursor.normalized.filter(|_| *inter == Interaction::Pressed) else {
            continue;
        };
        let value = snap(pos.x);
        // Saving on every frame of a drag would be wasteful.
        if (value - slider.get(&opts)).abs() < SLIDER_STEP / 2. {
            continue;
        }
        opts.update(|opts| slider.set(opts, value))
            .unwrap_or_else(|e| error!("Failed to save options: {}", e));
    }
}

fn show_toggles(
    opts: Res<Persistent<GameOptions>>,
    mut buttons: Query<(&Toggle, &Children, &mut ButtonColors)>,
    mut text: Query<&mut Text>,
) {
    for (toggle, children, mut colors) in &mut buttons {
        let on = toggle.get(&opts);
        *colors = ButtonColors::new(&opts.color, on);
        for child in children {
            if let Ok(mut text) = text.get_mut(*child) {
                text.sections[0].value = on_off(on).to_string();
            }
        }
    }
}

fn show_sliders(
    opts: Res<Persistent<GameOptions>>,
    mut fills: Query<(&SliderFill, &mut Style)>,
    mut labels: Query<(&SliderText, &mut Text)>,
) {
    for (fill, mut style) in &mut fills {
        style.width = Val::Percent(fill.0.get(&opts) * 100.);
    }
    for (label, mut text) in &mut labels {
        text.sections[0].value = percent(label.0.get(&opts));
    }
}

// ·····
// Extra
// ·····

fn snap(value: f32) -> f32 {
    // Dividing by a whole number of steps keeps values like 0.35 exact when saved.
    let steps = (1. / SLIDER_STEP).round();
    (value.clamp(0., 1.) * steps).round() / steps
}

fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.)
}

fn on_off(on: bool) -> &'static str {
    if on {
        "On"
    } else {
        "Off"
    }
}

fn toggle_row(
    parent: &mut ChildBuilder,
    style: &UIStyle,
    opts: &GameOptions,
    label: &str,
    toggle: Toggle,
) {
    let on = toggle.get(opts);
    UIOption::new(style, label).add(parent, |row| {
        UIButton::new(style, on_off(on), Some(toggle))
            .with_width(Val::Px(88.))
            .with_colors(ButtonColors::new(&opts.color, on))
            .add(row);
    });
}

fn slider_row(
    parent: &mut ChildBuilder,
    style: &UIStyle,
    opts: &GameOptions,
    label: &str,
    slider: Slider,
) {
    let ColorPalette { light, mid, dark } = opts.color;
    let value = slider.get(opts);
    UIOption::new(style, label).add(parent, |row| {
        UIText::new(style, &percent(value), Some(SliderText(slider))).add(row);
        row.spawn((
            ButtonBundle {
                style: Style {
                    width: WIDGET_WIDTH,
                    height: Val::Px(28.),
                    margin: UiRect::vertical(Val::Px(6.)),
                    border: UiRect::all(Val::Px(3.)),
                    ..default()
                },
                background_color: mix(dark, light, 0.15).into(),
                border_color: light.into(),
                ..default()
            },
            RelativeCursorPosition::default(),
            slider,
            UI_LAYER,
        ))
        .with_children(|track| {
            track.spawn((
                NodeBundle {
                    style: Style {
                        width: Val::Percent(value * 100.),
                        height: Val::Percent(100.),
                        ..default()
                    },
                    background_color: mid.into(),
                    focus_policy: FocusPolicy::Pass,
                    ..default()
                },
                SliderFill(slider),
                UI_LAYER,
            ));
        });
    });
}

pub fn layout_sound(parent: &mut ChildBuilder, style: &UIStyle, opts: &GameOptions) {
    toggle_row(parent, style, opts, "Sound", Toggle::Sound);
    slider_row(parent, style, opts, "Music", Slider::Music);
    slider_row(parent, style, opts, "Effects", Slider::Effects);
}

pub fn layout_game(parent: &mut ChildBuilder, style: &UIStyle, opts: &GameOptions) {
    layout_name_field(parent, style, &opts.player_name);
    toggle_row(
        parent,
        style,
        opts,
        "Pause when unfocused",
        Toggle::PauseUnfocused,
    );
    toggle_row(parent, style, opts, "Control hints", Toggle::ShowHints);
}

pub fn layout_display(parent: &mut ChildBuilder, style: &UIStyle, opts: &GameOptions) {
    UIOption::new(style, "Text size").add(parent, |row| {
        UIButton::new(style, opts.font_size.label(), Some(TextSize))
            .with_width(Val::Px(120.))
            .add(row);
    });
    toggle_row(
        parent,
        style,
        opts,
        "Reduce flashing",
        Toggle::ReduceFlashing,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_snaps_to_steps_and_stays_in_range() {
        assert_eq!(snap(-0.4), 0.);
        assert_eq!(snap(1.7), 1.);
        assert_eq!(snap(0.36), 0.35);
        assert_eq!(percent(snap(0.36)), "35%");
    }
}
