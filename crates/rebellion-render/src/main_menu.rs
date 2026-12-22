//! Original 640x480 shuttle-cockpit main menu.
//!
//! `COMMON.DLL` bitmap 20001 contains only the empty cockpit shell. The
//! original game assembles the controls below from separate bitmap resources;
//! their geometry and command mapping are recovered in
//! `agent_docs/main-menu-parity.md`.

use egui_macroquad::egui::{
    self, Color32, Pos2, Rect, Sense, Shape, Stroke, Vec2, WidgetInfo, WidgetType,
};
use rebellion_core::dat::GalaxySize;
use rebellion_core::missions::MissionFaction;
use rebellion_core::world::FleetNaming;

use crate::audio::SfxKind;
use crate::bmp_cache::{resources, BmpCache, DllSource};
use crate::fleet_registry::{draw_fleet_registry, FleetRegistryState, RegistryOutcome};
use crate::panels::game_setup::Difficulty;

pub const LOGICAL_WIDTH: f32 = 640.0;
pub const LOGICAL_HEIGHT: f32 = 480.0;
pub const ORIGINAL_CONTROL_COUNT: usize = 14;
pub const MUSIC_TOGGLE_RECT: LogicalRect = LogicalRect::new(594.0, 10.0, 30.0, 22.0);
/// The Fleet Registry chip, a port extension, left of the music toggle.
pub const FLEET_REGISTRY_RECT: LogicalRect = LogicalRect::new(558.0, 10.0, 30.0, 22.0);
/// The Keep Messages chip, a port extension, left of the Fleet Registry.
pub const KEEP_MESSAGES_RECT: LogicalRect = LogicalRect::new(522.0, 10.0, 30.0, 22.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MainMenuControl {
    Easy,
    Intermediate,
    Expert,
    GalaxyLever,
    SmallGalaxy,
    MediumGalaxy,
    LargeGalaxy,
    GameType,
    Empire,
    Alliance,
    LoadOptions,
    Credits,
    Multiplayer,
    Quit,
    /// Rebellion Reborn convenience extension; not present in the 1998 cockpit.
    MusicToggle,
    /// Rebellion Reborn extension: opens the Fleet Registry
    /// (`crate::fleet_registry`); not present in the 1998 cockpit.
    FleetRegistry,
    /// Rebellion Reborn extension (owner, 2026-12-22): keeps every Message
    /// Log message until the player deletes it; not present in the 1998
    /// cockpit.
    KeepMessages,
}

impl MainMenuControl {
    /// The control's tooltip (`FUN_00405560`, TEXTCOMM): its buttons'
    /// 0x1001..0x100b, and the galaxy-size rect tools 0x100f "Standard
    /// Galaxy", 0x100e "Large Galaxy", 0x100d "Huge Galaxy". The port's own
    /// music toggle and Fleet Registry chip have none.
    #[must_use]
    pub const fn tooltip_string(self) -> Option<u16> {
        match self {
            Self::GalaxyLever => Some(0x1001),
            Self::Alliance => Some(0x1002),
            Self::Empire => Some(0x1003),
            Self::Multiplayer => Some(0x1004),
            Self::LoadOptions => Some(0x1005),
            Self::Quit => Some(0x1006),
            Self::Easy => Some(0x1007),
            Self::Intermediate => Some(0x1008),
            Self::Expert => Some(0x1009),
            Self::GameType => Some(0x100a),
            Self::Credits => Some(0x100b),
            Self::SmallGalaxy => Some(0x100f),
            Self::MediumGalaxy => Some(0x100e),
            Self::LargeGalaxy => Some(0x100d),
            Self::MusicToggle | Self::FleetRegistry | Self::KeepMessages => None,
        }
    }

    /// Stable DOM/keyboard order shared with the browser accessibility bridge.
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[must_use]
    pub fn from_index(index: u32) -> Option<Self> {
        CONTROL_RECTS
            .get(index as usize)
            .map(|(control, _)| *control)
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Easy => "Easy difficulty, X-wing",
            Self::Intermediate => "Intermediate difficulty, Star Destroyer",
            Self::Expert => "Expert difficulty, Death Star",
            Self::GalaxyLever => "Cycle galaxy size",
            Self::SmallGalaxy => "Small galaxy",
            Self::MediumGalaxy => "Medium galaxy",
            Self::LargeGalaxy => "Large galaxy",
            Self::GameType => "Toggle Standard or Headquarters Victory game",
            Self::Empire => "Start as the Galactic Empire",
            Self::Alliance => "Start as the Rebel Alliance",
            Self::LoadOptions => "Load game and options",
            Self::Credits => "Credits",
            Self::Multiplayer => "Multiplayer",
            Self::Quit => "Quit",
            Self::MusicToggle => "Menu music",
            Self::FleetRegistry => "Fleet registry",
            Self::KeepMessages => "Keep messages",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl LogicalRect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    fn contains(self, point: Pos2) -> bool {
        point.x >= self.x
            && point.x <= self.x + self.width
            && point.y >= self.y
            && point.y <= self.y + self.height
    }
}

pub const CONTROL_RECTS: &[(MainMenuControl, LogicalRect)] = &[
    (
        MainMenuControl::Easy,
        LogicalRect::new(61.0, 41.0, 51.0, 36.0),
    ),
    (
        MainMenuControl::Intermediate,
        LogicalRect::new(124.0, 40.0, 49.0, 36.0),
    ),
    (
        MainMenuControl::Expert,
        LogicalRect::new(187.0, 41.0, 45.0, 36.0),
    ),
    (
        MainMenuControl::GalaxyLever,
        LogicalRect::new(242.0, 271.0, 44.0, 47.0),
    ),
    (
        MainMenuControl::SmallGalaxy,
        LogicalRect::new(290.0, 293.0, 24.0, 21.0),
    ),
    (
        MainMenuControl::MediumGalaxy,
        LogicalRect::new(326.0, 293.0, 24.0, 21.0),
    ),
    (
        MainMenuControl::LargeGalaxy,
        LogicalRect::new(362.0, 293.0, 24.0, 21.0),
    ),
    (
        MainMenuControl::GameType,
        LogicalRect::new(305.0, 333.0, 42.0, 30.0),
    ),
    (
        MainMenuControl::Empire,
        LogicalRect::new(153.0, 308.0, 62.0, 55.0),
    ),
    (
        MainMenuControl::Alliance,
        LogicalRect::new(437.0, 307.0, 62.0, 55.0),
    ),
    (
        MainMenuControl::LoadOptions,
        LogicalRect::new(411.0, 232.0, 40.0, 37.0),
    ),
    (
        MainMenuControl::Credits,
        LogicalRect::new(459.0, 242.0, 33.0, 28.0),
    ),
    (
        MainMenuControl::Multiplayer,
        LogicalRect::new(67.0, 381.0, 51.0, 61.0),
    ),
    (
        MainMenuControl::Quit,
        LogicalRect::new(536.0, 393.0, 63.0, 64.0),
    ),
    (MainMenuControl::MusicToggle, MUSIC_TOGGLE_RECT),
    (MainMenuControl::FleetRegistry, FLEET_REGISTRY_RECT),
    (MainMenuControl::KeepMessages, KEEP_MESSAGES_RECT),
];

/// Persistent selections and animation state for the cockpit menu.
#[derive(Debug, Clone)]
pub struct MainMenuState {
    pub difficulty: Difficulty,
    pub galaxy_size: GalaxySize,
    /// The lever's direction (`+0x138`): it swings to Huge and back
    /// rather than wrapping round.
    pub lever_returning: bool,
    pub headquarters_only: bool,
    /// How the next new game names its fleets, set in the Fleet Registry.
    pub fleet_naming: FleetNaming,
    /// The Keep Messages chip: no Message Log message expires. A setting of
    /// the player's, stored with the Game Options.
    pub keep_messages: bool,
    registry: Option<FleetRegistryState>,
    hovered: Option<MainMenuControl>,
    hover_started_at: f64,
    keyboard_focus: Option<MainMenuControl>,
    semantic_focus: Option<MainMenuControl>,
    pending_sfx: Option<SfxKind>,
    /// Quit's question is open (REBDLOG 0x1202, A0 main-menu-quit/q0).
    quit_question: bool,
}

impl Default for MainMenuState {
    fn default() -> Self {
        Self {
            difficulty: Difficulty::Easy,
            galaxy_size: GalaxySize::Standard,
            lever_returning: false,
            headquarters_only: false,
            fleet_naming: FleetNaming::Original,
            keep_messages: false,
            registry: None,
            hovered: None,
            hover_started_at: 0.0,
            keyboard_focus: None,
            semantic_focus: None,
            pending_sfx: None,
            quit_question: false,
        }
    }
}

impl MainMenuState {
    /// The cockpit as it is rebuilt when a game is left (an ending's film,
    /// Restart): app state 3 (`FUN_00414a80`) builds a new menu window
    /// (`FUN_00404c30`), whose constructor sets the game type `+0xf4` to
    /// Standard (1), the difficulty `+0xf8` to Easy (0) and the galaxy size
    /// `+0xec` to 1, the values the first menu shows. So the selections of
    /// the game just left are gone (A0 2026-11-16-edited-saves x-43: "Standard
    /// Game" after a Headquarters Victory game's ending). The Fleet
    /// Registry's naming and the Keep Messages chip, port extensions, are
    /// kept.
    #[must_use]
    pub fn rebuilt(&self) -> Self {
        Self {
            fleet_naming: self.fleet_naming,
            keep_messages: self.keep_messages,
            ..Self::default()
        }
    }

    /// Take the sound assigned by the original COMMON.DLL control constructor.
    pub fn take_sfx(&mut self) -> Option<SfxKind> {
        self.pending_sfx.take()
    }

    /// Mirror DOM focus onto the authentic bitmap control without adding a
    /// visible replacement widget.
    pub fn set_semantic_focus(&mut self, control: Option<MainMenuControl>) {
        self.semantic_focus = control;
        if let Some(control) = control {
            self.keyboard_focus = Some(control);
        }
    }

    #[must_use]
    pub fn semantic_focus(&self) -> Option<MainMenuControl> {
        self.semantic_focus
    }

    /// Route assistive-technology activation through the exact pointer and
    /// canvas-keyboard behavior, including the recovered COMMON.DLL effect.
    /// The open Fleet Registry holds the cockpit beneath it still.
    pub fn activate_control(&mut self, control: MainMenuControl) -> Option<MainMenuAction> {
        if self.registry_open() || self.quit_question {
            return None;
        }
        self.pending_sfx = Some(sfx_for(control));
        activate(control, self)
    }

    /// Whether the Fleet Registry is open over the cockpit.
    #[must_use]
    pub const fn registry_open(&self) -> bool {
        self.registry.is_some()
    }

    /// Whether Quit's question is open over the cockpit.
    #[must_use]
    pub const fn quit_question_open(&self) -> bool {
        self.quit_question
    }
}

/// Actions produced by the original cockpit controls.
#[derive(Debug, Clone, PartialEq)]
pub enum MainMenuAction {
    StartGame {
        difficulty: Difficulty,
        faction: MissionFaction,
        galaxy_size: GalaxySize,
        headquarters_only: bool,
    },
    LoadGame,
    Credits,
    Multiplayer,
    Quit,
    ToggleMusic,
    /// The Keep Messages chip changed to this.
    KeepMessages(bool),
}

#[must_use]
pub fn main_menu_canvas_rect(viewport: Rect) -> Rect {
    let scale = (viewport.width() / LOGICAL_WIDTH)
        .min(viewport.height() / LOGICAL_HEIGHT)
        .max(0.0);
    let size = Vec2::new(LOGICAL_WIDTH * scale, LOGICAL_HEIGHT * scale);
    Rect::from_center_size(viewport.center(), size)
}

#[must_use]
pub fn control_rect(canvas: Rect, logical: LogicalRect) -> Rect {
    let scale = canvas.width() / LOGICAL_WIDTH;
    Rect::from_min_size(
        canvas.min + Vec2::new(logical.x * scale, logical.y * scale),
        Vec2::new(logical.width * scale, logical.height * scale),
    )
}

/// Device-pixel-aligned bounds shared by the extension's paint and hit paths.
#[must_use]
pub fn music_toggle_rect(canvas: Rect) -> Rect {
    extension_rect(canvas, MUSIC_TOGGLE_RECT)
}

/// The Fleet Registry chip's device-pixel-aligned bounds.
#[must_use]
pub fn fleet_registry_rect(canvas: Rect) -> Rect {
    extension_rect(canvas, FLEET_REGISTRY_RECT)
}

/// The Keep Messages chip's device-pixel-aligned bounds.
#[must_use]
pub fn keep_messages_rect(canvas: Rect) -> Rect {
    extension_rect(canvas, KEEP_MESSAGES_RECT)
}

fn extension_rect(canvas: Rect, logical: LogicalRect) -> Rect {
    let rect = control_rect(canvas, logical);
    Rect::from_min_max(
        Pos2::new(rect.min.x.round(), rect.min.y.round()),
        Pos2::new(rect.max.x.round(), rect.max.y.round()),
    )
}

fn logical_pointer(canvas: Rect, pointer: Pos2) -> Option<Pos2> {
    if !canvas.contains(pointer) || canvas.width() <= 0.0 {
        return None;
    }
    let scale = canvas.width() / LOGICAL_WIDTH;
    Some(Pos2::new(
        (pointer.x - canvas.min.x) / scale,
        (pointer.y - canvas.min.y) / scale,
    ))
}

#[must_use]
pub fn hit_test(canvas: Rect, pointer: Pos2) -> Option<MainMenuControl> {
    if music_toggle_rect(canvas).contains(pointer) {
        return Some(MainMenuControl::MusicToggle);
    }
    if fleet_registry_rect(canvas).contains(pointer) {
        return Some(MainMenuControl::FleetRegistry);
    }
    if keep_messages_rect(canvas).contains(pointer) {
        return Some(MainMenuControl::KeepMessages);
    }
    let logical = logical_pointer(canvas, pointer)?;
    CONTROL_RECTS[..ORIGINAL_CONTROL_COUNT]
        .iter()
        .find_map(|(control, rect)| rect.contains(logical).then_some(*control))
}

/// [`hit_test`] as the original resolves a press: an animated or strobe
/// control (`FUN_00603870`, `FUN_00602d30`) takes it only on a pixel of its
/// current bitmap other than the first pixel's colour, which `opaque(control,
/// x, y)` answers in the control's own pixels. A0 (2026-11-05, hit/): the
/// Intermediate monitor ignores its rectangle's keyed corners, (126, 73)
/// and (169, 43), and takes (144, 73). The galaxy-size screens are pointer
/// regions of the window (`FUN_00405050`) and keep their rectangles.
pub fn hit_test_exact(
    canvas: Rect,
    pointer: Pos2,
    mut opaque: impl FnMut(MainMenuControl, usize, usize) -> bool,
) -> Option<MainMenuControl> {
    if music_toggle_rect(canvas).contains(pointer) {
        return Some(MainMenuControl::MusicToggle);
    }
    if fleet_registry_rect(canvas).contains(pointer) {
        return Some(MainMenuControl::FleetRegistry);
    }
    if keep_messages_rect(canvas).contains(pointer) {
        return Some(MainMenuControl::KeepMessages);
    }
    let logical = logical_pointer(canvas, pointer)?;
    CONTROL_RECTS[..ORIGINAL_CONTROL_COUNT]
        .iter()
        .find_map(|(control, rect)| {
            if !rect.contains(logical) {
                return None;
            }
            if matches!(
                control,
                MainMenuControl::SmallGalaxy
                    | MainMenuControl::MediumGalaxy
                    | MainMenuControl::LargeGalaxy
            ) {
                return Some(*control);
            }
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "A pixel inside the control's rectangle."
            )]
            let (x, y) = ((logical.x - rect.x) as usize, (logical.y - rect.y) as usize);
            opaque(*control, x, y).then_some(*control)
        })
}

/// The menu's animation clock (`FUN_00405560` -> `FUN_00603b90`): one
/// periodic `timeSetEvent` of 66 ms whose callback (`LAB_004054a0`) steps
/// every animated button to its next frame (`FUN_00603a50`), so they run
/// in lockstep, looping, whether or not the pointer is on them (A0
/// tooltip/221..234: Load, Exit, Empire, Alliance, Head to Head and the
/// unselected difficulties all show moving frames at rest).
const ANIMATION_TICK_SECONDS: f64 = 0.066;

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "The tick count is a small positive frame index."
)]
fn animation_resource(start: u32, count: u32, now: f64) -> u32 {
    start + ((now / ANIMATION_TICK_SECONDS).max(0.0) as u64 % u64::from(count)) as u32
}

/// The game-type label's text: TEXTCOMM 0x1060 "Standard Game" or 0x1061
/// "Headquarters Victory" (`FUN_00406000` command 0x71), as shipped when
/// the table is not loaded.
fn game_type_label(headquarters_only: bool) -> String {
    let (id, shipped) = if headquarters_only {
        (0x1061, "Headquarters Victory")
    } else {
        (0x1060, "Standard Game")
    };
    crate::win_tooltip::module_string(crate::win_tooltip::StringModule::Common, id)
        .unwrap_or_else(|| shipped.to_owned())
}

/// The bitmap a control shows at `now` (seconds on the menu's clock).
///
/// The animated buttons (`FUN_00603870`: first frame, frame count, and as
/// their pressed art the id the port used to show at rest) loop on the
/// clock and show the pressed art only while held (`FUN_00602d30`). A
/// difficulty button is a toggle (`FUN_006030c0(8)`) whose selected and
/// pressed art is 11273 / 11275 / 11274; the unselected ones animate.
/// Credits (`FUN_00602150`) shows 11271, pressed 11272; the game type 10158,
/// 10159 when selected or pressed.
fn texture_for(control: MainMenuControl, state: &MainMenuState, pressed: bool, now: f64) -> u32 {
    let animated = |first, count, rest| {
        if pressed {
            rest
        } else {
            animation_resource(first, count, now)
        }
    };
    let difficulty = |level, first, selected| {
        if pressed || state.difficulty == level {
            selected
        } else {
            animation_resource(first, 30, now)
        }
    };
    match control {
        MainMenuControl::Easy => difficulty(Difficulty::Easy, 11061, 11273),
        MainMenuControl::Intermediate => difficulty(Difficulty::Medium, 11091, 11275),
        MainMenuControl::Expert => difficulty(Difficulty::Hard, 11121, 11274),
        // FUN_00405560 builds the lever (FUN_00603cd0) with its states in
        // the order 0x2713, 0x2712, 0x2711; its position starts at 2, which
        // command 0x6a turns into galaxy size 1 (FUN_00404c30's default):
        // Standard shows 10003 (A0 tooltip/221..234 base frames).
        MainMenuControl::GalaxyLever => match state.galaxy_size {
            GalaxySize::Standard => 10003,
            GalaxySize::Large => 10002,
            GalaxySize::Huge => 10001,
        },
        MainMenuControl::SmallGalaxy => 10019,
        MainMenuControl::MediumGalaxy => 10018,
        MainMenuControl::LargeGalaxy => 10017,
        MainMenuControl::GameType => {
            if state.headquarters_only || pressed {
                10159
            } else {
                10158
            }
        }
        MainMenuControl::Empire => animated(11001, 15, 10009),
        MainMenuControl::Alliance => animated(11031, 15, 10007),
        MainMenuControl::Multiplayer => animated(11151, 30, 10005),
        MainMenuControl::LoadOptions => animated(11241, 15, 10013),
        MainMenuControl::Credits => {
            if pressed {
                11272
            } else {
                11271
            }
        }
        MainMenuControl::Quit => animated(11181, 30, 10011),
        MainMenuControl::MusicToggle
        | MainMenuControl::FleetRegistry
        | MainMenuControl::KeepMessages => {
            unreachable!("the Rebellion Reborn extension chips use vector cockpit chrome")
        }
    }
}

fn draw_texture(
    painter: &egui::Painter,
    cache: &mut BmpCache,
    ctx: &egui::Context,
    resource_id: u32,
    rect: Rect,
) {
    if let Some(texture) = cache.get(ctx, DllSource::Common, resource_id) {
        painter.image(
            texture.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
}

/// The lever's next position and direction (`Class_0066dfc8_vt24`): its
/// position `+0x134` (2 Standard, 1 Large, 0 Huge, command 0x6a) steps by
/// one in its direction `+0x138`; past either end it turns back to 1. From
/// Standard it runs Large, Huge, Large, Standard, Large... (A0
/// main-menu-states 01..04).
const fn next_lever_position(size: GalaxySize, returning: bool) -> (GalaxySize, bool) {
    match (size, returning) {
        (GalaxySize::Huge, false) => (GalaxySize::Large, false),
        (GalaxySize::Large, false) => (GalaxySize::Standard, false),
        (GalaxySize::Standard, false) => (GalaxySize::Large, true),
        (GalaxySize::Standard, true) => (GalaxySize::Large, true),
        (GalaxySize::Large, true) => (GalaxySize::Huge, true),
        (GalaxySize::Huge, true) => (GalaxySize::Large, false),
    }
}

fn activate(control: MainMenuControl, state: &mut MainMenuState) -> Option<MainMenuAction> {
    match control {
        MainMenuControl::Easy => state.difficulty = Difficulty::Easy,
        MainMenuControl::Intermediate => state.difficulty = Difficulty::Medium,
        MainMenuControl::Expert => state.difficulty = Difficulty::Hard,
        MainMenuControl::GalaxyLever => {
            (state.galaxy_size, state.lever_returning) =
                next_lever_position(state.galaxy_size, state.lever_returning);
        }
        MainMenuControl::SmallGalaxy => state.galaxy_size = GalaxySize::Standard,
        MainMenuControl::MediumGalaxy => state.galaxy_size = GalaxySize::Large,
        MainMenuControl::LargeGalaxy => state.galaxy_size = GalaxySize::Huge,
        MainMenuControl::GameType => state.headquarters_only = !state.headquarters_only,
        MainMenuControl::Empire | MainMenuControl::Alliance => {
            return Some(MainMenuAction::StartGame {
                difficulty: state.difficulty,
                faction: if control == MainMenuControl::Alliance {
                    MissionFaction::Alliance
                } else {
                    MissionFaction::Empire
                },
                galaxy_size: state.galaxy_size,
                headquarters_only: state.headquarters_only,
            });
        }
        MainMenuControl::LoadOptions => return Some(MainMenuAction::LoadGame),
        MainMenuControl::Credits => return Some(MainMenuAction::Credits),
        MainMenuControl::Multiplayer => return Some(MainMenuAction::Multiplayer),
        // The quit question first (FUN_00414330: FUN_00401110(0x470, 0,
        // 0x1202); A0 main-menu-quit/q0 shows it over the cockpit); its Yes
        // quits.
        MainMenuControl::Quit => state.quit_question = true,
        MainMenuControl::MusicToggle => return Some(MainMenuAction::ToggleMusic),
        MainMenuControl::FleetRegistry => state.registry = Some(FleetRegistryState::new()),
        MainMenuControl::KeepMessages => {
            state.keep_messages = !state.keep_messages;
            return Some(MainMenuAction::KeepMessages(state.keep_messages));
        }
    }
    None
}

fn sfx_for(control: MainMenuControl) -> SfxKind {
    match control {
        MainMenuControl::GalaxyLever
        | MainMenuControl::SmallGalaxy
        | MainMenuControl::MediumGalaxy
        | MainMenuControl::LargeGalaxy => SfxKind::MenuGalaxySize,
        MainMenuControl::Multiplayer => SfxKind::MenuLoadOptions,
        MainMenuControl::Quit => SfxKind::MenuQuit,
        _ => SfxKind::MenuSelect,
    }
}

fn adjacent_control(current: Option<MainMenuControl>, backwards: bool) -> MainMenuControl {
    let len = CONTROL_RECTS.len();
    let index = current
        .and_then(|focused| {
            CONTROL_RECTS
                .iter()
                .position(|(control, _)| *control == focused)
        })
        .unwrap_or(if backwards { 0 } else { len - 1 });
    let next = if backwards {
        (index + len - 1) % len
    } else {
        (index + 1) % len
    };
    CONTROL_RECTS[next].0
}

#[expect(
    clippy::too_many_lines,
    reason = "Keep this existing ordered routine together; splitting its phases is a separate refactor."
)]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "Rendering uses floating pixel coordinates and fixed-width resource IDs; retain existing rounding and narrowing."
)]
fn draw_music_toggle(
    painter: &egui::Painter,
    rect: Rect,
    music_enabled: bool,
    hovered: bool,
    pressed: bool,
    hover_elapsed: f64,
) {
    // Egui centers line strokes on their paths. Clip the complete device to
    // the shared interaction rect so sub-native scales cannot paint a bevel
    // pixel outside the clickable housing.
    let painter = painter.with_clip_rect(rect);
    let scale = rect.width() / 30.0;
    let stroke = scale.max(1.0);
    let top_left = Color32::from_rgb(214, 226, 222);
    let face = Color32::from_rgb(166, 180, 176);
    let bottom_right = Color32::from_rgb(92, 104, 104);
    let lip = Color32::from_rgb(24, 24, 32);
    painter.rect_filled(rect, scale, face);
    painter.add(Shape::line(
        vec![rect.left_bottom(), rect.left_top(), rect.right_top()],
        Stroke::new(stroke, top_left),
    ));
    painter.add(Shape::line(
        vec![rect.left_bottom(), rect.right_bottom(), rect.right_top()],
        Stroke::new(stroke, bottom_right),
    ));
    let aperture = rect.shrink(3.0 * scale);
    painter.rect_filled(aperture, 0.5 * scale, Color32::from_rgb(8, 10, 14));
    painter.rect_stroke(
        aperture,
        0.5 * scale,
        Stroke::new(stroke, lip),
        egui::StrokeKind::Inside,
    );

    let pressed_offset = if pressed { scale } else { 0.0 };
    let center_y = rect.center().y + pressed_offset;
    let core_alpha = if pressed {
        90
    } else if !music_enabled {
        110
    } else if hovered && ((hover_elapsed * 5.0) as u32 % 2 == 1) {
        160
    } else {
        230
    };
    let icon = Color32::from_rgba_unmultiplied(176, 226, 240, core_alpha);
    let bloom = Color32::from_rgba_unmultiplied(72, 168, 216, 64);
    let origin_x = rect.left() + pressed_offset;
    let speaker_body = Rect::from_min_max(
        Pos2::new(origin_x + 5.0 * scale, center_y - 2.5 * scale),
        Pos2::new(origin_x + 9.0 * scale, center_y + 2.5 * scale),
    );
    let speaker_cone = vec![
        Pos2::new(origin_x + 9.0 * scale, center_y - 2.5 * scale),
        Pos2::new(origin_x + 14.0 * scale, center_y - 6.0 * scale),
        Pos2::new(origin_x + 14.0 * scale, center_y + 6.0 * scale),
        Pos2::new(origin_x + 9.0 * scale, center_y + 2.5 * scale),
    ];
    painter.rect_filled(speaker_body.expand(scale), scale, bloom);
    for dx in [-0.75, 0.75] {
        painter.add(Shape::convex_polygon(
            speaker_cone
                .iter()
                .map(|point| Pos2::new(point.x + dx * scale, point.y))
                .collect(),
            bloom,
            Stroke::NONE,
        ));
    }
    painter.rect_filled(speaker_body, 0.5 * scale, icon);
    painter.add(Shape::convex_polygon(speaker_cone, icon, Stroke::NONE));
    if music_enabled {
        for (x, height) in [(16.0, 3.5), (19.5, 5.5)] {
            let points = vec![
                Pos2::new(origin_x + x * scale, center_y - height * scale),
                Pos2::new(origin_x + (x + 2.0) * scale, center_y),
                Pos2::new(origin_x + x * scale, center_y + height * scale),
            ];
            painter.add(Shape::line(
                points.clone(),
                Stroke::new((3.0 * scale).max(1.0), bloom),
            ));
            painter.add(Shape::line(
                points,
                Stroke::new((1.5 * scale).max(1.0), icon),
            ));
        }
    } else {
        painter.line_segment(
            [
                Pos2::new(origin_x + 5.0 * scale, center_y + 6.0 * scale),
                Pos2::new(origin_x + 22.0 * scale, center_y - 6.0 * scale),
            ],
            Stroke::new((1.5 * scale).max(1.0), icon),
        );
    }

    let scan_phase = if hovered && ((hover_elapsed * 5.0) as u32 % 2 == 1) {
        1.0
    } else {
        0.0
    };
    for line in -2..=2 {
        let dy = (line as f32 * 2.0 + scan_phase) * scale;
        let abs_y = (line as f32 * 2.0 + scan_phase).abs();
        let left = if abs_y <= 2.5 {
            origin_x + 5.0 * scale
        } else {
            origin_x + (9.0 + (abs_y - 2.5) * (5.0 / 3.5)) * scale
        };
        painter.line_segment(
            [
                Pos2::new(left, center_y + dy),
                Pos2::new(origin_x + 14.0 * scale, center_y + dy),
            ],
            Stroke::new(stroke, Color32::from_black_alpha(96)),
        );
    }

    // Keep the state lamp wholly inside the dark aperture. Sitting it on the
    // lower bevel made the final device pixel look clipped at some scales.
    let led_surround = Rect::from_min_size(
        Pos2::new(rect.right() - 9.0 * scale, rect.top() + 3.0 * scale),
        Vec2::new(6.0 * scale, 5.0 * scale),
    );
    painter.rect_filled(led_surround, 0.0, Color32::from_rgb(24, 30, 32));
    let led = led_surround.shrink(scale);
    painter.rect_filled(
        led,
        0.0,
        if pressed {
            Color32::from_rgb(32, 38, 38)
        } else if music_enabled {
            Color32::from_rgb(72, 232, 96)
        } else {
            Color32::from_rgb(232, 92, 72)
        },
    );
}

/// Draw the assembled cockpit and return an action when a control activates.
#[expect(
    clippy::too_many_lines,
    reason = "Keep this existing ordered routine together; splitting its phases is a separate refactor."
)]
pub fn draw_main_menu(
    ctx: &egui::Context,
    cache: &mut BmpCache,
    state: &mut MainMenuState,
    music_enabled: bool,
) -> Option<MainMenuAction> {
    let mut action = None;
    egui::CentralPanel::default()
        .frame(egui::Frame::default().fill(Color32::BLACK))
        .show(ctx, |ui| {
            let canvas = main_menu_canvas_rect(ui.max_rect());
            // The shared tooltip (FUN_006008e0) over the menu's 640 by 480.
            crate::win_tooltip::paint(ctx, canvas.min, canvas.width() / LOGICAL_WIDTH);
            let now = ctx.input(|input| input.time);
            // egui owns Tab/Shift+Tab traversal for these focusable controls.
            // Handling Tab here as well advances twice in the browser.
            let focus_direction = ui.input(|input| {
                if input.key_pressed(egui::Key::ArrowLeft) || input.key_pressed(egui::Key::ArrowUp)
                {
                    Some(true)
                } else if input.key_pressed(egui::Key::ArrowRight)
                    || input.key_pressed(egui::Key::ArrowDown)
                {
                    Some(false)
                } else {
                    None
                }
            });
            if let Some(backwards) = focus_direction.filter(|_| !state.registry_open()) {
                let focused = adjacent_control(state.keyboard_focus, backwards);
                state.keyboard_focus = Some(focused);
                ui.memory_mut(|memory| memory.request_focus(ui.id().with(focused as u8)));
            }
            let hovered = ctx
                .input(|input| input.pointer.hover_pos())
                .filter(|_| !state.registry_open())
                .and_then(|pointer| {
                    hit_test_exact(canvas, pointer, |control, x, y| {
                        let resource = texture_for(control, state, false, now);
                        // Without the original bitmap, its rectangle.
                        cache
                            .original_resource_size(DllSource::Common, resource)
                            .is_none()
                            || cache.is_resource_hit(DllSource::Common, resource, x, y)
                    })
                });
            if hovered != state.hovered {
                state.hovered = hovered;
                state.hover_started_at = now;
            }
            let hover_elapsed = (now - state.hover_started_at).max(0.0);

            if let Some(background) =
                cache.get(ctx, DllSource::Common, resources::common::MAIN_MENU_BG)
            {
                ui.painter().image(
                    background.id(),
                    canvas,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }

            let galaxy_indicator = match state.galaxy_size {
                GalaxySize::Standard => MainMenuControl::SmallGalaxy,
                GalaxySize::Large => MainMenuControl::MediumGalaxy,
                GalaxySize::Huge => MainMenuControl::LargeGalaxy,
            };

            for (control, logical) in CONTROL_RECTS {
                // Only the selected galaxy screen receives the original
                // highlight overlay; the three galaxy images are in 20001.
                let draw_control = !matches!(
                    control,
                    MainMenuControl::SmallGalaxy
                        | MainMenuControl::MediumGalaxy
                        | MainMenuControl::LargeGalaxy
                ) || *control == galaxy_indicator;
                let rect = match control {
                    MainMenuControl::MusicToggle => music_toggle_rect(canvas),
                    MainMenuControl::FleetRegistry => fleet_registry_rect(canvas),
                    MainMenuControl::KeepMessages => keep_messages_rect(canvas),
                    _ => control_rect(canvas, *logical),
                };
                let response = ui.interact(rect, ui.id().with(*control as u8), Sense::click());
                if state.hovered == Some(*control) {
                    if let Some(text) = control.tooltip_string().and_then(|id| {
                        crate::win_tooltip::module_string(
                            crate::win_tooltip::StringModule::Common,
                            id,
                        )
                    }) {
                        crate::win_tooltip::tool(ctx, response.id, &text);
                    }
                }
                response.widget_info(|| {
                    if *control == MainMenuControl::MusicToggle {
                        WidgetInfo::selected(
                            WidgetType::Button,
                            true,
                            music_enabled,
                            control.label(),
                        )
                    } else if *control == MainMenuControl::KeepMessages {
                        WidgetInfo::selected(
                            WidgetType::Button,
                            true,
                            state.keep_messages,
                            control.label(),
                        )
                    } else {
                        WidgetInfo::labeled(WidgetType::Button, true, control.label())
                    }
                });
                let keyboard_activation = response.has_focus()
                    && ui.input(|input| {
                        input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::Space)
                    });

                if response.has_focus() {
                    state.keyboard_focus = Some(*control);
                }

                if *control == MainMenuControl::MusicToggle {
                    draw_music_toggle(
                        ui.painter(),
                        rect,
                        music_enabled,
                        state.hovered == Some(*control),
                        response.is_pointer_button_down_on(),
                        hover_elapsed,
                    );
                } else if *control == MainMenuControl::FleetRegistry {
                    draw_registry_chip(
                        ui.painter(),
                        rect,
                        state.fleet_naming == FleetNaming::Canonical,
                        state.hovered == Some(*control),
                        response.is_pointer_button_down_on(),
                    );
                } else if *control == MainMenuControl::KeepMessages {
                    draw_keep_messages_chip(
                        ui.painter(),
                        rect,
                        state.keep_messages,
                        state.hovered == Some(*control),
                        response.is_pointer_button_down_on(),
                    );
                } else if draw_control {
                    let resource_id = texture_for(
                        *control,
                        state,
                        response.is_pointer_button_down_on() && state.hovered == Some(*control),
                        now,
                    );
                    draw_texture(ui.painter(), cache, ctx, resource_id, rect);
                }

                let focus_visible = state
                    .semantic_focus
                    .map_or_else(|| response.has_focus(), |focused| focused == *control);
                if focus_visible {
                    ui.painter().rect_stroke(
                        rect.expand(2.0),
                        1.0,
                        Stroke::new((canvas.width() / LOGICAL_WIDTH).max(1.0), Color32::GOLD),
                        egui::StrokeKind::Outside,
                    );
                }
                // egui expands clickable widgets by its interaction radius. The
                // original menu only activated inside its Win32 control rect.
                let exact_pointer_activation =
                    response.clicked() && state.hovered == Some(*control);
                if exact_pointer_activation || keyboard_activation {
                    action = state.activate_control(*control);
                }
            }

            // FUN_00405560: a text object at (271, 374), 110 by 14 (its
            // FUN_00601620 arguments), colour 0x200ff00, format 0x25 (centred,
            // one line), showing TEXTCOMM 0x1060 "Standard Game"; command
            // 0x71 swaps in 0x1061 "Headquarters Victory" (FUN_00406000).
            // The A0 ink is 8 rows tall and 74 wide (tooltip/221..234 base
            // frames): "Standard Game" is Arial at 11 ppem, font 10 (the
            // 14-pixel cell, theme::original_font_ppem), as DrawTextA sets it.
            let label_rect = control_rect(canvas, LogicalRect::new(271.0, 374.0, 110.0, 14.0));
            let scale = canvas.width() / LOGICAL_WIDTH;
            crate::theme::paint_gdi_text(
                ui.painter(),
                label_rect,
                scale,
                10,
                &game_type_label(state.headquarters_only),
                Color32::from_rgb(0, 255, 0),
                (
                    crate::theme::GdiAlign::Center,
                    crate::theme::GdiVAlign::VCenter,
                ),
            );
        });
    if state.quit_question {
        let canvas = main_menu_canvas_rect(ctx.screen_rect());
        let text =
            crate::win_tooltip::module_string(crate::win_tooltip::StringModule::Dialog, 0x1202)
                .unwrap_or_else(|| "Are you sure you want to quit?".to_owned());
        // The cockpit's realized palette (COMMON 20001's, entry 254 white):
        // A0 main-menu-quit/q0's dialog is 10623 in its nearest entries.
        let palette = crate::rebdlog_dialog::realized_palette(
            cache,
            DllSource::Common,
            resources::common::MAIN_MENU_BG,
        );
        let answer = egui::Area::new(egui::Id::new("main-menu-quit-question"))
            .order(egui::Order::Foreground)
            .fixed_pos(canvas.min)
            .show(ctx, |ui| {
                ui.set_min_size(canvas.size());
                crate::rebdlog_dialog::paint(
                    ui,
                    ctx,
                    cache,
                    crate::rebdlog_dialog::Screen {
                        origin: canvas.min,
                        scale: canvas.width() / LOGICAL_WIDTH,
                    },
                    crate::rebdlog_dialog::Kind::Question,
                    &crate::rebdlog_dialog::Texts {
                        first: None,
                        second: &text,
                    },
                    &palette,
                    "shuttle",
                )
            })
            .inner;
        // Escape answers No, as the dialog's X.
        let answer = answer.or_else(|| {
            ctx.input(|input| input.key_pressed(egui::Key::Escape))
                .then_some(false)
        });
        match answer {
            Some(true) => {
                state.quit_question = false;
                action = Some(MainMenuAction::Quit);
            }
            Some(false) => state.quit_question = false,
            None => {}
        }
    }
    if let Some(registry) = state.registry.as_mut() {
        let canvas = main_menu_canvas_rect(ctx.screen_rect());
        let emblems = [MainMenuControl::Empire, MainMenuControl::Alliance].map(|control| {
            let resource_id = texture_for(control, &MainMenuState::default(), true, 0.0);
            cache
                .get(ctx, DllSource::Common, resource_id)
                .map(|texture| texture.id())
        });
        if draw_fleet_registry(ctx, canvas, registry, &mut state.fleet_naming, emblems)
            == RegistryOutcome::Close
        {
            state.registry = None;
            state.pending_sfx = Some(SfxKind::MenuSelect);
        }
    }
    action
}

/// The Fleet Registry chip: the music toggle's housing, a three-line
/// registry glyph, and a lamp lit while canonical names are chosen.
/// The extension chips' housing: a bevelled plate with a dark aperture.
/// Returns the chip's scale and its glyph colour.
fn draw_chip_housing(
    painter: &egui::Painter,
    rect: Rect,
    hovered: bool,
    pressed: bool,
) -> (f32, Color32) {
    let scale = rect.width() / 30.0;
    let stroke = scale.max(1.0);
    painter.rect_filled(rect, scale, Color32::from_rgb(166, 180, 176));
    painter.add(Shape::line(
        vec![rect.left_bottom(), rect.left_top(), rect.right_top()],
        Stroke::new(stroke, Color32::from_rgb(214, 226, 222)),
    ));
    painter.add(Shape::line(
        vec![rect.left_bottom(), rect.right_bottom(), rect.right_top()],
        Stroke::new(stroke, Color32::from_rgb(92, 104, 104)),
    ));
    let aperture = rect.shrink(3.0 * scale);
    painter.rect_filled(aperture, 0.5 * scale, Color32::from_rgb(8, 10, 14));
    let alpha = if pressed {
        90
    } else if hovered {
        255
    } else {
        200
    };
    (scale, Color32::from_rgba_unmultiplied(80, 255, 80, alpha))
}

/// A chip's lamp, lit amber when its option is on.
fn draw_chip_lamp(painter: &egui::Painter, rect: Rect, scale: f32, lit: bool) {
    let lamp = Rect::from_min_size(
        Pos2::new(rect.right() - 9.0 * scale, rect.top() + 3.0 * scale),
        Vec2::new(6.0 * scale, 5.0 * scale),
    );
    painter.rect_filled(lamp, 0.0, Color32::from_rgb(24, 30, 32));
    painter.rect_filled(
        lamp.shrink(scale),
        0.0,
        if lit {
            Color32::from_rgb(255, 190, 60)
        } else {
            Color32::from_rgb(40, 52, 44)
        },
    );
}

fn draw_registry_chip(
    painter: &egui::Painter,
    rect: Rect,
    canonical: bool,
    hovered: bool,
    pressed: bool,
) {
    let painter = painter.with_clip_rect(rect);
    let (scale, glyph) = draw_chip_housing(&painter, rect, hovered, pressed);
    let offset = if pressed { scale } else { 0.0 };
    for (row, width) in [(-4.0, 11.0), (0.0, 8.0), (4.0, 10.0)] {
        let y = rect.center().y + (row * scale) + offset;
        let x = rect.left() + 6.0 * scale + offset;
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(x, y - scale), Vec2::splat(2.0 * scale)),
            0.0,
            glyph,
        );
        painter.line_segment(
            [
                Pos2::new(x + 4.0 * scale, y),
                Pos2::new(x + (4.0 + width) * scale, y),
            ],
            Stroke::new((1.5 * scale).max(1.0), glyph),
        );
    }
    draw_chip_lamp(&painter, rect, scale, canonical);
}

/// The Keep Messages chip: an envelope, its lamp lit while messages are
/// kept.
fn draw_keep_messages_chip(
    painter: &egui::Painter,
    rect: Rect,
    keep: bool,
    hovered: bool,
    pressed: bool,
) {
    let painter = painter.with_clip_rect(rect);
    let (scale, glyph) = draw_chip_housing(&painter, rect, hovered, pressed);
    let offset = if pressed { scale } else { 0.0 };
    let envelope = Rect::from_min_size(
        Pos2::new(
            rect.left() + 6.0 * scale + offset,
            rect.top() + 7.0 * scale + offset,
        ),
        Vec2::new(13.0 * scale, 9.0 * scale),
    );
    let line = Stroke::new((1.5 * scale).max(1.0), glyph);
    painter.rect_stroke(envelope, 0.0, line, egui::StrokeKind::Inside);
    painter.add(Shape::line(
        vec![
            envelope.left_top(),
            Pos2::new(envelope.center().x, envelope.center().y + scale),
            envelope.right_top(),
        ],
        line,
    ));
    draw_chip_lamp(&painter, rect, scale, keep);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The filled and stroked rectangles one frame of the menu paints, with
    /// `state`, on a 1280 by 960 screen (scale 2).
    fn painted_rects(state: &mut MainMenuState) -> Vec<egui::epaint::RectShape> {
        fn walk(shape: &Shape, out: &mut Vec<egui::epaint::RectShape>) {
            match shape {
                Shape::Rect(rect) => out.push(rect.clone()),
                Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
                _ => {}
            }
        }
        let ctx = egui::Context::default();
        let mut cache = BmpCache::new();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 960.0))),
            ..Default::default()
        };
        let output = ctx.run(input, |ctx| {
            let _ = draw_main_menu(ctx, &mut cache, state, true);
        });
        let mut out = Vec::new();
        for clipped in &output.shapes {
            walk(&clipped.shape, &mut out);
        }
        out
    }

    #[test]
    fn the_keep_messages_chip_paints_its_housing_envelope_and_a_lamp_lit_only_when_on() {
        let canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 960.0));
        let chip = keep_messages_rect(canvas);
        let amber = Color32::from_rgb(255, 190, 60);
        let inside = |shape: &egui::epaint::RectShape| chip.contains_rect(shape.rect);
        for keep in [false, true] {
            let mut state = MainMenuState {
                keep_messages: keep,
                ..MainMenuState::default()
            };
            let rects = painted_rects(&mut state);
            let chip_rects: Vec<_> = rects.iter().filter(|shape| inside(shape)).collect();
            assert!(
                chip_rects
                    .iter()
                    .any(|shape| shape.rect == chip
                        && shape.fill == Color32::from_rgb(166, 180, 176)),
                "housing"
            );
            assert!(
                chip_rects.iter().any(|shape| shape.rect
                    == Rect::from_min_size(Pos2::new(1056.0, 34.0), Vec2::new(26.0, 18.0))
                    && shape.stroke.width == 3.0),
                "envelope"
            );
            assert!(
                chip_rects.iter().any(|shape| shape.rect == chip.shrink(6.0)
                    && shape.corner_radius == egui::CornerRadius::same(1)),
                "aperture"
            );
            let lamp = Rect::from_min_size(Pos2::new(1086.0, 26.0), Vec2::new(12.0, 10.0));
            assert!(chip_rects.iter().any(|shape| shape.rect == lamp));
            let lit = chip_rects
                .iter()
                .any(|shape| shape.rect == lamp.shrink(2.0) && shape.fill == amber);
            assert_eq!(lit, keep);
            // The registry chip's lamp keeps its own state (Original naming).
            let registry = fleet_registry_rect(canvas);
            assert!(!rects
                .iter()
                .any(|shape| registry.contains_rect(shape.rect) && shape.fill == amber));
            assert!(rects.iter().any(|shape| shape.rect == registry));
        }
    }

    #[test]
    fn each_original_control_has_its_tooltip_string() {
        // FUN_00405560 (TEXTCOMM 0x1001..0x100b, rect tools 0x100d..0x100f).
        use super::MainMenuControl as C;
        let tips: Vec<_> = [
            C::GalaxyLever,
            C::Alliance,
            C::Empire,
            C::Multiplayer,
            C::LoadOptions,
            C::Quit,
            C::Easy,
            C::Intermediate,
            C::Expert,
            C::GameType,
            C::Credits,
            C::SmallGalaxy,
            C::MediumGalaxy,
            C::LargeGalaxy,
        ]
        .map(C::tooltip_string)
        .into_iter()
        .collect();
        assert_eq!(
            tips,
            [
                0x1001, 0x1002, 0x1003, 0x1004, 0x1005, 0x1006, 0x1007, 0x1008, 0x1009, 0x100a,
                0x100b, 0x100f, 0x100e, 0x100d
            ]
            .map(Some)
        );
        assert_eq!(C::MusicToggle.tooltip_string(), None);
        assert_eq!(C::FleetRegistry.tooltip_string(), None);
    }

    fn viewport(width: f32, height: f32) -> Rect {
        Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height))
    }

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "These regression checks require exact copied values, endpoints, and pixel coordinates."
    )]
    fn preserves_four_by_three_and_centers_letterbox() {
        let wide = main_menu_canvas_rect(viewport(1280.0, 800.0));
        assert!((wide.width() - 1066.6666).abs() < 0.001);
        assert_eq!(wide.height(), 800.0);
        assert!((wide.min.x - 106.6667).abs() < 0.001);
        assert_eq!(wide.min.y, 0.0);

        let tall = main_menu_canvas_rect(viewport(640.0, 600.0));
        assert_eq!(tall.size(), Vec2::new(640.0, 480.0));
        assert_eq!(tall.min, Pos2::new(0.0, 60.0));
    }

    #[test]
    fn transformed_hit_testing_matches_original_regions() {
        // Source: COMMON.DLL control geometry (agent_docs/main-menu-parity.md).
        let canvas = main_menu_canvas_rect(viewport(1280.0, 960.0));
        assert_eq!(
            hit_test(canvas, Pos2::new(122.0, 82.0)),
            Some(MainMenuControl::Easy)
        );
        assert_eq!(
            hit_test(canvas, Pos2::new(936.0, 670.0)),
            Some(MainMenuControl::Alliance)
        );
        assert_eq!(hit_test(canvas, Pos2::new(5.0, 5.0)), None);
    }

    #[test]
    fn cockpit_destination_hotspots_match_their_artwork() {
        // Source: COMMON.DLL control geometry and resource mapping (agent_docs/main-menu-parity.md).
        for scale in [1.0, 2.0] {
            let canvas = main_menu_canvas_rect(viewport(640.0 * scale, 480.0 * scale));
            for (point, control, action, bitmap) in [
                (
                    Pos2::new(92.0, 411.0),
                    MainMenuControl::Multiplayer,
                    MainMenuAction::Multiplayer,
                    10005,
                ),
                (
                    Pos2::new(431.0, 250.0),
                    MainMenuControl::LoadOptions,
                    MainMenuAction::LoadGame,
                    10013,
                ),
                (
                    Pos2::new(475.0, 256.0),
                    MainMenuControl::Credits,
                    MainMenuAction::Credits,
                    11272,
                ),
            ] {
                let hit = hit_test(canvas, Pos2::new(point.x * scale, point.y * scale));
                assert_eq!(hit, Some(control));
                let mut state = MainMenuState::default();
                assert_eq!(state.activate_control(hit.unwrap()), Some(action));
                // The art under the held pointer (FUN_00602d30's pressed
                // art, FUN_00603870's last id).
                assert_eq!(texture_for(control, &state, true, 0.0), bitmap);
                assert_eq!(
                    MainMenuControl::from_index(
                        u32::try_from(control.index()).expect("menu control index fits in u32"),
                    ),
                    Some(control)
                );
            }
        }
    }

    #[test]
    fn a_press_takes_a_control_only_on_its_bitmaps_opaque_pixels() {
        // A0 2026-11-05 (hit/): the Intermediate monitor's keyed corners
        // (126, 73) and (169, 43) leave Easy chosen; (144, 73) takes it.
        let canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 480.0));
        let mut asked = Vec::new();
        let keyed_corners = |control, x: usize, y: usize| {
            asked.push((control, x, y));
            !(x < 10 && y > 30) && !(x > 41 && y < 5)
        };
        assert_eq!(
            hit_test_exact(canvas, Pos2::new(126.0, 73.0), keyed_corners),
            None
        );
        assert_eq!(asked, vec![(MainMenuControl::Intermediate, 2, 33)]);
        let open = |_, _, _| true;
        let shut = |_, _, _| false;
        assert_eq!(
            hit_test_exact(canvas, Pos2::new(144.0, 73.0), open),
            Some(MainMenuControl::Intermediate)
        );
        assert_eq!(hit_test_exact(canvas, Pos2::new(169.0, 43.0), shut), None);
        // FUN_00405050: the galaxy-size screens are the window's pointer
        // regions, whole rectangles.
        assert_eq!(
            hit_test_exact(canvas, Pos2::new(291.0, 294.0), shut),
            Some(MainMenuControl::SmallGalaxy)
        );
        assert_eq!(
            hit_test_exact(canvas, Pos2::new(609.0, 25.0), shut),
            Some(MainMenuControl::MusicToggle)
        );
        assert_eq!(hit_test_exact(canvas, Pos2::new(5.0, 5.0), open), None);
    }

    #[test]
    fn expert_hit_region_does_not_leak_into_adjacent_pixels() {
        // Source: COMMON.DLL Expert control geometry (agent_docs/main-menu-parity.md).
        let canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 480.0));

        assert_eq!(hit_test(canvas, Pos2::new(186.9, 59.0)), None);
        assert_eq!(
            hit_test(canvas, Pos2::new(187.0, 59.0)),
            Some(MainMenuControl::Expert)
        );
        assert_eq!(
            hit_test(canvas, Pos2::new(232.0, 59.0)),
            Some(MainMenuControl::Expert)
        );
        assert_eq!(hit_test(canvas, Pos2::new(232.1, 59.0)), None);
    }

    #[test]
    fn original_defaults_and_control_transitions_are_stable() {
        // Source: COMMON.DLL default difficulty/galaxy/HQ settings (agent_docs/main-menu-parity.md).
        let mut state = MainMenuState::default();
        assert_eq!(state.difficulty, Difficulty::Easy);
        assert_eq!(state.galaxy_size, GalaxySize::Standard);
        assert!(!state.headquarters_only);

        activate(MainMenuControl::GalaxyLever, &mut state);
        assert_eq!(state.galaxy_size, GalaxySize::Large);
        activate(MainMenuControl::Expert, &mut state);
        activate(MainMenuControl::GameType, &mut state);
        assert_eq!(state.difficulty, Difficulty::Hard);
        assert!(state.headquarters_only);

        assert_eq!(
            activate(MainMenuControl::Empire, &mut state),
            Some(MainMenuAction::StartGame {
                difficulty: Difficulty::Hard,
                faction: MissionFaction::Empire,
                galaxy_size: GalaxySize::Large,
                headquarters_only: true,
            })
        );
    }

    #[test]
    fn leaving_a_game_rebuilds_the_cockpit_with_its_first_selections() {
        // FUN_00414a80 state 3 builds a new menu window (FUN_00404c30:
        // game type +0xf4 = 1 Standard, difficulty +0xf8 = 0 Easy, galaxy
        // +0xec = 1); A0 2026-11-16-edited-saves x-24 "Headquarters Victory"
        // before the game, x-43 "Standard Game" after its ending.
        let mut state = MainMenuState::default();
        activate(MainMenuControl::Expert, &mut state);
        activate(MainMenuControl::GalaxyLever, &mut state);
        activate(MainMenuControl::GameType, &mut state);
        state.fleet_naming = FleetNaming::Canonical;

        let rebuilt = state.rebuilt();
        assert_eq!(rebuilt.difficulty, Difficulty::Easy);
        assert_eq!(rebuilt.galaxy_size, GalaxySize::Standard);
        assert!(!rebuilt.lever_returning);
        assert!(!rebuilt.headquarters_only);
        assert!(!rebuilt.registry_open());
        assert!(!rebuilt.quit_question_open());
        // The Fleet Registry's choice is a port extension and stays.
        assert_eq!(rebuilt.fleet_naming, FleetNaming::Canonical);
    }

    #[test]
    fn resource_families_match_binary_mapping() {
        // FUN_00405560 / FUN_00603870 (main-menu-anim RE): the animated
        // buttons loop from their first frame on the 66 ms clock and show
        // their last id only while held; A0 tooltip/221 shows Load 11243,
        // Exit 11197, Empire 11002 and Alliance 11032 at rest.
        let state = MainMenuState::default();
        let at = |control, pressed, now| texture_for(control, &state, pressed, now);
        assert_eq!(at(MainMenuControl::Easy, false, 0.0), 11273);
        assert_eq!(at(MainMenuControl::Intermediate, false, 0.0), 11091);
        assert_eq!(at(MainMenuControl::Intermediate, true, 0.0), 11275);
        assert_eq!(at(MainMenuControl::Expert, false, 0.7), 11131);
        assert_eq!(at(MainMenuControl::Empire, false, 0.0), 11001);
        assert_eq!(at(MainMenuControl::Empire, true, 0.0), 10009);
        assert_eq!(at(MainMenuControl::Alliance, false, 0.07), 11032);
        assert_eq!(at(MainMenuControl::Alliance, true, 0.0), 10007);
        // 15 frames loop in 15 ticks; 30 frames in 30.
        assert_eq!(at(MainMenuControl::LoadOptions, false, 0.066 * 16.5), 11242);
        assert_eq!(at(MainMenuControl::Quit, false, 0.066 * 31.5), 11182);
        assert_eq!(at(MainMenuControl::Quit, true, 1.0), 10011);
        assert_eq!(at(MainMenuControl::Multiplayer, false, 0.066 * 29.5), 11180);
        assert_eq!(at(MainMenuControl::Credits, false, 1.0), 11271);
        assert_eq!(at(MainMenuControl::GameType, true, 0.0), 10159);
        assert_eq!(at(MainMenuControl::GalaxyLever, false, 0.0), 10003);
        assert_eq!(at(MainMenuControl::SmallGalaxy, false, 0.0), 10019);
        assert_eq!(at(MainMenuControl::MediumGalaxy, false, 0.0), 10018);
        assert_eq!(at(MainMenuControl::LargeGalaxy, false, 0.0), 10017);
        let huge = MainMenuState {
            galaxy_size: GalaxySize::Huge,
            ..MainMenuState::default()
        };
        assert_eq!(
            texture_for(MainMenuControl::GalaxyLever, &huge, false, 0.0),
            10001
        );
        assert_eq!(game_type_label(false), "Standard Game");
        assert_eq!(game_type_label(true), "Headquarters Victory");
    }

    #[test]
    fn keyboard_focus_wraps_through_every_original_control() {
        assert_eq!(adjacent_control(None, false), MainMenuControl::Easy);
        assert_eq!(
            adjacent_control(Some(MainMenuControl::Easy), true),
            MainMenuControl::KeepMessages
        );
        assert_eq!(
            adjacent_control(Some(MainMenuControl::Quit), false),
            MainMenuControl::MusicToggle
        );
        assert_eq!(
            adjacent_control(Some(MainMenuControl::MusicToggle), false),
            MainMenuControl::FleetRegistry
        );
        assert_eq!(
            adjacent_control(Some(MainMenuControl::FleetRegistry), false),
            MainMenuControl::KeepMessages
        );
        assert_eq!(
            adjacent_control(Some(MainMenuControl::KeepMessages), false),
            MainMenuControl::Easy
        );
        assert_eq!(
            adjacent_control(Some(MainMenuControl::Credits), false),
            MainMenuControl::Multiplayer
        );
    }

    #[test]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Rendering uses floating pixel coordinates and fixed-width resource IDs; retain existing rounding and narrowing."
    )]
    fn semantic_indices_cover_original_controls_and_the_extensions() {
        // Source: COMMON.DLL 14 original bitmap controls (agent_docs/main-menu-parity.md).
        assert_eq!(ORIGINAL_CONTROL_COUNT, 14);
        assert_eq!(CONTROL_RECTS.len(), ORIGINAL_CONTROL_COUNT + 3);
        for (index, (control, _)) in CONTROL_RECTS.iter().enumerate() {
            assert_eq!(control.index(), index);
            assert_eq!(MainMenuControl::from_index(index as u32), Some(*control));
            assert!(!control.label().is_empty());
        }
        assert_eq!(
            CONTROL_RECTS[ORIGINAL_CONTROL_COUNT].0,
            MainMenuControl::MusicToggle
        );
        assert_eq!(
            CONTROL_RECTS[ORIGINAL_CONTROL_COUNT + 1].0,
            MainMenuControl::FleetRegistry
        );
        assert_eq!(
            CONTROL_RECTS[ORIGINAL_CONTROL_COUNT + 2].0,
            MainMenuControl::KeepMessages
        );
        assert_eq!(MainMenuControl::from_index(17), None);
        // web/index.html names data-menu-index 15 and 16 the same.
        assert_eq!(MainMenuControl::FleetRegistry.label(), "Fleet registry");
        assert_eq!(MainMenuControl::KeepMessages.label(), "Keep messages");
    }

    #[test]
    fn semantic_activation_uses_original_state_and_sound_path() {
        let mut state = MainMenuState::default();
        state.set_semantic_focus(Some(MainMenuControl::Expert));
        assert_eq!(state.semantic_focus(), Some(MainMenuControl::Expert));
        assert_eq!(state.activate_control(MainMenuControl::Expert), None);
        assert_eq!(state.difficulty, Difficulty::Hard);
        assert_eq!(state.take_sfx(), Some(SfxKind::MenuSelect));

        assert_eq!(
            state.activate_control(MainMenuControl::LoadOptions),
            Some(MainMenuAction::LoadGame)
        );
        assert_eq!(state.take_sfx(), Some(SfxKind::MenuSelect));
        state.set_semantic_focus(None);
        assert_eq!(state.semantic_focus(), None);

        assert_eq!(
            state.activate_control(MainMenuControl::MusicToggle),
            Some(MainMenuAction::ToggleMusic)
        );
        assert_eq!(state.take_sfx(), Some(SfxKind::MenuSelect));
    }

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "These regression checks require exact copied values, endpoints, and pixel coordinates."
    )]
    fn music_extension_occupies_only_its_top_right_region() {
        let canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 480.0));
        assert_eq!(MUSIC_TOGGLE_RECT.width, 30.0);
        assert_eq!(MUSIC_TOGGLE_RECT.height, 22.0);
        assert_eq!(
            hit_test(canvas, Pos2::new(609.0, 25.0)),
            Some(MainMenuControl::MusicToggle)
        );
        assert_eq!(hit_test(canvas, Pos2::new(593.9, 25.0)), None);
        assert_eq!(hit_test(canvas, Pos2::new(624.1, 25.0)), None);
        assert_eq!(hit_test(canvas, Pos2::new(609.0, 9.9)), None);
        assert_eq!(hit_test(canvas, Pos2::new(609.0, 32.1)), None);

        for (_, original) in &CONTROL_RECTS[..ORIGINAL_CONTROL_COUNT] {
            let separated = MUSIC_TOGGLE_RECT.x + MUSIC_TOGGLE_RECT.width < original.x
                || original.x + original.width < MUSIC_TOGGLE_RECT.x
                || MUSIC_TOGGLE_RECT.y + MUSIC_TOGGLE_RECT.height < original.y
                || original.y + original.height < MUSIC_TOGGLE_RECT.y;
            assert!(separated, "music extension overlaps an original control");
        }

        let scaled = control_rect(
            Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 960.0)),
            MUSIC_TOGGLE_RECT,
        );
        assert_eq!(scaled.width(), 60.0);
        assert_eq!(scaled.height(), 44.0);

        let narrow = control_rect(
            Rect::from_min_size(Pos2::ZERO, Vec2::new(320.0, 240.0)),
            MUSIC_TOGGLE_RECT,
        );
        assert_eq!(narrow.width(), 15.0);
        assert_eq!(narrow.height(), 11.0);
    }

    #[test]
    fn the_keep_messages_chip_sits_left_of_the_registry_and_toggles_its_option() {
        let canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 480.0));
        assert_eq!(
            hit_test(canvas, Pos2::new(537.0, 21.0)),
            Some(MainMenuControl::KeepMessages)
        );
        assert_eq!(hit_test(canvas, Pos2::new(521.9, 21.0)), None);
        assert_eq!(hit_test(canvas, Pos2::new(555.0, 21.0)), None);
        for (_, original) in &CONTROL_RECTS[..ORIGINAL_CONTROL_COUNT] {
            let r = KEEP_MESSAGES_RECT;
            assert!(
                r.x + r.width < original.x
                    || original.x + original.width < r.x
                    || r.y + r.height < original.y
                    || original.y + original.height < r.y,
                "keep messages chip overlaps an original control"
            );
        }
        let mut state = MainMenuState::default();
        assert!(!state.keep_messages);
        assert_eq!(
            state.activate_control(MainMenuControl::KeepMessages),
            Some(MainMenuAction::KeepMessages(true))
        );
        assert!(state.rebuilt().keep_messages);
        assert_eq!(
            state.activate_control(MainMenuControl::KeepMessages),
            Some(MainMenuAction::KeepMessages(false))
        );
    }

    #[test]
    fn the_registry_chip_sits_left_of_the_music_toggle_clear_of_every_control() {
        let canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 480.0));
        assert_eq!(
            hit_test(canvas, Pos2::new(573.0, 21.0)),
            Some(MainMenuControl::FleetRegistry)
        );
        assert_eq!(hit_test(canvas, Pos2::new(557.9, 21.0)), None);
        assert_eq!(hit_test(canvas, Pos2::new(591.0, 21.0)), None);
        for (control, other) in &CONTROL_RECTS[..=ORIGINAL_CONTROL_COUNT] {
            let chip = FLEET_REGISTRY_RECT;
            let separated = chip.x + chip.width < other.x
                || other.x + other.width < chip.x
                || chip.y + chip.height < other.y
                || other.y + other.height < chip.y;
            assert!(separated, "the registry chip overlaps {control:?}");
        }
    }

    #[test]
    fn the_registry_chip_opens_the_registry_which_holds_the_cockpit_still() {
        let mut state = MainMenuState::default();
        assert_eq!(state.fleet_naming, FleetNaming::Original);
        assert!(!state.registry_open());
        assert_eq!(state.activate_control(MainMenuControl::FleetRegistry), None);
        assert!(state.registry_open());
        assert_eq!(state.take_sfx(), Some(SfxKind::MenuSelect));
        assert_eq!(state.activate_control(MainMenuControl::Empire), None);
        assert_eq!(state.activate_control(MainMenuControl::Expert), None);
        assert_eq!(state.difficulty, Difficulty::Easy);
        assert_eq!(state.take_sfx(), None);
    }

    /// Run the cockpit at 640x480, a frame per event list; returns the
    /// actions the frames produced.
    fn run_menu(state: &mut MainMenuState, frames: Vec<Vec<egui::Event>>) -> Vec<MainMenuAction> {
        let ctx = egui::Context::default();
        crate::theme::load_fonts(&ctx);
        let mut cache = BmpCache::new();
        let mut actions = Vec::new();
        for events in [vec![], vec![]].into_iter().chain(frames) {
            let input = egui::RawInput {
                screen_rect: Some(viewport(640.0, 480.0)),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                actions.extend(draw_main_menu(ctx, &mut cache, state, true));
            });
        }
        actions
    }

    fn click_at(x: f32, y: f32) -> Vec<Vec<egui::Event>> {
        let pos = Pos2::new(x, y);
        let press = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        vec![
            vec![egui::Event::PointerMoved(pos)],
            vec![press(true)],
            vec![press(false)],
        ]
    }

    #[test]
    fn the_open_registry_holds_the_cockpit_until_escape_closes_it() {
        let mut state = MainMenuState::default();
        let empire = (184.0, 335.0);
        assert!(run_menu(&mut state, click_at(573.0, 21.0)).is_empty());
        assert!(state.registry_open());
        assert!(run_menu(&mut state, click_at(empire.0, empire.1)).is_empty());
        assert!(state.registry_open());
        let arrow = egui::Event::Key {
            key: egui::Key::ArrowRight,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::default(),
        };
        run_menu(&mut state, vec![vec![arrow]]);
        assert_eq!(state.keyboard_focus, None);

        let escape = egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::default(),
        };
        assert!(run_menu(&mut state, vec![vec![escape]]).is_empty());
        assert!(!state.registry_open());
        assert_eq!(state.take_sfx(), Some(SfxKind::MenuSelect));
        let started = run_menu(&mut state, click_at(empire.0, empire.1));
        assert!(matches!(
            started.as_slice(),
            [MainMenuAction::StartGame { .. }]
        ));
    }

    #[test]
    fn quit_asks_first_and_yes_quits() {
        // FUN_00414330: FUN_00401110(0x470, 0, 0x1202), A0 main-menu-quit/q0:
        // the main menu's Quit asks "Are you sure you want to quit?" over the
        // cockpit; Yes (or Enter) quits, No (or Escape) keeps the menu, and
        // the cockpit takes no click meanwhile.
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::default(),
        };
        let quit = (567.0, 425.0);
        let empire = (184.0, 335.0);
        let mut state = MainMenuState::default();
        assert!(run_menu(&mut state, click_at(quit.0, quit.1)).is_empty());
        assert!(state.quit_question_open());
        assert!(run_menu(&mut state, click_at(empire.0, empire.1)).is_empty());
        assert!(state.quit_question_open());
        assert!(run_menu(&mut state, vec![vec![key(egui::Key::Escape)]]).is_empty());
        assert!(!state.quit_question_open());
        run_menu(&mut state, click_at(quit.0, quit.1));
        assert_eq!(
            run_menu(&mut state, vec![vec![key(egui::Key::Enter)]]),
            [MainMenuAction::Quit]
        );
        assert!(!state.quit_question_open());
    }

    #[test]
    fn sound_assignments_match_common_dll_constructor() {
        // Source: COMMON.DLL control constructor (agent_docs/main-menu-parity.md).
        assert_eq!(
            sfx_for(MainMenuControl::GalaxyLever),
            SfxKind::MenuGalaxySize
        );
        assert_eq!(
            sfx_for(MainMenuControl::SmallGalaxy),
            SfxKind::MenuGalaxySize
        );
        assert_eq!(
            sfx_for(MainMenuControl::Multiplayer),
            SfxKind::MenuLoadOptions
        );
        assert_eq!(sfx_for(MainMenuControl::Quit), SfxKind::MenuQuit);
        assert_eq!(sfx_for(MainMenuControl::Credits), SfxKind::MenuSelect);
        assert_eq!(sfx_for(MainMenuControl::Alliance), SfxKind::MenuSelect);
    }

    #[test]
    fn the_galaxy_lever_swings_to_huge_and_back() {
        // Class_0066dfc8_vt24 (+0x134 position, +0x138 direction); A0
        // main-menu-states 01..04: Standard, Large, Huge, Large.
        let mut state = MainMenuState::default();
        let mut sizes = Vec::new();
        for _ in 0..6 {
            activate(MainMenuControl::GalaxyLever, &mut state);
            sizes.push(state.galaxy_size);
        }
        assert_eq!(
            sizes,
            [
                GalaxySize::Large,
                GalaxySize::Huge,
                GalaxySize::Large,
                GalaxySize::Standard,
                GalaxySize::Large,
                GalaxySize::Huge,
            ]
        );
    }
}
