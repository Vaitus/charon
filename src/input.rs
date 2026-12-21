use bevy::{
    input::{
        gamepad::GamepadButtonStateChangedEvent, keyboard::KeyboardInput, mouse::MouseButtonInput,
        ButtonState,
    },
    prelude::*,
};
use bevy_persistent::Persistent;
use serde::{de::IntoDeserializer, Deserialize, Deserializer, Serialize};

use crate::config::Keybinds;

// TODO: Gamepad axis

// ······
// Plugin
// ······

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ButtonInput::<Bind>::default())
            .add_systems(
                PreUpdate,
                (
                    handle_input_keyboard,
                    handle_input_mouse,
                    handle_input_gamepad,
                )
                    // The events of this frame, not of the one before
                    .after(bevy::input::InputSystems),
            )
            .add_systems(PostUpdate, clear_input);
    }
}

// ·········
// Resources
// ·········

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Reflect)]
pub enum Bind {
    Key(#[serde(deserialize_with = "deserialize_key")] KeyCode),
    Mouse(MouseButton),
    Gamepad(GamepadButton),
}

impl std::fmt::Display for Bind {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Bind::Key(key) => {
                let name = format!("{key:?}");
                let short = name.strip_prefix("Key").or(name.strip_prefix("Digit"));
                f.write_str(short.unwrap_or(&name))
            }
            Bind::Mouse(button) => write!(f, "{button:?} click"),
            Bind::Gamepad(button) => f.write_str(&format!("Pad {button:?}").replace("DPad", "")),
        }
    }
}

// Bevy 0.12 used other names for some keys. Without this, bindings saved back then would
// fail to load and be reset.
fn deserialize_key<'de, D: Deserializer<'de>>(deserializer: D) -> Result<KeyCode, D::Error> {
    let name = String::deserialize(deserializer)?;
    let is_letter = name.len() == 1;
    let digit = name.strip_prefix("Key").filter(|n| n.parse::<u8>().is_ok());
    let name = match name.as_str() {
        "Back" => "Backspace",
        "Return" => "Enter",
        "Left" => "ArrowLeft",
        "Right" => "ArrowRight",
        "Up" => "ArrowUp",
        "Down" => "ArrowDown",
        "Grave" => "Backquote",
        "Apostrophe" => "Quote",
        "Equals" | "Plus" => "Equal",
        "Capital" => "CapsLock",
        "Numlock" => "NumLock",
        "Scroll" => "ScrollLock",
        "Snapshot" => "PrintScreen",
        "Apps" => "ContextMenu",
        "Oem102" => "IntlBackslash",
        letter if is_letter => &format!("Key{letter}"),
        other => match digit {
            Some(digit) => &format!("Digit{digit}"),
            None => other,
        },
    };
    KeyCode::deserialize(name.into_deserializer())
}

// ·······
// Systems
// ·······

fn apply(input: &mut ButtonInput<Bind>, keybinds: &Keybinds, bind: Bind, state: ButtonState) {
    if keybinds.all().contains(&&bind) {
        match state {
            ButtonState::Pressed => input.press(bind),
            ButtonState::Released => input.release(bind),
        }
    }
}

fn handle_input_keyboard(
    mut input: ResMut<ButtonInput<Bind>>,
    keybinds: Res<Persistent<Keybinds>>,
    mut keyboard: MessageReader<KeyboardInput>,
) {
    for event in keyboard.read() {
        apply(
            &mut input,
            &keybinds,
            Bind::Key(event.key_code),
            event.state,
        );
    }
}

fn handle_input_mouse(
    mut input: ResMut<ButtonInput<Bind>>,
    keybinds: Res<Persistent<Keybinds>>,
    mut mouse: MessageReader<MouseButtonInput>,
) {
    for event in mouse.read() {
        apply(
            &mut input,
            &keybinds,
            Bind::Mouse(event.button),
            event.state,
        );
    }
}

fn handle_input_gamepad(
    mut input: ResMut<ButtonInput<Bind>>,
    keybinds: Res<Persistent<Keybinds>>,
    mut gamepad_buttons: MessageReader<GamepadButtonStateChangedEvent>,
) {
    for event in gamepad_buttons.read() {
        apply(
            &mut input,
            &keybinds,
            Bind::Gamepad(event.button),
            event.state,
        );
    }
}

fn clear_input(
    mut input: ResMut<ButtonInput<Bind>>,
    mut focus: MessageReader<bevy::window::WindowFocused>,
) {
    if focus.read().any(|event| !event.focused) {
        // The release event may go to another window.
        input.reset_all();
    } else {
        input.clear();
    }
}
