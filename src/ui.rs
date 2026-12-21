use bevy::{
    ecs::hierarchy::ChildSpawnerCommands, picking::hover::Hovered, prelude::*, render::view::Msaa,
    ui::Pressed, ui_widgets::Button,
};
use bevy_persistent::Persistent;

use crate::{
    config::{ColorPalette, FontSize, GameOptions},
    load::StartAssets,
    GameState,
};

const MENU_WIDTH: Val = Val::Px(220.);
/// For things that are off or in the background.
pub const VIOLET: Color = Color::srgb(0.56, 0.51, 0.71);
const OPTION_WIDTH: Val = Val::Px(480.);
const MENU_ITEM_HEIGHT: Val = Val::Px(40.);
const ICON_SIZE: Val = Val::Px(40.);
const MENU_ITEM_GAP: Val = Val::Px(10.);
const CORNER_RADIUS: Val = Val::Px(8.);

// ······
// Plugin
// ······

pub struct UIPlugin;

impl Plugin for UIPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(UIStyle::default())
            // The first state is entered before `Startup`, when the options are not loaded yet.
            .add_systems(PostStartup, init_ui)
            .add_systems(OnEnter(GameState::Play), draw_ui_over_game)
            .add_systems(OnExit(GameState::Play), draw_ui_alone)
            .add_systems(
                PostUpdate,
                change_style.run_if(resource_changed::<Persistent<GameOptions>>),
            )
            .add_systems(Update, animate_buttons);
    }
}

// ·········
// Resources
// ·········

#[derive(Clone, Default)]
pub struct TextStyle {
    pub font: Handle<Font>,
    pub size: f32,
    pub color: Color,
}

impl TextStyle {
    pub fn bundle(&self) -> impl Bundle {
        (
            TextFont::from_font_size(self.size).with_font(self.font.clone()),
            TextColor(self.color),
        )
    }
}

#[derive(Resource, Default)]
pub struct UIStyle {
    title: TextStyle,
    pub text: TextStyle,
    button_text: TextStyle,

    button: Node,
    button_colors: ButtonColors,
}

// ··········
// Components
// ··········

#[derive(Component)]
pub struct UiCam;

#[derive(Component)]
pub struct UiNode;

#[derive(Component)]
pub struct UiNone;

/// Background, or image tint, that a button eases towards.
#[derive(Component, Clone, Copy, Default, PartialEq)]
pub struct ButtonColors {
    idle: Color,
    hover: Color,
    press: Color,
}

impl ButtonColors {
    /// The regular colors, or a subdued version for tabs and toggles that are off.
    pub fn new(palette: &ColorPalette, on: bool) -> Self {
        if on {
            Self {
                idle: palette.light,
                hover: mix(palette.light, palette.mid, 0.6),
                press: palette.mid,
            }
        } else {
            Self {
                idle: VIOLET,
                hover: mix(VIOLET, palette.light, 0.35),
                press: palette.mid,
            }
        }
    }
}

// ·······
// Systems
// ·······

fn init_ui(mut cmd: Commands, opts: Res<Persistent<GameOptions>>) {
    cmd.insert_resource(ClearColor(opts.color.dark));

    // The UI is drawn by a single camera, on top of the game camera
    cmd.spawn((
        Camera2d,
        Camera {
            order: 10,
            ..default()
        },
        Msaa::Off,
        // The game world is on the default layer
        bevy::camera::visibility::RenderLayers::layer(1),
        IsDefaultUiCamera,
        UiCam,
    ));

    // Main node
    cmd.spawn((
        Node {
            width: Val::Percent(100.),
            height: Val::Percent(100.),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(12.),
            ..default()
        },
        UiNode,
    ));
}

fn draw_ui_over_game(mut cam: Query<&mut Camera, With<UiCam>>) {
    for mut cam in &mut cam {
        cam.clear_color = ClearColorConfig::None;
    }
}

fn draw_ui_alone(mut cam: Query<&mut Camera, With<UiCam>>) {
    for mut cam in &mut cam {
        cam.clear_color = ClearColorConfig::Default;
    }
}

fn change_style(
    mut style: ResMut<UIStyle>,
    opts: Res<Persistent<GameOptions>>,
    assets: Res<StartAssets>,
    mut last: Local<Option<(FontSize, ColorPalette)>>,
) {
    // The menu is rebuilt when the style changes, so ignore unrelated options.
    let current = Some((opts.font_size, opts.color));
    if *last == current {
        return;
    }
    *last = current;

    let text = |size, color| TextStyle {
        font: assets.font.clone(),
        size,
        color,
    };
    style.title = text(opts.font_size.title, opts.color.mid);
    style.text = text(opts.font_size.text, opts.color.mid);
    style.button_text = text(opts.font_size.button_text, opts.color.dark);

    style.button = Node {
        width: MENU_WIDTH,
        height: MENU_ITEM_HEIGHT,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border_radius: BorderRadius::all(CORNER_RADIUS),
        ..default()
    };

    style.button_colors = ButtonColors::new(&opts.color, true);
}

fn animate_buttons(
    time: Res<Time<Real>>,
    mut buttons: Query<(
        &Hovered,
        Has<Pressed>,
        &ButtonColors,
        Option<&mut BackgroundColor>,
        Option<(&mut ImageNode, &mut UiTransform)>,
    )>,
) {
    let alpha = 1. - (-18. * time.delta_secs()).exp();
    for (hovered, pressed, colors, background, icon) in &mut buttons {
        let (color, scale) = match (pressed, hovered.get()) {
            (true, _) => (colors.press, 0.92),
            (false, true) => (colors.hover, 1.1),
            (false, false) => (colors.idle, 1.),
        };
        // Icons have no background. They are tinted, and grow a little under the cursor.
        if let Some((mut image, mut trans)) = icon {
            image.color = mix(image.color, color, alpha);
            trans.scale = trans.scale.lerp(Vec2::splat(scale), alpha);
        } else if let Some(mut background) = background {
            background.0 = mix(background.0, color, alpha);
        }
    }
}

// ·····
// Extra
// ·····

pub fn mix(from: Color, to: Color, t: f32) -> Color {
    from.to_srgba().mix(&to.to_srgba(), t).into()
}

// Text

pub struct UIText<'a, T: Component> {
    text: String,
    text_style: &'a TextStyle,
    node: Node,
    style: &'a UIStyle,
    action: Option<T>,
}

impl<'a, T: Component> UIText<'a, T> {
    pub fn new(style: &'a UIStyle, text: &str, action: Option<T>) -> Self {
        Self {
            text: text.to_string(),
            text_style: &style.text,
            node: default(),
            style,
            action,
        }
    }

    pub fn with_title(mut self) -> Self {
        self.text_style = &self.style.title;
        self
    }

    pub fn with_node(mut self, node: Node) -> Self {
        self.node = node;
        self
    }

    pub fn add(self, parent: &mut ChildSpawnerCommands) {
        let mut text = parent.spawn((Text(self.text), self.text_style.bundle(), self.node));
        if let Some(action) = self.action {
            text.insert(action);
        }
    }
}

impl<'a> UIText<'a, UiNone> {
    pub fn simple(style: &'a UIStyle, text: &str) -> Self {
        Self::new(style, text, None)
    }
}

// Button

pub struct UIButton<T: Component> {
    node: Node,
    colors: ButtonColors,
    text: String,
    text_style: TextStyle,
    action: T,
}

impl<T: Component> UIButton<T> {
    pub fn new(style: &UIStyle, text: &str, action: T) -> Self {
        Self {
            node: style.button.clone(),
            colors: style.button_colors,
            text: text.to_string(),
            text_style: style.button_text.clone(),
            action,
        }
    }

    pub fn with_width(mut self, width: Val) -> Self {
        self.node.width = width;
        self
    }

    pub fn with_colors(mut self, colors: ButtonColors) -> Self {
        self.colors = colors;
        self
    }

    pub fn with_font_scale(mut self, scale: f32) -> Self {
        self.text_style.size *= scale;
        self
    }

    pub fn add(self, parent: &mut ChildSpawnerCommands) {
        parent.spawn((
            Button,
            Hovered::default(),
            self.node,
            BackgroundColor(self.colors.idle),
            self.colors,
            self.action,
            children![(Text(self.text), self.text_style.bundle())],
        ));
    }
}

// Icon button (the image has its own colors, so only dim it slightly at rest)

pub fn spawn_icon_button(
    parent: &mut ChildSpawnerCommands,
    icon: Handle<Image>,
    action: impl Component,
) {
    let colors = ButtonColors {
        idle: Color::srgb(0.85, 0.85, 0.85),
        hover: Color::WHITE,
        press: Color::WHITE,
    };
    parent.spawn((
        Button,
        Hovered::default(),
        Node {
            width: ICON_SIZE,
            height: ICON_SIZE,
            ..default()
        },
        ImageNode::new(icon).with_color(colors.idle),
        UiTransform::IDENTITY,
        colors,
        action,
    ));
}

// Option row (label text + widget)

pub struct UIOption<'a> {
    label: UIText<'a, UiNone>,
}

impl<'a> UIOption<'a> {
    pub fn new(style: &'a UIStyle, label: &str) -> Self {
        Self {
            label: UIText::simple(style, label).with_node(Node {
                flex_grow: 1.,
                ..default()
            }),
        }
    }

    pub fn add(
        self,
        parent: &mut ChildSpawnerCommands,
        children: impl FnOnce(&mut ChildSpawnerCommands),
    ) {
        parent
            .spawn(Node {
                width: OPTION_WIDTH,
                column_gap: MENU_ITEM_GAP,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|row| {
                self.label.add(row);
                children(row);
            });
    }
}
