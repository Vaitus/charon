// Constant that indicates if this is a debug build
#[cfg(debug_assertions)]
#[allow(dead_code)]
pub const DEBUG: bool = true;
#[cfg(not(debug_assertions))]
#[allow(dead_code)]
pub const DEBUG: bool = false;

// Debug plugin
#[allow(dead_code)]
pub struct DebugPlugin;

// Only debug implementation
#[cfg(debug_assertions)]
mod only_in_debug {
    use crate::{load::StartAssets, ui::*, GameState};
    use bevy::{
        diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
        prelude::*,
    };
    #[cfg(not(target_arch = "wasm32"))]
    use bevy_inspector_egui::{bevy_egui::EguiPlugin, quick::WorldInspectorPlugin};

    // ······
    // Plugin
    // ······

    impl Plugin for super::DebugPlugin {
        fn build(&self, app: &mut App) {
            #[cfg(not(target_arch = "wasm32"))]
            app.add_plugins((
                EguiPlugin::default(),
                WorldInspectorPlugin::default().run_if(|state: Res<DebugState>| state.inspector),
            ));

            app.add_plugins(FrameTimeDiagnosticsPlugin::default())
                .init_resource::<DebugState>()
                .add_systems(OnEnter(GameState::Play), init_fps)
                .add_systems(
                    Update,
                    (update_fps, handle_keys).run_if(in_state(GameState::Play)),
                );
        }
    }

    // ·········
    // Resources
    // ·········

    #[derive(Resource, Default)]
    struct DebugState {
        inspector: bool,
    }

    // ··········
    // Components
    // ··········

    #[derive(Component)]
    struct FpsText;

    // ·······
    // Systems
    // ·······

    fn init_fps(
        mut cmd: Commands,
        node: Query<Entity, With<UiNode>>,
        assets: Res<StartAssets>,
        fps: Query<Entity, With<FpsText>>,
    ) {
        if fps.iter().next().is_some() {
            return;
        }

        if let Ok(node) = node.single() {
            if let Ok(mut entity) = cmd.get_entity(node) {
                entity.with_children(|parent| {
                    parent.spawn((
                        Text::default(),
                        TextFont::from_font_size(16.).with_font(assets.font.clone()),
                        TextColor(Color::WHITE),
                        Node {
                            position_type: PositionType::Absolute,
                            right: Val::Px(5.0),
                            bottom: Val::Px(5.0),
                            ..default()
                        },
                        FpsText,
                    ));
                });
            }
        }
    }

    fn update_fps(diagnostics: Res<DiagnosticsStore>, mut text: Query<&mut Text, With<FpsText>>) {
        for mut t in &mut text {
            if let Some(fps) = diagnostics.get(&FrameTimeDiagnosticsPlugin::FPS) {
                if let Some(value) = fps.smoothed() {
                    t.0 = format!("FPS {value:.0}");
                }
            }
        }
    }

    fn handle_keys(mut state: ResMut<DebugState>, keyboard: Res<ButtonInput<KeyCode>>) {
        if keyboard.just_pressed(KeyCode::KeyI) {
            state.inspector = !state.inspector;
        }
    }

    // ·····
    // Extra
    // ·····

    // Save the scheduling graphs for system stages (disabled for wasm)
    #[cfg(not(target_arch = "wasm32"))]
    pub fn save_schedule(app: &mut App) {
        use bevy_mod_debugdump::{schedule_graph::Settings, schedule_graph_dot};

        let labels: Vec<_> = app
            .world()
            .resource::<Schedules>()
            .iter()
            .map(|(_, schedule)| schedule.label())
            .collect();
        for label in labels {
            let settings = Settings {
                collapse_single_system_sets: true,
                ..default()
            };
            let dot = schedule_graph_dot(app, label, &settings);
            save_dot(dot, format!("{label:?}"));
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn save_schedule(_: &mut App) {}

    #[allow(dead_code)]
    fn save_dot(dot: String, name: String) {
        use std::path::Path;

        let graph_dir = Path::new(".data").join("graphs");
        if !graph_dir.exists() {
            std::fs::create_dir_all(&graph_dir).expect("Failed to create graph directory");
        }

        std::fs::write(graph_dir.join(format!("{}.dot", name)), dot)
            .unwrap_or_else(|e| warn!("Failed to save graph: {}", e));

        if let Err(e) = std::process::Command::new("dot")
            .arg("-Tsvg")
            .arg("-o")
            .arg(graph_dir.join(format!("{}.svg", name)))
            .arg(graph_dir.join(format!("{}.dot", name)))
            .output()
        {
            warn!("Failed to convert graph to svg: {}", e);
        }
    }
}

// Only export this module if this is a debug build
#[cfg(debug_assertions)]
pub use only_in_debug::*;
