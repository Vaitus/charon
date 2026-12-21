#![allow(clippy::too_many_arguments)]
#![allow(clippy::type_complexity)]

use crate::{config::GameOptions, ui::*, GameState};
use bevy::prelude::*;
use bevy_asset_loader::prelude::*;
use bevy_kira_audio::AudioSource;
use bevy_persistent::Persistent;
use iyes_progress::prelude::*;

#[cfg(debug_assertions)]
pub const SPLASH_TIME: f32 = 0.1;
#[cfg(not(debug_assertions))]
pub const SPLASH_TIME: f32 = 2.;

// ······
// Plugin
// ······

pub struct LoadPlugin;

impl Plugin for LoadPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(
            ProgressPlugin::<GameState>::new()
                .with_state_transition(GameState::Loading, GameState::Menu),
        )
        .init_collection::<StartAssets>()
        .add_loading_state(
            LoadingState::new(GameState::Loading)
                .load_collection::<GameAssets>()
                .load_collection::<SpiritAssets>()
                .load_collection::<TilemapAssets>(),
        )
        .add_systems(Update, init_splash.run_if(in_state(GameState::Loading)))
        .add_systems(OnExit(GameState::Loading), clear_loading)
        .add_systems(
            Update,
            (
                check_splash_finished.track_progress::<GameState>(),
                check_progress,
            )
                .run_if(in_state(GameState::Loading))
                .after(LoadingStateSystems(GameState::Loading)),
        );
    }
}

// ·········
// Resources
// ·········

// Assets for the splash screen and menus
// They are loaded inmediately after the app is fired, no effect on loading state
#[derive(AssetCollection, Resource)]
pub struct StartAssets {
    #[asset(path = "icons/bevy.png")]
    pub bevy_icon: Handle<Image>,

    #[asset(path = "fonts/sans.ttf")]
    pub font: Handle<Font>,
}

#[derive(AssetCollection, Resource)]
pub struct GameAssets {
    #[asset(path = "icons/start.png")]
    pub start_screen: Handle<Image>,

    #[asset(path = "sprites/coin.png")]
    pub coin_icon: Handle<Image>,

    #[asset(path = "sprites/river.png")]
    pub river_icon: Handle<Image>,

    #[asset(path = "icons/sound_on.png")]
    pub sound_on_icon: Handle<Image>,

    #[asset(path = "icons/sound_off.png")]
    pub sound_off_icon: Handle<Image>,

    #[asset(path = "icons/pause.png")]
    pub pause_icon: Handle<Image>,

    #[asset(path = "music/background_music.ogg")]
    pub music: Handle<AudioSource>,
}

#[derive(AssetCollection, Resource)]
pub struct SpiritAssets {
    #[asset(path = "sprites/spirits_stix.png")]
    pub stix: Handle<Image>,

    #[asset(texture_atlas_layout(tile_size_x = 128, tile_size_y = 128, columns = 6, rows = 1))]
    pub stix_layout: Handle<TextureAtlasLayout>,

    // A white circle to tint
    #[asset(path = "sprites/disc.png")]
    pub disc: Handle<Image>,
}

#[derive(AssetCollection, Resource)]
pub struct TilemapAssets {
    #[asset(path = "sprites/river_stix.png")]
    pub stix: Handle<Image>,
}

// ··········
// Components
// ··········

#[derive(Component)]
struct SplashTimer(Timer);

#[derive(Component)]
struct ProgressBar;

// ·······
// Systems
// ·······

fn init_splash(
    mut cmd: Commands,
    node: Query<Entity, With<UiNode>>,
    assets: Res<StartAssets>,
    mut has_init: Local<bool>,
) {
    if *has_init {
        return;
    }

    info!("ui");

    if let Ok(node) = node.single() {
        if let Ok(mut node) = cmd.get_entity(node) {
            node.with_children(|parent| {
                parent.spawn((
                    Node {
                        width: Val::Px(128.),
                        ..default()
                    },
                    ImageNode::new(assets.bevy_icon.clone()),
                ));
            });

            *has_init = true;
        }
    }

    cmd.spawn(SplashTimer(Timer::from_seconds(
        SPLASH_TIME,
        TimerMode::Once,
    )));
}

fn check_splash_finished(time: Res<Time>, mut timer: Query<&mut SplashTimer>) -> Progress {
    if let Ok(mut timer) = timer.single_mut() {
        return timer.0.tick(time.delta()).is_finished().into();
    }
    false.into()
}

fn check_progress(
    mut cmd: Commands,
    progress: Res<ProgressTracker<GameState>>,
    assets: Res<StartAssets>,
    timer: Query<&SplashTimer>,
    node: Query<Entity, With<UiNode>>,
    opts: Res<Persistent<GameOptions>>,
    mut bar: Query<&mut Node, With<ProgressBar>>,
    mut last_progress: Local<(u32, u32)>,
) {
    let progress = progress.get_global_progress();
    if progress.done == progress.total {
        return;
    }
    if progress.done > last_progress.0 {
        info!("Loading progress: {}/{}", progress.done, progress.total);
        *last_progress = (progress.done, progress.total);
        if let Ok(mut bar) = bar.single_mut() {
            bar.width = Val::Percent(progress.done as f32 / progress.total as f32 * 100.);
        }
    }

    if let Ok(timer) = timer.single() {
        if timer.0.just_finished() {
            if let Ok(node) = node.single() {
                if let Ok(mut entity) = cmd.get_entity(node) {
                    entity.with_children(|parent| {
                        // Loading text
                        parent.spawn((
                            Text::new("Loading"),
                            TextFont::from_font_size(48.).with_font(assets.font.clone()),
                            TextColor(opts.color.mid),
                        ));

                        // Progress bar
                        parent
                            .spawn((
                                Node {
                                    width: Val::Percent(70.),
                                    height: Val::Px(32.),
                                    ..default()
                                },
                                BackgroundColor(opts.color.dark),
                            ))
                            .with_children(|parent| {
                                parent.spawn((
                                    Node {
                                        width: Val::Percent(
                                            last_progress.0 as f32 / last_progress.1 as f32 * 100.,
                                        ),
                                        height: Val::Px(32.),
                                        ..default()
                                    },
                                    BackgroundColor(opts.color.light),
                                    ProgressBar,
                                ));
                            });
                    });
                }
            }
        }
    }
}

fn clear_loading(mut cmd: Commands, node: Query<Entity, With<UiNode>>) {
    if let Ok(node) = node.single() {
        if let Ok(mut entity) = cmd.get_entity(node) {
            entity.despawn_children();
        }
    }
}
