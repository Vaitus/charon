use std::path::Path;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{
    input::Bind,
    leaderboard::{Leaderboard, RunRecord},
};

pub use bevy_persistent::prelude::*;

const FONT_MULTIPLIERS: [f32; 3] = [2.0, 1.0, 0.8];
const FONT_SIZES: [(&str, f32); 3] = [("Small", 20.0), ("Medium", 24.0), ("Large", 28.0)];

// ······
// Plugin
// ······

pub struct ConfigPlugin;

impl Plugin for ConfigPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, init_persistence);
    }
}

// ·········
// Resources
// ·········

#[derive(Serialize, Deserialize, Reflect, Clone, Copy, PartialEq)]
pub struct FontSize {
    pub title: f32,
    pub text: f32,
    pub button_text: f32,
}

impl FontSize {
    fn from_text(size: f32) -> Self {
        Self {
            title: size * FONT_MULTIPLIERS[0],
            text: size * FONT_MULTIPLIERS[1],
            button_text: size * FONT_MULTIPLIERS[2],
        }
    }

    /// Index of the closest preset, since older versions allowed any combination.
    fn preset(&self) -> usize {
        let distance = |i: &usize| (FONT_SIZES[*i].1 - self.text).abs();
        (0..FONT_SIZES.len())
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .unwrap_or(0)
    }

    pub fn label(&self) -> &'static str {
        FONT_SIZES[self.preset()].0
    }

    pub fn next(&self) -> Self {
        Self::from_text(FONT_SIZES[(self.preset() + 1) % FONT_SIZES.len()].1)
    }
}

impl Default for FontSize {
    fn default() -> Self {
        Self::from_text(FONT_SIZES[1].1)
    }
}

#[derive(Reflect, Clone, Copy, PartialEq)]
pub struct ColorPalette {
    pub light: Color,
    pub mid: Color,
    pub dark: Color,
}

impl Default for ColorPalette {
    fn default() -> Self {
        Self {
            light: Color::srgb(225.0 / 255.0, 224.0 / 255.0, 160.0 / 255.0),
            mid: Color::srgb(175.0 / 255.0, 224.0 / 255.0, 150.0 / 255.0),
            dark: Color::srgb(18.0 / 255.0, 13.0 / 255.0, 26.0 / 255.0),
        }
    }
}

// Missing fields fall back to the defaults, so options saved by an older version still load.
#[derive(Resource, Serialize, Deserialize, Reflect)]
#[serde(default)]
pub struct GameOptions {
    pub player_name: String,
    pub muted: bool,
    /// Slider positions from 0 to 1.
    pub music_volume: f32,
    pub effects_volume: f32,
    pub show_hints: bool,
    pub pause_unfocused: bool,
    pub reduce_flashing: bool,
    pub font_size: FontSize,
    // Not saved, since nothing changes it and Bevy's color format differs between versions.
    #[serde(skip)]
    pub color: ColorPalette,
}

impl Default for GameOptions {
    fn default() -> Self {
        Self {
            player_name: String::new(),
            muted: false,
            music_volume: 0.5,
            effects_volume: 0.5,
            show_hints: true,
            pause_unfocused: true,
            reduce_flashing: false,
            font_size: default(),
            color: default(),
        }
    }
}

// Keybinds

#[derive(Resource, Serialize, Deserialize, Reflect)]
pub struct Keybinds {
    pub interact: Vec<Bind>,
    #[serde(default = "default_erase")]
    pub erase: Vec<Bind>,
    pub pause: Vec<Bind>,
    #[serde(default = "default_mute")]
    pub mute: Vec<Bind>,
}

impl Keybinds {
    pub fn all(&self) -> Vec<&Bind> {
        self.iter_fields()
            .filter_map(|(_, f)| f.try_downcast_ref::<Vec<Bind>>())
            .flatten()
            .collect()
    }
}

fn default_erase() -> Vec<Bind> {
    vec![Bind::Mouse(MouseButton::Right)]
}

fn default_mute() -> Vec<Bind> {
    vec![Bind::Key(KeyCode::KeyM)]
}

impl Default for Keybinds {
    fn default() -> Self {
        Self {
            interact: vec![
                Bind::Key(KeyCode::KeyE),
                Bind::Mouse(MouseButton::Left),
                Bind::Gamepad(GamepadButton::East),
            ],
            erase: default_erase(),
            pause: vec![
                Bind::Key(KeyCode::Escape),
                Bind::Gamepad(GamepadButton::Start),
            ],
            mute: default_mute(),
        }
    }
}

#[derive(Resource, Serialize, Deserialize, Reflect, Default)]
pub struct GameScore {
    #[serde(skip_serializing, skip_deserializing)]
    pub score: u32,
    #[serde(skip_serializing, skip_deserializing)]
    pub last_score: u32,
    pub best_score: u32,
}

// ·······
// Systems
// ·······

fn init_persistence(mut cmd: Commands) {
    #[cfg(not(target_arch = "wasm32"))]
    let config_dir = Path::new(".data");
    #[cfg(target_arch = "wasm32")]
    // "local" selects localStorage. "session" would forget everything when the tab closes.
    let config_dir = Path::new("local/entities-repose");

    cmd.insert_resource(
        Persistent::<GameOptions>::builder()
            .name("options")
            .format(StorageFormat::Toml)
            .path(config_dir.join("options.toml"))
            .default(GameOptions::default())
            .revertible(true)
            .revert_to_default_on_deserialization_errors(true)
            .build()
            .expect("Failed to initialize game options"),
    );

    cmd.insert_resource(
        Persistent::<Keybinds>::builder()
            .name("keybinds")
            .format(StorageFormat::Toml)
            .path(config_dir.join("keybinds.toml"))
            .default(Keybinds::default())
            .revertible(true)
            .revert_to_default_on_deserialization_errors(true)
            .build()
            .expect("Failed to initialize keybinds"),
    );

    let score = Persistent::<GameScore>::builder()
        .name("score")
        .format(StorageFormat::Toml)
        .path(config_dir.join("score.toml"))
        .default(GameScore::default())
        .revertible(true)
        .revert_to_default_on_deserialization_errors(true)
        .build()
        .expect("Failed to initialize game score");

    let mut board = Persistent::<Leaderboard>::builder()
        .name("leaderboard")
        .format(StorageFormat::Toml)
        .path(config_dir.join("leaderboard.toml"))
        .default(Leaderboard::default())
        .revertible(true)
        .revert_to_default_on_deserialization_errors(true)
        .build()
        .expect("Failed to initialize leaderboard");

    // Carry over a best score from before runs were recorded.
    if board.runs.is_empty() && score.best_score > 0 {
        let best = score.best_score;
        board
            .update(|board| {
                board.insert(RunRecord::legacy(best));
            })
            .unwrap_or_else(|e| error!("Failed to save leaderboard: {}", e));
    }

    cmd.insert_resource(score);
    cmd.insert_resource(board);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip<R: Resource + Serialize + serde::de::DeserializeOwned>(value: R) -> R {
        let text = StorageFormat::Toml.serialize("test", &value).unwrap();
        StorageFormat::Toml.deserialize("test", &text).unwrap()
    }

    #[test]
    fn options_and_keybinds_from_older_versions_keep_their_values() {
        // Bevy 0.12 stored colors in a format that this version can't read.
        let old = "[font_size]\ntitle = 56.0\ntext = 28.0\nbutton_text = 22.0\n\n\
            [color.light.Rgba]\nred = 0.88\ngreen = 0.87\nblue = 0.62\nalpha = 1.0\n";
        let opts: GameOptions = StorageFormat::Toml
            .deserialize("options", old.as_bytes())
            .unwrap();
        assert_eq!(opts.font_size.text, 28.);
        assert_eq!(opts.music_volume, 0.5);
        assert!(opts.show_hints && !opts.muted);

        let old = "[[interact]]\nKey = \"Q\"\n\n[[pause]]\nKey = \"P\"\n";
        let keys: Keybinds = StorageFormat::Toml
            .deserialize("keybinds", old.as_bytes())
            .unwrap();
        assert_eq!(keys.interact, vec![Bind::Key(KeyCode::KeyQ)]);
        assert_eq!(keys.mute, vec![Bind::Key(KeyCode::KeyM)]);

        // Key names from Bevy 0.12, and current ones after saving again
        let names = [
            ("A", KeyCode::KeyA),
            ("Key7", KeyCode::Digit7),
            ("Return", KeyCode::Enter),
            ("Up", KeyCode::ArrowUp),
            ("Space", KeyCode::Space),
            ("F5", KeyCode::F5),
            ("KeyA", KeyCode::KeyA),
            ("Digit7", KeyCode::Digit7),
        ];
        for (name, key) in names {
            let text = format!("[[interact]]\nKey = \"{name}\"\n\n[[pause]]\nMouse = \"Left\"\n");
            let keys: Keybinds = StorageFormat::Toml
                .deserialize("keybinds", text.as_bytes())
                .unwrap();
            assert_eq!(keys.interact, vec![Bind::Key(key)]);
            assert_eq!(round_trip(keys).interact, vec![Bind::Key(key)]);
        }
    }

    #[test]
    fn options_and_leaderboard_survive_saving() {
        let opts = round_trip(GameOptions {
            player_name: "Styx \"99\"".into(),
            muted: true,
            music_volume: 0.35,
            ..default()
        });
        assert_eq!(opts.player_name, "Styx \"99\"");
        assert!(opts.muted);
        assert_eq!(opts.music_volume, 0.35);

        let mut board = Leaderboard::default();
        board.insert(RunRecord::new("Eri".into(), 120, 300.));
        board.insert(RunRecord::legacy(2231));
        let runs = board.runs.clone();
        assert_eq!(round_trip(board).runs, runs);
    }
}
