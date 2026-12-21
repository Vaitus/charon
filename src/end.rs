use crate::{
    config::GameOptions,
    leaderboard::{format_time, layout_name_field, record_run, LastRun, Leaderboard},
    menu::{button_row, MenuState},
    ui::*,
    GameState,
};
use bevy::{prelude::*, ui_widgets::Activate};
use bevy_persistent::Persistent;

// ······
// Plugin
// ······

pub struct EndScreenPlugin;

impl Plugin for EndScreenPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::End), init_end_screen.after(record_run))
            .add_observer(press_button)
            .add_systems(OnExit(GameState::End), exit_end_screen);
    }
}

// ··········
// Components
// ··········

#[derive(Component, Clone, Copy)]
enum EndButton {
    PlayAgain,
    Menu(MenuState),
}

// ·······
// Systems
// ·······

fn init_end_screen(
    mut cmd: Commands,
    style: Res<UIStyle>,
    opts: Res<Persistent<GameOptions>>,
    board: Res<Persistent<Leaderboard>>,
    run: Res<LastRun>,
    node: Query<Entity, With<UiNode>>,
) {
    let Some(mut node) = node
        .single()
        .ok()
        .and_then(|node| cmd.get_entity(node).ok())
    else {
        return;
    };
    node.with_children(|parent| {
        UIText::simple(&style, "Your journey has ended")
            .with_title()
            .add(parent);
        UIText::simple(
            &style,
            &format!("You helped {} entities find their way home", run.score),
        )
        .add(parent);
        UIText::simple(&style, &summary(&run, board.rank(&run.id))).add(parent);

        // Only a run on the leaderboard needs a name.
        if board.rank(&run.id).is_some() {
            layout_name_field(parent, &style, &opts.player_name);
        }

        button_row(parent, |row| {
            for (label, button) in [
                ("Play again", EndButton::PlayAgain),
                ("Leaderboard", EndButton::Menu(MenuState::Leaderboard)),
                ("Main menu", EndButton::Menu(MenuState::Main)),
            ] {
                UIButton::new(&style, label, button).add(row);
            }
        });
    });
}

fn press_button(
    press: On<Activate>,
    buttons: Query<&EndButton>,
    mut menu_state: ResMut<NextState<MenuState>>,
    mut game_state: ResMut<NextState<GameState>>,
) {
    match buttons.get(press.entity) {
        Ok(EndButton::PlayAgain) => game_state.set(GameState::Play),
        Ok(EndButton::Menu(state)) => {
            menu_state.set(*state);
            game_state.set(GameState::Menu);
        }
        Err(_) => {}
    }
}

fn exit_end_screen(mut cmd: Commands, node: Query<Entity, With<UiNode>>) {
    if let Some(mut entity) = node
        .single()
        .ok()
        .and_then(|node| cmd.get_entity(node).ok())
    {
        entity.despawn_children();
    }
}

// ·····
// Extra
// ·····

fn summary(run: &LastRun, rank: Option<usize>) -> String {
    let time = format!("Time: {}", format_time(run.seconds));
    match rank {
        _ if run.altered => format!("Sped up, so not saved     ·     {time}"),
        Some(_) if run.new_best => format!("New best!     ·     {time}"),
        Some(rank) => format!("Number {rank} on this device     ·     {time}"),
        None => time,
    }
}
