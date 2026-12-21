#![allow(clippy::type_complexity)]

use bevy::{prelude::*, ui_widgets::Activate};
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
                    update_hud.run_if(resource_exists::<TilesAvailable>),
                    show_muted,
                )
                    .run_if(in_state(GameState::Play)),
            )
            .add_systems(OnExit(GameState::Play), exit_hud)
            .add_observer(press_button);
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
    if let Ok(node) = node.single_mut() {
        if let Ok(mut node) = cmd.get_entity(node) {
            node.with_children(|parent| {
                let right = Bind::Mouse(MouseButton::Right);
                let erase = if keys.erase.contains(&right) && !keys.interact.contains(&right) && !keys.pause.contains(&right) {
                    "Right-drag to erase"
                } else {
                    "See Settings for erase controls"
                };
                let undo = if cfg!(target_os = "macos") { "Cmd+Z" } else { "Ctrl+Z" };
                let mut hint = style.text.clone();
                hint.size *= 0.8;
                parent.spawn((
                    Text(format!("Drag to draw or branch     ·     Drag back to trim     ·     {erase}     ·     {undo} to undo")),
                    hint.bundle(),
                    TextLayout::justify(Justify::Center),
                    Node {
                        position_type: PositionType::Absolute,
                        bottom: Val::Px(14.),
                        max_width: Val::Percent(96.),
                        ..default()
                    },
                    ControlHint,
                    HudRoot,
                ));
                parent
                    .spawn((
                        Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(5.0),
                                top: Val::Px(5.0),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                column_gap: Val::Px(4.),
                                ..default()
                            },
                        HudRoot,
                    ))
                    .with_children(|tiles| {
                        tiles.spawn((
                            Node {
                                    width: Val::Px(style.text.size + 4.),
                                    ..default()
                                }, ImageNode::new(game_assets.river_icon.clone()),
                        ));

                        UIText::new(&style, "0", Some(TilesText)).add(tiles);
                    });

                parent
                    .spawn((
                        Node {
                                position_type: PositionType::Absolute,
                                right: Val::Px(5.0),
                                top: Val::Px(5.0),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                column_gap: Val::Px(12.),
                                ..default()
                            },
                        HudRoot,
                    ))
                    .with_children(|top_right| {
                        top_right
                            .spawn((
                                Node {
                                        flex_direction: FlexDirection::Row,
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        column_gap: Val::Px(4.),
                                        ..default()
                                    },
                            ))
                            .with_children(|score| {
                                UIText::new(&style, "0", Some(ScoreText)).add(score);

                                score.spawn((
                                    Node {
                                            width: Val::Px(style.text.size + 4.),
                                            ..default()
                                        }, ImageNode::new(game_assets.coin_icon.clone()),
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
    mut tiles_text: Query<
        (&mut Text, &mut TextColor, &mut TextFont),
        (With<TilesText>, Without<ScoreText>),
    >,
) {
    for mut visible in &mut hints {
        *visible = if opts.show_hints && score.score < 25 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for mut text in score_text.iter_mut() {
        text.0 = format!("{}", score.score);
    }
    for (mut text, mut color, mut font) in tiles_text.iter_mut() {
        text.0 = format!("{}", tiles.0);
        let (new_color, size) = if tiles.0 == 0 {
            (Color::srgb(0.9, 0.4, 0.6), style.text.size * 1.2)
        } else {
            (style.text.color, style.text.size)
        };
        color.0 = new_color;
        font.font_size = FontSize::Px(size);
    }
}

fn press_button(
    press: On<Activate>,
    buttons: Query<&HudButton>,
    mut opts: ResMut<Persistent<GameOptions>>,
    mut game_state: ResMut<NextState<GameState>>,
    mut menu_state: ResMut<NextState<MenuState>>,
) {
    match buttons.get(press.entity) {
        Ok(HudButton::Mute) => {
            opts.update(|opts| opts.muted = !opts.muted)
                .unwrap_or_else(|e| error!("Failed to save options: {}", e));
        }
        Ok(HudButton::Pause) => {
            menu_state.set(MenuState::Main);
            game_state.set(GameState::Menu);
        }
        Err(_) => {}
    }
}

// The mute key changes the option too, so follow the option and not the button.
fn show_muted(
    opts: Res<Persistent<GameOptions>>,
    assets: Res<GameAssets>,
    mut buttons: Query<(&HudButton, &mut ImageNode)>,
) {
    if !opts.is_changed() {
        return;
    }
    for (button, mut image) in &mut buttons {
        if *button == HudButton::Mute {
            image.image = mute_icon(&assets, opts.muted);
        }
    }
}

fn exit_hud(mut cmd: Commands, hud: Query<Entity, With<HudRoot>>) {
    for entity in hud.iter() {
        cmd.entity(entity).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_persistent::{Persistent, StorageFormat};

    #[test]
    fn mute_button_toggles_the_option_and_swaps_the_icon() {
        let mut app = App::new();
        let path = std::env::temp_dir().join(format!("charon_mute_{}.toml", rand::random::<u64>()));
        let options = Persistent::<GameOptions>::builder()
            .name("options")
            .format(StorageFormat::Toml)
            .path(&path)
            .default(GameOptions::default())
            .build()
            .unwrap();
        let icon = |id| Handle::<Image>::Uuid(bevy::asset::uuid::Uuid::from_u128(id), default());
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
            .add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<GameState>()
            .init_state::<MenuState>()
            .add_systems(Update, show_muted)
            .add_observer(press_button);
        let button = app
            .world_mut()
            .spawn((ImageNode::default(), HudButton::Mute))
            .id();

        for muted in [true, false, true] {
            app.world_mut().trigger(Activate { entity: button });
            app.update();
            assert_eq!(
                app.world().resource::<Persistent<GameOptions>>().muted,
                muted
            );
            let image = app.world().get::<ImageNode>(button).unwrap();
            assert_eq!(image.image, icon(if muted { 2 } else { 1 }));
        }
        std::fs::remove_file(path).unwrap();
    }
}
