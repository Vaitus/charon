#![allow(clippy::too_many_arguments)]
#![allow(clippy::type_complexity)]

use crate::{
    config::{GameOptions, GameScore, Keybinds, Persistent},
    input::Bind,
    leaderboard::{edit_name, layout_leaderboard, LastRun, Leaderboard, NameEdit},
    load::GameAssets,
    settings::{layout_display, layout_game, layout_sound},
    speed::RunAltered,
    tilemap::NeedsReset,
    ui::*,
    GameState,
};
use bevy::{prelude::*, reflect::Struct, window::WindowFocused};

// ······
// Plugin
// ······

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_state::<MenuState>()
            .add_systems(
                Update,
                (
                    (draw_menu, handle_buttons).run_if(in_state(GameState::Menu)),
                    remap_keybind.run_if(in_state(MenuState::Rebinding)),
                    // Escape also cancels name editing. Look at it before the editor does.
                    navigate_back.before(edit_name),
                    pause_unfocused,
                ),
            )
            .add_systems(OnExit(GameState::Menu), exit_menu);
    }
}

#[derive(States, Debug, Default, Clone, Copy, Eq, PartialEq, Hash)]
pub enum MenuState {
    #[default]
    Main,
    Leaderboard,
    Sound,
    Game,
    Display,
    Keybinds,
    Rebinding,
    ConfirmEnd,
    Exit,
}

const SETTINGS_TABS: [(&str, MenuState); 4] = [
    ("Sound", MenuState::Sound),
    ("Game", MenuState::Game),
    ("Display", MenuState::Display),
    ("Controls", MenuState::Keybinds),
];

// ·········
// Resources
// ·········

#[derive(Resource)]
struct KeyBeingRebound(String);

// ··········
// Components
// ··········

#[derive(Component)]
pub enum MenuButton {
    Play,
    EndRun,
    Go(MenuState),
    RemapKeybind(String),
    ResetKeybinds,
}

// ·······
// Systems
// ·······

fn handle_buttons(
    mut cmd: Commands,
    mut game_state: ResMut<NextState<GameState>>,
    mut menu_state: ResMut<NextState<MenuState>>,
    buttons: Query<(&Interaction, &MenuButton), Changed<Interaction>>,
    mut keybinds: ResMut<Persistent<Keybinds>>,
) {
    for (inter, button) in &buttons {
        if *inter != Interaction::Pressed {
            continue;
        }
        match button {
            MenuButton::Play => game_state.set(GameState::Play),
            MenuButton::EndRun => game_state.set(GameState::End),
            MenuButton::Go(state) => menu_state.set(*state),
            MenuButton::RemapKeybind(key) => {
                menu_state.set(MenuState::Rebinding);
                cmd.insert_resource(KeyBeingRebound(key.clone()));
            }
            MenuButton::ResetKeybinds => {
                keybinds
                    .revert_to_default()
                    .unwrap_or_else(|e| error!("Failed to reset keybinds: {}", e));
            }
        }
    }
}

fn draw_menu(
    mut cmd: Commands,
    game_state: Res<State<GameState>>,
    state: Res<State<MenuState>>,
    style: Res<UIStyle>,
    keybinds: Res<Persistent<Keybinds>>,
    opts: Res<Persistent<GameOptions>>,
    score: Res<Persistent<GameScore>>,
    board: Res<Persistent<Leaderboard>>,
    last_run: Option<Res<LastRun>>,
    rebind_key: Option<Res<KeyBeingRebound>>,
    needs_reset: Option<Res<NeedsReset>>,
    altered: Res<RunAltered>,
    assets: Res<GameAssets>,
    node: Query<Entity, With<UiNode>>,
) {
    if !game_state.is_changed()
        && !state.is_changed()
        && !style.is_changed()
        && !keybinds.is_changed()
    {
        return;
    }
    let Some(mut node) = node.get_single().ok().and_then(|node| cmd.get_entity(node)) else {
        return;
    };

    node.despawn_descendants();
    node.with_children(|parent| match state.get() {
        MenuState::Main => layout_main(
            parent,
            &style,
            score.best_score,
            &assets.start_screen,
            needs_reset.is_none(),
        ),
        MenuState::Leaderboard => {
            layout_leaderboard(parent, &style, &board, last_run.as_deref());
            back_button(parent, &style);
        }
        tab @ (MenuState::Sound | MenuState::Game | MenuState::Display | MenuState::Keybinds) => {
            layout_settings(parent, &style, &opts, &keybinds, *tab)
        }
        MenuState::Rebinding => {
            let key = rebind_key.as_ref().map_or("", |key| &key.0);
            layout_rebinding(parent, &style, key);
        }
        MenuState::ConfirmEnd => layout_confirm_end(parent, &style, score.score, altered.0),
        MenuState::Exit => {}
    });
}

fn exit_menu(
    mut cmd: Commands,
    mut next_state: ResMut<NextState<MenuState>>,
    node: Query<Entity, With<UiNode>>,
) {
    if let Some(mut entity) = node.get_single().ok().and_then(|node| cmd.get_entity(node)) {
        entity.despawn_descendants();
    }
    next_state.set(MenuState::Exit);
}

// The pause key opens the menu, goes back one page, and resumes from the main page.
fn navigate_back(
    game_state: Res<State<GameState>>,
    menu_state: Res<State<MenuState>>,
    mut next_game_state: ResMut<NextState<GameState>>,
    mut next_menu_state: ResMut<NextState<MenuState>>,
    needs_reset: Option<Res<NeedsReset>>,
    edit: Res<NameEdit>,
    input: Res<Input<Bind>>,
    keybinds: Res<Persistent<Keybinds>>,
) {
    if edit.active() || !keybinds.pause.iter().any(|bind| input.just_pressed(*bind)) {
        return;
    }
    match (game_state.get(), menu_state.get()) {
        // `remap_keybind` reads the key itself.
        (GameState::Loading, _) | (GameState::Menu, MenuState::Rebinding) => {}
        (GameState::Menu, MenuState::Main) => {
            if needs_reset.is_none() {
                next_game_state.set(GameState::Play);
            }
        }
        (GameState::Menu, _) => next_menu_state.set(MenuState::Main),
        (GameState::Play | GameState::End, _) => {
            next_menu_state.set(MenuState::Main);
            next_game_state.set(GameState::Menu);
        }
    }
}

fn pause_unfocused(
    state: Res<State<GameState>>,
    opts: Res<Persistent<GameOptions>>,
    mut next_game_state: ResMut<NextState<GameState>>,
    mut next_menu_state: ResMut<NextState<MenuState>>,
    mut focus: EventReader<WindowFocused>,
) {
    let lost = focus.read().fold(false, |_, event| !event.focused);
    if lost && opts.pause_unfocused && *state.get() == GameState::Play {
        next_menu_state.set(MenuState::Main);
        next_game_state.set(GameState::Menu);
    }
}

fn remap_keybind(
    mut cmd: Commands,
    mut menu_state: ResMut<NextState<MenuState>>,
    rebind_key: Option<Res<KeyBeingRebound>>,
    mut keybinds: ResMut<Persistent<Keybinds>>,
    keyboard: Res<Input<KeyCode>>,
    mouse: Res<Input<MouseButton>>,
    gamepad_buttons: Res<Input<GamepadButton>>,
) {
    let Some(rebind_key) = rebind_key else {
        return;
    };
    let bind = if let Some(key) = keyboard.get_just_pressed().next() {
        Bind::Key(*key)
    } else if let Some(button) = mouse
        .get_just_pressed()
        .find(|button| **button != MouseButton::Left)
    {
        Bind::Mouse(*button)
    } else if let Some(button) = gamepad_buttons.get_just_pressed().next() {
        Bind::Gamepad(button.button_type)
    } else {
        return;
    };

    // Escape cancels, so that it can't be taken away from pause by accident.
    if bind != Bind::Key(KeyCode::Escape) || rebind_key.0 == "pause" {
        info!("Remapping {} to {:?}", rebind_key.0, bind);
        keybinds
            .update(|keybinds| {
                // Remove the keybind from all fields
                for i in 0..keybinds.field_len() {
                    if let Some(value) = keybinds
                        .field_at_mut(i)
                        .and_then(|field| field.downcast_mut::<Vec<Bind>>())
                    {
                        value.retain(|b| b != &bind);
                    }
                }

                // Add the keybind to the field
                if let Some(value) = keybinds
                    .field_mut(&rebind_key.0)
                    .and_then(|field| field.downcast_mut::<Vec<Bind>>())
                {
                    value.push(bind);
                }
            })
            .unwrap_or_else(|e| error!("Failed to remap keybind: {}", e));
    }

    cmd.remove_resource::<KeyBeingRebound>();
    menu_state.set(MenuState::Keybinds);
}

// ·····
// Extra
// ·····

pub fn button_row(parent: &mut ChildBuilder, children: impl FnOnce(&mut ChildBuilder)) {
    parent
        .spawn((
            NodeBundle {
                style: Style {
                    // Lets the buttons shrink in narrow windows
                    max_width: Val::Percent(96.),
                    column_gap: Val::Px(16.),
                    margin: UiRect::vertical(Val::Px(8.)),
                    ..default()
                },
                ..default()
            },
            UI_LAYER,
        ))
        .with_children(children);
}

fn back_button(parent: &mut ChildBuilder, style: &UIStyle) {
    UIButton::new(style, "Back", Some(MenuButton::Go(MenuState::Main))).add(parent);
}

fn layout_main(
    parent: &mut ChildBuilder,
    style: &UIStyle,
    best_score: u32,
    background: &Handle<Image>,
    paused: bool,
) {
    // Background image
    parent.spawn((
        ImageBundle {
            image: background.clone().into(),
            style: Style {
                width: Val::Percent(100.),
                position_type: PositionType::Absolute,
                left: Val::Px(0.),
                ..default()
            },
            ..default()
        },
        UI_LAYER,
    ));

    UIText::simple(style, "Entities' repose")
        .with_title()
        .add(parent);
    if best_score > 0 {
        UIText::simple(style, &format!("Most saved: {}", best_score)).add(parent);
    }

    button_row(parent, |row| {
        let play = if paused { "Resume" } else { "Play" };
        UIButton::new(style, play, Some(MenuButton::Play)).add(row);
        for (label, state) in [
            ("Leaderboard", MenuState::Leaderboard),
            ("Settings", MenuState::Sound),
        ] {
            UIButton::new(style, label, Some(MenuButton::Go(state))).add(row);
        }
        if paused {
            UIButton::new(
                style,
                "End run",
                Some(MenuButton::Go(MenuState::ConfirmEnd)),
            )
            .add(row);
        }
    });

    // Keep the text above the boat. The image scales with the width, and so do margins.
    parent.spawn(NodeBundle {
        style: Style {
            margin: UiRect::bottom(Val::Percent(43.)),
            ..default()
        },
        ..default()
    });
}

fn layout_confirm_end(parent: &mut ChildBuilder, style: &UIStyle, score: u32, altered: bool) {
    UIText::simple(style, "End this run?")
        .with_title()
        .add(parent);
    let message = if altered {
        "This run was sped up, so its score won't be saved.".to_string()
    } else {
        format!("Your score of {score} will be kept, but you can't continue.")
    };
    UIText::simple(style, &message).add(parent);
    button_row(parent, |row| {
        UIButton::new(style, "Keep playing", Some(MenuButton::Play)).add(row);
        UIButton::new(style, "End run", Some(MenuButton::EndRun)).add(row);
    });
}

fn layout_settings(
    parent: &mut ChildBuilder,
    style: &UIStyle,
    opts: &GameOptions,
    keybinds: &Keybinds,
    current: MenuState,
) {
    UIText::simple(style, "Settings").with_title().add(parent);
    button_row(parent, |row| {
        for (label, tab) in SETTINGS_TABS {
            UIButton::new(style, label, Some(MenuButton::Go(tab)))
                .with_width(Val::Px(128.))
                .with_colors(ButtonColors::new(&opts.color, tab == current))
                .add(row);
        }
    });

    // A fixed height keeps the tabs in place when switching between them.
    parent
        .spawn((
            NodeBundle {
                style: Style {
                    min_height: Val::Px(270.),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(12.),
                    ..default()
                },
                ..default()
            },
            UI_LAYER,
        ))
        .with_children(|page| match current {
            MenuState::Sound => layout_sound(page, style, opts),
            MenuState::Game => layout_game(page, style, opts),
            MenuState::Display => layout_display(page, style, opts),
            _ => layout_keybinds(page, style, keybinds),
        });

    back_button(parent, style);
}

fn keybind_label(name: &str) -> &str {
    match name {
        "interact" => "Draw river",
        "erase" => "Erase river",
        "pause" => "Pause",
        "mute" => "Mute",
        other => other,
    }
}

fn layout_keybinds(parent: &mut ChildBuilder, style: &UIStyle, keybinds: &Keybinds) {
    for (i, value) in keybinds.iter_fields().enumerate() {
        let name = keybinds.name_at(i).unwrap();
        let Some(value) = value.downcast_ref::<Vec<Bind>>() else {
            continue;
        };
        let keys = if value.is_empty() {
            "Not set".to_string()
        } else {
            value
                .iter()
                .map(|bind| bind.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        };
        UIOption::new(style, keybind_label(name)).add(parent, |row| {
            UIButton::new(
                style,
                &keys,
                Some(MenuButton::RemapKeybind(name.to_string())),
            )
            .with_width(Val::Px(280.))
            .with_font_scale(0.85)
            .add(row);
        });
    }
    UIButton::new(style, "Reset controls", Some(MenuButton::ResetKeybinds)).add(parent);
}

fn layout_rebinding(parent: &mut ChildBuilder, style: &UIStyle, key: &str) {
    UIText::simple(
        style,
        &format!("Press a key or button for \"{}\"", keybind_label(key)),
    )
    .add(parent);
    UIButton::new(style, "Cancel", Some(MenuButton::Go(MenuState::Keybinds))).add(parent);
}
