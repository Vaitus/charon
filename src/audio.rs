use crate::{config::GameOptions, load::GameAssets, GameState};
use bevy::prelude::*;
use bevy_kira_audio::{prelude::AudioPlugin as KiraAudioPlugin, prelude::*};
use bevy_persistent::Persistent;

const MUSIC_VOLUME: f64 = 0.1;

// ······
// Plugin
// ······

pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(KiraAudioPlugin)
            .add_systems(OnEnter(GameState::Play), init_music)
            .add_systems(
                Update,
                update_music_volume.run_if(
                    in_state(GameState::Play)
                        .and_then(resource_changed::<Persistent<GameOptions>>()),
                ),
            )
            .add_systems(OnExit(GameState::Play), pause_music)
            .init_resource::<MusicHandles>();
    }
}

// ·········
// Resources
// ·········

#[derive(Resource, Default)]
struct MusicHandles {
    ambient_music: Option<Handle<AudioInstance>>,
}

// ·······
// Systems
// ·······

fn target_music_volume(muted: bool) -> f64 {
    if muted {
        0.0
    } else {
        MUSIC_VOLUME
    }
}

fn init_music(
    assets: Res<GameAssets>,
    audio: Res<Audio>,
    opts: Res<Persistent<GameOptions>>,
    mut handles: ResMut<MusicHandles>,
    mut instances: ResMut<Assets<AudioInstance>>,
) {
    let volume = target_music_volume(opts.muted);
    audio.set_volume(volume);

    match handles.ambient_music.clone() {
        Some(h) => {
            if let Some(inst) = instances.get_mut(h) {
                inst.set_volume(volume, default());
                inst.resume(default());
            }
        }
        None => {
            handles.ambient_music = Some(
                audio
                    .play(assets.music.clone())
                    .looped()
                    .with_volume(volume)
                    .handle(),
            );
        }
    }
}

fn update_music_volume(
    opts: Res<Persistent<GameOptions>>,
    audio: Res<Audio>,
    handles: Res<MusicHandles>,
    mut instances: ResMut<Assets<AudioInstance>>,
) {
    let volume = target_music_volume(opts.muted);
    audio.set_volume(volume);
    if let Some(handle) = handles.ambient_music.clone() {
        if let Some(inst) = instances.get_mut(handle) {
            inst.set_volume(volume, default());
        }
    }
}

fn pause_music(handles: Res<MusicHandles>, mut instances: ResMut<Assets<AudioInstance>>) {
    if let Some(handle) = handles.ambient_music.clone() {
        if let Some(inst) = instances.get_mut(handle) {
            inst.pause(default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muted_sets_zero_volume() {
        assert_eq!(target_music_volume(true), 0.0);
        assert_eq!(target_music_volume(false), MUSIC_VOLUME);
    }
}
