#![allow(clippy::type_complexity)]

use bevy::prelude::*;
use bevy_persistent::Persistent;

use crate::{
    config::{GameOptions, GameScore, Keybinds},
    input::Bind,
    load::GameAssets,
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
                    handle_mute_button,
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

#[derive(Component)]
struct MuteButton;

// ·······
// Systems
// ·······

fn mute_button_label(muted: bool) -> &'static str {
    if muted {
        "Unmute"
    } else {
        "Mute"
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

                        UIButton::new(&style, mute_button_label(opts.muted), Some(MuteButton))
                            .with_width(Val::Auto)
                            .with_min_width(Val::Px(96.))
                            .with_height(Val::Auto)
                            .with_padding(UiRect::axes(Val::Px(12.), Val::Px(6.)))
                            .add(top_right);
                    });
            });
        }
    }
}

fn update_hud(
    score: Res<Persistent<GameScore>>,
    tiles: Res<TilesAvailable>,
    style: Res<UIStyle>,
    mut hints: Query<&mut Visibility, With<ControlHint>>,
    mut score_text: Query<&mut Text, (With<ScoreText>, Without<TilesText>)>,
    mut tiles_text: Query<&mut Text, (With<TilesText>, Without<ScoreText>)>,
) {
    for mut visible in &mut hints {
        *visible = if score.score < 25 {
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

fn handle_mute_button(
    mut opts: ResMut<Persistent<GameOptions>>,
    mut text: Query<&mut Text>,
    mut buttons: Query<
        (&Interaction, &Children, &mut BackgroundColor),
        (With<MuteButton>, Changed<Interaction>),
    >,
) {
    for (inter, children, mut bg) in &mut buttons {
        let Some(mut text) = children
            .iter()
            .next()
            .and_then(|child| text.get_mut(*child).ok())
        else {
            continue;
        };

        match inter {
            Interaction::Pressed => {
                bg.0 = opts.color.dark;
                text.sections[0].style.color = opts.color.light;

                opts.update(|opts| {
                    opts.muted = !opts.muted;
                })
                .unwrap_or_else(|e| error!("Failed to update mute option: {}", e));

                text.sections[0].value = mute_button_label(opts.muted).to_string();
            }
            Interaction::Hovered => {
                bg.0 = opts.color.mid;
                text.sections[0].style.color = opts.color.dark;
            }
            Interaction::None => {
                bg.0 = opts.color.light;
                text.sections[0].style.color = opts.color.dark;
            }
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
    fn mute_button_label_reflects_state() {
        assert_eq!(mute_button_label(false), "Mute");
        assert_eq!(mute_button_label(true), "Unmute");
    }

    #[test]
    fn clicking_mute_button_toggles_muted_option_and_label() {
        let mut app = App::new();
        let path = std::env::temp_dir().join(format!(
            "charon_mute_test_{}.toml",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);

        app.insert_resource(
            Persistent::<GameOptions>::builder()
                .name("options")
                .format(StorageFormat::Toml)
                .path(&path)
                .default(GameOptions::default())
                .build()
                .expect("failed to build test GameOptions"),
        );
        app.add_systems(Update, handle_mute_button);

        let text_entity = app
            .world
            .spawn(TextBundle::from_section("Mute", TextStyle::default()))
            .id();
        let button_entity = app
            .world
            .spawn((ButtonBundle::default(), MuteButton))
            .push_children(&[text_entity])
            .id();

        app.update();
        assert!(!app.world.resource::<Persistent<GameOptions>>().muted);

        *app.world.get_mut::<Interaction>(button_entity).unwrap() = Interaction::Pressed;
        app.update();
        assert!(app.world.resource::<Persistent<GameOptions>>().muted);
        assert_eq!(
            app.world.get::<Text>(text_entity).unwrap().sections[0].value,
            "Unmute"
        );

        *app.world.get_mut::<Interaction>(button_entity).unwrap() = Interaction::Hovered;
        app.update();
        assert!(app.world.resource::<Persistent<GameOptions>>().muted);

        *app.world.get_mut::<Interaction>(button_entity).unwrap() = Interaction::Pressed;
        app.update();
        assert!(!app.world.resource::<Persistent<GameOptions>>().muted);
        assert_eq!(
            app.world.get::<Text>(text_entity).unwrap().sections[0].value,
            "Mute"
        );

        let _ = std::fs::remove_file(&path);
    }
}
