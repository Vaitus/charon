#![allow(clippy::type_complexity)]

use bevy::prelude::*;
use bevy_persistent::Persistent;

use crate::{
    config::{GameOptions, GameScore, Keybinds},
    input::Bind,
    load::GameAssets,
    menu::MenuState,
    tilemap::TilesAvailable,
    ui::*,
    GameState,
};

// ······
// Plugin
// ······

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Play), init_hud)
            .add_systems(
                Update,
                (
                    update_hud.run_if(resource_exists::<TilesAvailable>()),
                    handle_buttons,
                    show_muted,
                )
                    .run_if(in_state(GameState::Play)),
            )
            .add_systems(OnExit(GameState::Play), exit_hud);
    }
}

// ··········
// Components
// ··········

#[derive(Component)]
struct HudRoot;

#[derive(Component)]
struct ScoreText;

#[derive(Component)]
struct TilesText;

#[derive(Component)]
struct ControlHint;

#[derive(Component, Clone, Copy, PartialEq)]
enum HudButton {
    Mute,
    Pause,
}

// ·······
// Systems
// ·······

fn mute_icon(assets: &GameAssets, muted: bool) -> Handle<Image> {
    if muted {
        assets.sound_off_icon.clone()
    } else {
        assets.sound_on_icon.clone()
    }
}

fn init_hud(
    mut cmd: Commands,
    game_assets: Res<GameAssets>,
    keys: Res<Persistent<Keybinds>>,
    style: Res<UIStyle>,
    opts: Res<Persistent<GameOptions>>,
    mut node: Query<Entity, With<UiNode>>,
) {
    // HUD layout
    if let Ok(node) = node.get_single_mut() {
        if let Some(mut node) = cmd.get_entity(node) {
            node.with_children(|parent| {
                let right = Bind::Mouse(MouseButton::Right);
                let erase = if keys.erase.contains(&right) && !keys.interact.contains(&right) && !keys.pause.contains(&right) {
                    "Right-drag to erase"
                } else {
                    "See Settings for erase controls"
                };
                let undo = if cfg!(target_os = "macos") { "Cmd+Z" } else { "Ctrl+Z" };
                let mut hint = style.text.clone();
                hint.font_size *= 0.8;
                parent.spawn((
                    TextBundle::from_section(
                        format!("Drag to draw or branch     ·     Drag back to trim     ·     {erase}     ·     {undo} to undo"),
                        hint,
                    ).with_text_alignment(TextAlignment::Center)
                     .with_style(Style {
                         position_type: PositionType::Absolute,
                         bottom: Val::Px(14.),
                         max_width: Val::Percent(96.),
                         ..default()
                     }),
                    ControlHint,
                    HudRoot,
                    UI_LAYER,
                ));
                parent
                    .spawn((
                        NodeBundle {
                            style: Style {
                                position_type: PositionType::Absolute,
                                left: Val::Px(5.0),
                                top: Val::Px(5.0),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                column_gap: Val::Px(4.),
                                ..default()
                            },
                            ..default()
                        },
                        HudRoot,
                        UI_LAYER,
                    ))
                    .with_children(|tiles| {
                        tiles.spawn((
                            ImageBundle {
                                image: UiImage {
                                    texture: game_assets.river_icon.clone(),
                                    ..default()
                                },
                                style: Style {
                                    width: Val::Px(style.text.font_size + 4.),
                                    ..default()
                                },
                                ..default()
                            },
                            UI_LAYER,
                        ));

                        UIText::new(&style, "0", Some(TilesText)).add(tiles);
                    });

                parent
                    .spawn((
                        NodeBundle {
                            style: Style {
                                position_type: PositionType::Absolute,
                                right: Val::Px(5.0),
                                top: Val::Px(5.0),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                column_gap: Val::Px(12.),
                                ..default()
                            },
                            ..default()
                        },
                        HudRoot,
                        UI_LAYER,
                    ))
                    .with_children(|top_right| {
                        top_right
                            .spawn((
                                NodeBundle {
                                    style: Style {
                                        flex_direction: FlexDirection::Row,
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        column_gap: Val::Px(4.),
                                        ..default()
                                    },
                                    ..default()
                                },
                                UI_LAYER,
                            ))
                            .with_children(|score| {
                                UIText::new(&style, "0", Some(ScoreText)).add(score);

                                score.spawn((
                                    ImageBundle {
                                        image: UiImage {
                                            texture: game_assets.coin_icon.clone(),
                                            ..default()
                                        },
                                        style: Style {
                                            width: Val::Px(style.text.font_size + 4.),
                                            ..default()
                                        },
                                        ..default()
                                    },
                                    UI_LAYER,
                                ));
                            });

                        spawn_icon_button(
                            top_right,
                            mute_icon(&game_assets, opts.muted),
                            HudButton::Mute,
                        );
                        spawn_icon_button(
                            top_right,
                            game_assets.pause_icon.clone(),
                            HudButton::Pause,
                        );
                    });
            });
        }
    }
}

fn update_hud(
    score: Res<Persistent<GameScore>>,
    tiles: Res<TilesAvailable>,
    style: Res<UIStyle>,
    opts: Res<Persistent<GameOptions>>,
    mut hints: Query<&mut Visibility, With<ControlHint>>,
    mut score_text: Query<&mut Text, (With<ScoreText>, Without<TilesText>)>,
    mut tiles_text: Query<&mut Text, (With<TilesText>, Without<ScoreText>)>,
) {
    for mut visible in &mut hints {
        *visible = if opts.show_hints && score.score < 25 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for mut text in score_text.iter_mut() {
        text.sections[0].value = format!("{}", score.score);
    }
    for mut text in tiles_text.iter_mut() {
        text.sections[0].value = format!("{}", tiles.0);
        text.sections[0].style.color = if tiles.0 == 0 {
            Color::rgb(0.9, 0.4, 0.6)
        } else {
            style.text.color
        };
        text.sections[0].style.font_size = if tiles.0 == 0 {
            style.text.font_size * 1.2
        } else {
            style.text.font_size
        };
    }
}

fn handle_buttons(
    mut opts: ResMut<Persistent<GameOptions>>,
    mut game_state: ResMut<NextState<GameState>>,
    mut menu_state: ResMut<NextState<MenuState>>,
    buttons: Query<(&Interaction, &HudButton), Changed<Interaction>>,
) {
    for (inter, button) in &buttons {
        if *inter != Interaction::Pressed {
            continue;
        }
        match button {
            HudButton::Mute => {
                opts.update(|opts| opts.muted = !opts.muted)
                    .unwrap_or_else(|e| error!("Failed to save options: {}", e));
            }
            HudButton::Pause => {
                menu_state.set(MenuState::Main);
                game_state.set(GameState::Menu);
            }
        }
    }
}

// The mute key changes the option too, so follow the option and not the button.
fn show_muted(
    opts: Res<Persistent<GameOptions>>,
    assets: Res<GameAssets>,
    mut buttons: Query<(&HudButton, &mut UiImage)>,
) {
    if !opts.is_changed() {
        return;
    }
    for (button, mut image) in &mut buttons {
        if *button == HudButton::Mute {
            image.texture = mute_icon(&assets, opts.muted);
        }
    }
}

fn exit_hud(mut cmd: Commands, hud: Query<Entity, With<HudRoot>>) {
    for entity in hud.iter() {
        cmd.entity(entity).despawn_recursive();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_persistent::{Persistent, StorageFormat};

    #[test]
    fn mute_button_toggles_once_per_press_and_swaps_the_icon() {
        let mut app = App::new();
        let path = std::env::temp_dir().join(format!("charon_mute_{}.toml", rand::random::<u64>()));
        let options = Persistent::<GameOptions>::builder()
            .name("options")
            .format(StorageFormat::Toml)
            .path(&path)
            .default(GameOptions::default())
            .build()
            .unwrap();
        let icon = |id| Handle::weak_from_u128(id);
        app.insert_resource(options)
            .insert_resource(GameAssets {
                start_screen: default(),
                coin_icon: default(),
                river_icon: default(),
                sound_on_icon: icon(1),
                sound_off_icon: icon(2),
                pause_icon: icon(3),
                music: default(),
            })
            .add_state::<GameState>()
            .add_state::<MenuState>()
            .add_systems(Update, (handle_buttons, show_muted).chain());
        let button = app
            .world
            .spawn((ButtonBundle::default(), HudButton::Mute))
            .id();

        for (inter, muted) in [
            (Interaction::None, false),
            (Interaction::Pressed, true),
            (Interaction::Hovered, true),
            (Interaction::Pressed, false),
        ] {
            *app.world.get_mut::<Interaction>(button).unwrap() = inter;
            app.update();
            // Holding the button must not toggle again
            app.update();
            assert_eq!(app.world.resource::<Persistent<GameOptions>>().muted, muted);
            let image = app.world.get::<UiImage>(button).unwrap();
            assert_eq!(image.texture, icon(if muted { 2 } else { 1 }));
        }
        std::fs::remove_file(path).unwrap();
    }
}
