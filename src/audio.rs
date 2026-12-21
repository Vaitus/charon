use std::{f32::consts::TAU, sync::Arc, time::Duration};

use crate::{
    config::{GameOptions, Keybinds},
    input::Bind,
    leaderboard::{edit_name, NameEdit},
    load::GameAssets,
    menu::MenuState,
    tilemap::{EndTile, StartTile, TilesAvailable},
    GameState,
};
use bevy::{prelude::*, ui::Pressed};
use bevy_kira_audio::{prelude::AudioPlugin as KiraAudioPlugin, prelude::*};
use bevy_persistent::Persistent;
use rand::Rng;

// Loudness with the slider at 100%.
const MUSIC_VOLUME: f32 = 0.2;
const EFFECTS_VOLUME: f32 = 0.2;
const MUSIC_FADE: Duration = Duration::from_millis(400);
const WARNING_SECONDS: f32 = 5.;

// ······
// Plugin
// ······

pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(KiraAudioPlugin)
            .init_resource::<Music>()
            .add_systems(Startup, init_effects)
            .add_systems(
                Update,
                (
                    toggle_mute.before(edit_name),
                    update_music.run_if(resource_exists::<GameAssets>),
                ),
            )
            .add_systems(
                PostUpdate,
                (
                    click_effects,
                    (river_effects, gate_effects, warning_effects)
                        .run_if(in_state(GameState::Play)),
                ),
            )
            .add_systems(OnEnter(GameState::End), end_effects);
    }
}

// ·········
// Resources
// ·········

#[derive(Resource, Default)]
struct Music {
    instance: Option<Handle<AudioInstance>>,
    volume: f32,
}

#[derive(Resource)]
struct Effects {
    click: Handle<AudioSource>,
    draw: Handle<AudioSource>,
    erase: Handle<AudioSource>,
    gate: Handle<AudioSource>,
    warning: Handle<AudioSource>,
    end: Handle<AudioSource>,
}

// ·······
// Systems
// ·······

fn toggle_mute(
    mut opts: ResMut<Persistent<GameOptions>>,
    keys: Res<Persistent<Keybinds>>,
    input: Res<ButtonInput<Bind>>,
    menu: Res<State<MenuState>>,
    edit: Res<NameEdit>,
) {
    let typing = edit.active() || *menu.get() == MenuState::Rebinding;
    if !typing && keys.mute.iter().any(|bind| input.just_pressed(*bind)) {
        opts.update(|opts| opts.muted = !opts.muted)
            .unwrap_or_else(|e| error!("Failed to save options: {}", e));
    }
}

// Music plays during the game, and on the sound page so that the slider can be heard.
fn update_music(
    state: Res<State<GameState>>,
    menu: Res<State<MenuState>>,
    assets: Res<GameAssets>,
    audio: Res<Audio>,
    opts: Res<Persistent<GameOptions>>,
    mut music: ResMut<Music>,
    mut instances: ResMut<Assets<AudioInstance>>,
) {
    let wanted = match state.get() {
        GameState::Play => true,
        GameState::Menu => *menu.get() == MenuState::Sound,
        _ => false,
    };
    let volume = music_volume(&opts);

    let Some(handle) = music.instance.clone() else {
        if wanted {
            music.volume = volume;
            music.instance = Some(
                audio
                    .play(assets.music.clone())
                    .looped()
                    .with_volume(decibels(volume))
                    .handle(),
            );
        }
        return;
    };

    // The instance appears a little after the play command.
    let Some(playback) = instances.get(&handle).map(|inst| inst.state()) else {
        return;
    };
    let pause = !wanted
        && matches!(
            playback,
            PlaybackState::Playing { .. } | PlaybackState::Resuming { .. }
        );
    let resume = wanted
        && matches!(
            playback,
            PlaybackState::Paused { .. } | PlaybackState::Pausing { .. }
        );
    if !pause && !resume && volume == music.volume {
        return;
    }
    if let Some(mut inst) = instances.get_mut(&handle) {
        if pause {
            inst.pause(AudioTween::linear(MUSIC_FADE));
        }
        if resume {
            inst.resume(AudioTween::linear(MUSIC_FADE));
        }
        if volume != music.volume {
            inst.set_decibels(
                decibels(volume),
                AudioTween::linear(Duration::from_millis(80)),
            );
            music.volume = volume;
        }
    }
}

fn init_effects(mut cmd: Commands, mut sources: ResMut<Assets<AudioSource>>) {
    let mut add = |notes: &[Note]| {
        sources.add(AudioSource {
            sound: synthesize(notes),
        })
    };
    // Note: start frequency, end frequency, start time, decay time, gain
    cmd.insert_resource(Effects {
        click: add(&[Note(620., 560., 0., 0.02, 0.35)]),
        draw: add(&[Note(300., 460., 0., 0.035, 0.6)]),
        erase: add(&[Note(420., 250., 0., 0.04, 0.5)]),
        gate: add(&[
            Note(392., 392., 0., 0.25, 0.4),
            Note(587.3, 587.3, 0.12, 0.35, 0.4),
        ]),
        warning: add(&[Note(233., 220., 0., 0.07, 0.8)]),
        end: add(&[
            Note(392., 392., 0., 0.35, 0.5),
            Note(311.1, 311.1, 0.28, 0.4, 0.5),
            Note(196., 196., 0.6, 0.7, 0.6),
        ]),
    });
}

fn click_effects(
    audio: Res<Audio>,
    effects: Res<Effects>,
    opts: Res<Persistent<GameOptions>>,
    pressed: Query<(), Added<Pressed>>,
) {
    if !pressed.is_empty() {
        play(&audio, &effects.click, &opts, 1.);
    }
}

// Drawing spends tiles and erasing refunds them. A new gate also grants tiles, but
// that has a sound of its own.
fn river_effects(
    audio: Res<Audio>,
    effects: Res<Effects>,
    opts: Res<Persistent<GameOptions>>,
    available: Option<Res<TilesAvailable>>,
    gates: Query<(), Or<(Added<StartTile>, Added<EndTile>)>>,
    mut last: Local<u32>,
) {
    let Some(available) = available else { return };
    let previous = std::mem::replace(&mut *last, available.0);
    if available.is_added() || !gates.is_empty() || available.0 == previous {
        return;
    }
    let effect = if available.0 < previous {
        &effects.draw
    } else {
        &effects.erase
    };
    // Vary the pitch so that a long stroke doesn't sound mechanical.
    let pitch = rand::thread_rng().gen_range(0.92..1.12);
    play(&audio, effect, &opts, pitch);
}

fn gate_effects(
    audio: Res<Audio>,
    effects: Res<Effects>,
    opts: Res<Persistent<GameOptions>>,
    gates: Query<(), Or<(Added<StartTile>, Added<EndTile>)>>,
) {
    if !gates.is_empty() {
        play(&audio, &effects.gate, &opts, 1.);
    }
}

// One tick per second while an entrance is about to end the run.
fn warning_effects(
    audio: Res<Audio>,
    effects: Res<Effects>,
    opts: Res<Persistent<GameOptions>>,
    starts: Query<&StartTile>,
    mut last: Local<Option<u32>>,
) {
    let seconds = starts
        .iter()
        .map(StartTile::time_until_loss)
        .filter(|seconds| *seconds <= WARNING_SECONDS)
        .map(|seconds| seconds.ceil() as u32)
        .min();
    if seconds != *last && seconds.is_some() {
        play(&audio, &effects.warning, &opts, 1.);
    }
    *last = seconds;
}

fn end_effects(audio: Res<Audio>, effects: Res<Effects>, opts: Res<Persistent<GameOptions>>) {
    play(&audio, &effects.end, &opts, 1.);
}

// ·····
// Extra
// ·····

fn music_volume(opts: &GameOptions) -> f32 {
    if opts.muted {
        0.
    } else {
        MUSIC_VOLUME * opts.music_volume
    }
}

fn effects_volume(opts: &GameOptions) -> f32 {
    if opts.muted {
        0.
    } else {
        EFFECTS_VOLUME * opts.effects_volume
    }
}

/// Kira measures volume in decibels, where zero loudness needs its own value.
fn decibels(amplitude: f32) -> Decibels {
    if amplitude > 0. {
        Decibels(20. * amplitude.log10())
    } else {
        Decibels::SILENCE
    }
}

fn play(audio: &Audio, source: &Handle<AudioSource>, opts: &GameOptions, pitch: f64) {
    let volume = effects_volume(opts);
    if volume > 0. {
        audio
            .play(source.clone())
            .with_volume(decibels(volume))
            .with_playback_rate(pitch);
    }
}

struct Note(f32, f32, f32, f32, f32);

/// Soft plucked tones. The game embeds its assets, so small sounds are cheaper to generate.
fn synthesize(notes: &[Note]) -> StaticSoundData {
    const RATE: u32 = 44100;
    const ATTACK: f32 = 0.004;
    // After this many decay times a note is inaudible.
    const TAIL: f32 = 7.;

    let length = notes.iter().map(|n| n.2 + n.3 * TAIL).fold(0., f32::max);
    let mut samples = vec![0f32; (length * RATE as f32) as usize];
    for Note(from, to, start, decay, gain) in notes {
        let mut phase = 0f32;
        for (i, sample) in samples
            .iter_mut()
            .skip((start * RATE as f32) as usize)
            .enumerate()
        {
            let t = i as f32 / RATE as f32;
            phase += (to + (from - to) * (-t / decay).exp()) / RATE as f32;
            let envelope = (t / ATTACK).min(1.) * (-t / decay).exp();
            let wave = (phase * TAU).sin() + 0.2 * (phase * 2. * TAU).sin();
            *sample += wave * envelope * gain;
        }
    }
    StaticSoundData {
        sample_rate: RATE,
        frames: samples
            .into_iter()
            .map(Frame::from_mono)
            .collect::<Arc<[Frame]>>(),
        settings: default(),
        slice: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mute_silences_everything_without_losing_the_volumes() {
        let mut opts = GameOptions::default();
        assert!(music_volume(&opts) > 0. && effects_volume(&opts) > 0.);
        opts.muted = true;
        assert_eq!((music_volume(&opts), effects_volume(&opts)), (0., 0.));
        assert_eq!(opts.music_volume, 0.5);
        assert_eq!(decibels(0.), Decibels::SILENCE);
        assert!((decibels(0.1).as_amplitude() - 0.1).abs() < 1e-4);
    }

    #[test]
    fn effects_start_and_end_quietly_and_do_not_clip() {
        let sound = synthesize(&[
            Note(392., 392., 0., 0.25, 0.4),
            Note(587.3, 587.3, 0.12, 0.35, 0.4),
        ]);
        let level = |frame: &Frame| frame.left.abs();
        assert!(level(sound.frames.first().unwrap()) < 0.01);
        assert!(level(sound.frames.last().unwrap()) < 0.01);
        assert!(sound.frames.iter().all(|frame| level(frame) <= 1.));
    }
}
