mod audio;
mod config;
mod debug;
mod end;
mod game;
mod hud;
mod input;
mod leaderboard;
mod load;
mod menu;
mod settings;
mod speed;
mod spirits;
mod tilemap;
mod ui;

use bevy::prelude::*;

pub const INITIAL_RESOLUTION: UVec2 = UVec2::new(1080, 720);

// Game state
#[derive(States, Debug, Default, Clone, Eq, PartialEq, Hash)]
pub enum GameState {
    #[default]
    Loading,
    Menu,
    Play,
    End,
}

// Main game plugin
pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<GameState>().add_plugins((
            load::LoadPlugin,
            ui::UIPlugin,
            menu::MenuPlugin,
            settings::SettingsPlugin,
            speed::SpeedPlugin,
            leaderboard::LeaderboardPlugin,
            hud::HudPlugin,
            end::EndScreenPlugin,
            config::ConfigPlugin,
            input::InputPlugin,
            audio::AudioPlugin,
            tilemap::TilePlugin,
            game::CharonPlugin,
            spirits::SpiritPlugin,
        ));

        #[cfg(debug_assertions)]
        {
            app.add_plugins(debug::DebugPlugin);
            debug::save_schedule(app);
        }
    }
}
