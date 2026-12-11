//! Original Game Speed control: the day readout and its right-click menu.
//!
//! The command center has no speed buttons. `FUN_00422ce0` builds a numeric
//! day readout in the top strip, and a right-button release inside its
//! rectangle calls `FUN_0042d190`. That routine opens a five-item Game Menu
//! Window (`FUN_00442590` / `FUN_00442860`) whose records are STRATEGY
//! `RT_RCDATA` 0x20..0x24 (Alliance) or 0x25..0x29 (Empire). A selection
//! reaches `FUN_00486fb0`, which pauses or calls `FUN_00487eb0` with the speed.
//!
//! Pause does not change the speed. `FUN_0041d2f0` sets a stop at the next
//! day and `FUN_00415e60` opens the REBDLOG "Resume Game Play?" alert; only
//! that alert's checkmark or Enter (`FUN_004011a0`) lifts the stop, and play
//! continues at whatever speed is selected.
//!
//! Recovery notes: `docs/qa/2026-09-10-interface-parity-audit/evidence/2026-09-24-game-speed-recovery.md`.

use egui_macroquad::egui;
use rebellion_core::tick::{GameClock, GameSpeed};

use crate::bmp_cache::{BmpCache, DllSource};
use crate::cockpit::{
    gid_popup_frame, logical_rect_to_screen, CockpitFaction, CockpitLayout, CockpitViewport,
    STRATEGIC_LOGICAL_HEIGHT, STRATEGIC_LOGICAL_WIDTH,
};
use crate::game_menu::{
    draw_game_menu, faction_text_color, GameMenuEntry, GameMenuPlacement, GameMenuResponse,
};

/// The day readout's font (`FUN_00601c60(10)` in `FUN_00422ce0`).
const DAY_FONT: u16 = 10;
/// The text object's width, `0x3c` (`FUN_00422ce0`: `param_1[0x38]`).
const DAY_TEXT_WIDTH: f32 = 60.0;

/// One record of the original speed menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameSpeedMenuItem {
    /// STRATEGY `RT_RCDATA` record ID and `FUN_00486fb0` command.
    pub item_id: u16,
    pub speed: GameSpeed,
    /// TEXTSTRA string named by record word 5.
    pub label_string_id: u16,
    pub label: &'static str,
    /// 16x10 STRATEGY icon named by record words 7 and 8.
    pub icon_resource: u32,
}

const fn item(
    item_id: u16,
    speed: GameSpeed,
    label_string_id: u16,
    label: &'static str,
    icon_resource: u32,
) -> GameSpeedMenuItem {
    GameSpeedMenuItem {
        item_id,
        speed,
        label_string_id,
        label,
        icon_resource,
    }
}

const ALLIANCE_ITEMS: [GameSpeedMenuItem; 5] = [
    item(0x20, GameSpeed::Paused, 34304, "Pause", 11580),
    item(0x21, GameSpeed::VerySlow, 34305, "Very Slow", 11581),
    item(0x22, GameSpeed::Slow, 34306, "Slow", 11582),
    item(0x23, GameSpeed::Medium, 34307, "Medium", 11583),
    item(0x24, GameSpeed::Fast, 34308, "Fast", 11588),
];

const EMPIRE_ITEMS: [GameSpeedMenuItem; 5] = [
    item(0x25, GameSpeed::Paused, 34304, "Pause", 11584),
    item(0x26, GameSpeed::VerySlow, 34305, "Very Slow", 11585),
    item(0x27, GameSpeed::Slow, 34306, "Slow", 11586),
    item(0x28, GameSpeed::Medium, 34307, "Medium", 11587),
    item(0x29, GameSpeed::Fast, 34308, "Fast", 11589),
];

/// Speed menu records in original order for a faction.
#[must_use]
pub fn game_speed_menu_items(faction: CockpitFaction) -> &'static [GameSpeedMenuItem; 5] {
    match faction {
        CockpitFaction::Alliance => &ALLIANCE_ITEMS,
        CockpitFaction::Empire => &EMPIRE_ITEMS,
    }
}

/// The black field the day number sits in, in 640x480 canvas pixels.
///
/// Measured from the STRATEGY 900 and 901 shell art: the wider left box of the
/// readout. Pravus frame 0157 shows the original day digit centred in this
/// box (glyph centre x ~136 against the box centre 133.75), not across the
/// whole right-click rectangle.
#[must_use]
pub const fn day_field_rect(faction: CockpitFaction) -> CockpitViewport {
    match faction {
        CockpitFaction::Alliance => CockpitViewport {
            x: 102.4,
            y: 18.3,
            width: 62.7,
            height: 11.8,
        },
        CockpitFaction::Empire => CockpitViewport {
            x: 500.8,
            y: 17.7,
            width: 59.3,
            height: 10.7,
        },
    }
}

/// Right-click rectangle of the day readout in the 640x480 canvas.
///
/// `FUN_00422ce0` builds `(103,21)-(185,33)` for the Alliance and
/// `(499,19)-(580,31)` for the Empire; right and bottom are exclusive.
#[must_use]
pub const fn day_readout_rect(faction: CockpitFaction) -> CockpitViewport {
    match faction {
        CockpitFaction::Alliance => CockpitViewport {
            x: 103.0,
            y: 21.0,
            width: 82.0,
            height: 12.0,
        },
        CockpitFaction::Empire => CockpitViewport {
            x: 499.0,
            y: 19.0,
            width: 81.0,
            height: 12.0,
        },
    }
}

/// Text anchor `FUN_00601b30` assigns to the day readout.
#[must_use]
pub const fn day_text_origin(faction: CockpitFaction) -> (f32, f32) {
    match faction {
        CockpitFaction::Alliance => (104.0, 18.0),
        CockpitFaction::Empire => (500.0, 18.0),
    }
}

/// Speed menu state owned by the command center.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GameSpeedUiState {
    /// Logical cursor position of the right-click that opened the menu.
    pub menu_anchor: Option<(f32, f32)>,
}

/// Apply a Game Speed choice from the menu, keys, or palette.
///
/// Pause sets the clock's stop day, which opens the alert. Pausing again
/// while paused does nothing, as the Alt+P guard in `FUN_00422ce0` does;
/// otherwise the stop would move to the day after the held one. A running
/// speed only changes the rate, even while paused, because `FUN_00487eb0`
/// does not lift the stop.
pub fn choose_game_speed(clock: &mut GameClock, requested: GameSpeed) {
    match requested {
        GameSpeed::Paused if clock.pause_requested() => {}
        GameSpeed::Paused => {
            clock.pause();
        }
        running => clock.set_speed(running),
    }
}

/// Hold or release the speed for the Message Index's Advice category, as
/// `FUN_00487ff0` does: showing it saves the speed once and drops to Very
/// Slow, and hiding it restores a saved speed. A second show while one is
/// saved, or a hide with none saved, changes nothing.
///
/// `FUN_00487eb0` sets only the rate (`+0x54`, 1..4), never the pause,
/// which `FUN_0041d2f0` keeps apart; a pending pause stays. port: a clock
/// at [`GameSpeed::Paused`] has no rate to save, so a show leaves it
/// paused (`FUN_00487ff0` saves nothing for a `+0x54` of 0).
pub fn hold_speed_for_advice(clock: &mut GameClock, saved: &mut Option<GameSpeed>, shown: bool) {
    match (*saved, shown) {
        (Some(speed), false) => {
            clock.set_speed(speed);
            *saved = None;
        }
        (None, true) if clock.speed != GameSpeed::Paused => {
            *saved = Some(clock.speed);
            clock.set_speed(GameSpeed::VerySlow);
        }
        _ => {}
    }
}

/// The speed an Alt+NumPad step selects, or `None` while paused, when
/// `FUN_00422ce0` ignores the keys.
#[must_use]
pub fn stepped_game_speed(clock: &GameClock, faster: bool) -> Option<GameSpeed> {
    if clock.pause_requested() || clock.speed == GameSpeed::Paused {
        return None;
    }
    Some(if faster {
        clock.speed.faster()
    } else {
        clock.speed.slower()
    })
}

/// REBDLOG one-button alert background, 412x176 (`FUN_00417020`).
const ALERT_BACKGROUND: u32 = 0x297e;
/// Checkmark button: normal and pressed (`FUN_00417150`).
const ALERT_RESUME_NORMAL: u32 = 0x2981;
const ALERT_RESUME_PRESSED: u32 = 0x2980;
const ALERT_WIDTH: f32 = 412.0;
const ALERT_HEIGHT: f32 = 176.0;
/// Message rectangle `(43,25)-(368,112)` read from `0x00658920`.
const ALERT_TEXT_RECT: CockpitViewport = CockpitViewport {
    x: 43.0,
    y: 25.0,
    width: 325.0,
    height: 87.0,
};
/// Checkmark button at `(176,134)`, sized by its 57x28 bitmap.
const ALERT_BUTTON_RECT: CockpitViewport = CockpitViewport {
    x: 176.0,
    y: 134.0,
    width: 57.0,
    height: 28.0,
};
const SPEED_MENU_ID: &str = "original_game_speed_menu";
/// Text color `0x2f0fbff`.
const ALERT_TEXT_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 251, 240);
/// REBDLOG string 4611.
pub const RESUME_GAME_PLAY: &str = "Resume Game Play?";

/// Alert origin in the 640x480 canvas. `FUN_005ffeb0` centers the window in
/// its owner with integer division.
#[must_use]
pub const fn pause_alert_origin() -> (f32, f32) {
    (
        (STRATEGIC_LOGICAL_WIDTH as i32 / 2 - ALERT_WIDTH as i32 / 2) as f32,
        (STRATEGIC_LOGICAL_HEIGHT as i32 / 2 - ALERT_HEIGHT as i32 / 2) as f32,
    )
}

/// Whether a screen point lies on the open pause alert. The alert is a child
/// window, so the galaxy map beneath it must not receive the click.
#[must_use]
pub fn pause_alert_contains_screen_point(
    clock: &GameClock,
    layout: CockpitLayout,
    point: (f32, f32),
) -> bool {
    if !clock.pause_requested() {
        return false;
    }
    let (x, y) = pause_alert_origin();
    let left = layout.canvas.x + x * layout.scale;
    let top = layout.canvas.y + y * layout.scale;
    point.0 >= left
        && point.0 < left + ALERT_WIDTH * layout.scale
        && point.1 >= top
        && point.1 < top + ALERT_HEIGHT * layout.scale
}

/// Draw the "Resume Game Play?" alert while a pause is pending or holding.
///
/// Returns true when the checkmark is clicked or Enter is pressed; the caller
/// then resumes the clock. The command center takes no input meanwhile (A0
/// speed2/pause-modal-*: no sector window closes, no rail opens the index,
/// no speed menu opens); the caller holds it.
pub fn draw_pause_alert(
    ctx: &egui::Context,
    clock: &GameClock,
    cache: &mut BmpCache,
    layout: CockpitLayout,
    input_enabled: bool,
) -> bool {
    if !clock.pause_requested() || layout.scale <= 0.0 {
        return false;
    }
    let scale = layout.scale;
    let (x, y) = pause_alert_origin();
    let origin = egui::pos2(layout.canvas.x + x * scale, layout.canvas.y + y * scale);
    let local = |viewport: CockpitViewport| {
        egui::Rect::from_min_size(
            origin + egui::vec2(viewport.x * scale, viewport.y * scale),
            egui::vec2(viewport.width * scale, viewport.height * scale),
        )
    };
    let full_uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));

    // The held command center: a layer over every window that takes the
    // pointer, under the alert.
    egui::Area::new(egui::Id::new("original_pause_alert_hold"))
        .order(egui::Order::Foreground)
        .fade_in(false)
        .fixed_pos(egui::Pos2::ZERO)
        .show(ctx, |ui| {
            let screen = ctx.screen_rect();
            ui.allocate_exact_size(screen.size(), egui::Sense::hover());
            let _ = ui.interact(screen, ui.id().with("hold"), egui::Sense::click_and_drag());
        });

    let clicked = egui::Area::new(egui::Id::new("original_pause_alert"))
        .order(egui::Order::Tooltip)
        .fade_in(false)
        .fixed_pos(origin)
        .show(ctx, |ui| {
            if !input_enabled {
                ui.disable();
            }
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ALERT_WIDTH * scale, ALERT_HEIGHT * scale),
                egui::Sense::hover(),
            );
            match cache.get(ctx, DllSource::Rebdlog, ALERT_BACKGROUND) {
                Some(texture) => {
                    ui.painter()
                        .image(texture.id(), rect, full_uv, egui::Color32::WHITE);
                }
                None => {
                    ui.painter().rect_filled(rect, 0.0, gid_popup_frame().fill);
                }
            }
            // Class_00658950_vt3c: the one string centred on a line of the
            // 16-pixel cell, DT_VCENTER in whole pixels.
            crate::theme::paint_gdi_text(
                ui.painter(),
                local(ALERT_TEXT_RECT),
                scale,
                5,
                RESUME_GAME_PLAY,
                ALERT_TEXT_COLOR,
                (
                    crate::theme::GdiAlign::Center,
                    crate::theme::GdiVAlign::VCenter,
                ),
            );
            let button = local(ALERT_BUTTON_RECT);
            let response = ui.interact(
                button,
                ui.id().with("pause_alert_resume"),
                egui::Sense::click(),
            );
            // FUN_00415e60: the button's label, REBDLOG 0x190d "Resume", is
            // also its tip (FUN_00417020; A0 tooltip/321).
            crate::win_tooltip::response_tool_module(
                &response,
                button,
                crate::win_tooltip::StringModule::Dialog,
                0x190d,
            );
            let resource = if response.is_pointer_button_down_on() {
                ALERT_RESUME_PRESSED
            } else {
                ALERT_RESUME_NORMAL
            };
            if let Some(texture) = cache.get(ctx, DllSource::Rebdlog, resource) {
                ui.painter()
                    .image(texture.id(), button, full_uv, egui::Color32::WHITE);
            }
            response.clicked()
        })
        .inner;

    // A focused text field, such as the command palette's, owns Enter.
    let enter = input_enabled
        && !ctx.wants_keyboard_input()
        && ctx.input(|input| input.key_pressed(egui::Key::Enter));
    clicked || enter
}

/// Paint the day readout transparent, bold and in the faction text color,
/// centred in its black field.
///
/// The field stays empty on day 0. `FUN_00422ce0` creates the day text object
/// without text, and squakenet frames 0119-0149 and 0712-0732 and pravus
/// frame 0121, all taken on the opening day, show it blank while the resource
/// monitors already read; pravus frames from 0157 on show a number.
pub fn draw_day_readout(
    ctx: &egui::Context,
    layout: CockpitLayout,
    faction: CockpitFaction,
    day: u64,
) {
    if day == 0 {
        return;
    }
    // FUN_00422ce0: the text object's corner (FUN_00601b30), its width
    // 0x3c (+0xe0), format 1 (DT_CENTER, +0x10) and font 10 (FUN_00601c60):
    // DrawTextA centres the number in 60 pixels from the corner's top.
    // A0 speed2/05: "166" at (125..141, 21..28), centred on x 134.
    let (x, y) = day_text_origin(faction);
    let (ascent, descent) = crate::theme::original_font_metrics(DAY_FONT);
    let rect = egui::Rect::from_min_size(
        egui::pos2(
            layout.canvas.x + x * layout.scale,
            layout.canvas.y + y * layout.scale,
        ),
        egui::vec2(
            DAY_TEXT_WIDTH * layout.scale,
            (ascent + descent) * layout.scale,
        ),
    );
    crate::theme::paint_gdi_text(
        &ctx.layer_painter(egui::LayerId::background()),
        rect,
        layout.scale,
        DAY_FONT,
        &day.to_string(),
        faction_text_color(faction),
        (crate::theme::GdiAlign::Center, crate::theme::GdiVAlign::Top),
    );
}

/// The time bar's speed index (`FUN_0042d230`'s `+0x114`): 0 paused, then
/// Very Slow 1 to Fast 4.
///
/// port: a held or pending pause shows 0, though the clock keeps its speed.
/// Alt+P (`FUN_00422ce0` command `0xbbc`) acts only while the field is not 0,
/// which suggests the original zeroes it while paused (inference).
#[must_use]
pub const fn time_bar_index(clock: &GameClock) -> u8 {
    if clock.pause_requested() {
        return 0;
    }
    match clock.speed {
        GameSpeed::Paused => 0,
        GameSpeed::VerySlow => 1,
        GameSpeed::Slow => 2,
        GameSpeed::Medium => 3,
        GameSpeed::Fast => 4,
    }
}

/// The time bar's STRATEGY bitmap for a speed index (`FUN_0042d230`):
/// Alliance `0x2d3c + index` and `0x2d44` at Fast, Empire four later and
/// `0x2d45`. Each is 16 by 10, three bars lit by speed.
#[must_use]
pub const fn time_bar_resource(faction: CockpitFaction, index: u8) -> Option<u32> {
    let empire = matches!(faction, CockpitFaction::Empire);
    match index {
        0..=3 => Some(0x2d3c + index as u32 + if empire { 4 } else { 0 }),
        4 => Some(if empire { 0x2d45 } else { 0x2d44 }),
        _ => None,
    }
}

/// The time bar's canvas origin (`FUN_0042d230`: `SetRect` from x `0xa7` or
/// `0x231`, y `0x14`), just right of the day readout's field.
#[must_use]
pub const fn time_bar_origin(faction: CockpitFaction) -> (f32, f32) {
    match faction {
        CockpitFaction::Alliance => (167.0, 20.0),
        CockpitFaction::Empire => (561.0, 20.0),
    }
}

/// The time bar's bitmap for `clock`, or `None` while the box is blank.
///
/// Like the day number, it is blank on day 0: squakenet frames 0119-0149
/// and 0712-0732 and pravus 0121 show the box empty on the opening day, and
/// pravus frames from 0157 on show the bar.
#[must_use]
pub const fn time_bar_shown(faction: CockpitFaction, clock: &GameClock) -> Option<u32> {
    if clock.tick == 0 {
        return None;
    }
    time_bar_resource(faction, time_bar_index(clock))
}

/// Paint the time bar beside the day readout.
pub fn draw_time_bar(
    ctx: &egui::Context,
    cache: &mut BmpCache,
    layout: CockpitLayout,
    faction: CockpitFaction,
    clock: &GameClock,
) {
    let Some(resource) = time_bar_shown(faction, clock) else {
        return;
    };
    let Some(texture) = cache.get(ctx, DllSource::Strategy, resource) else {
        return;
    };
    let (x, y) = time_bar_origin(faction);
    let size = texture.size_vec2();
    let rect = egui::Rect::from_min_size(
        egui::pos2(
            layout.canvas.x + x * layout.scale,
            layout.canvas.y + y * layout.scale,
        ),
        size * layout.scale,
    );
    ctx.layer_painter(egui::LayerId::background()).image(
        texture.id(),
        rect,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
}

/// Open the menu on a right-button release inside the day readout.
///
/// Returns true when the menu opened this frame.
pub fn open_game_speed_menu_on_right_click(
    ctx: &egui::Context,
    ui_state: &mut GameSpeedUiState,
    layout: CockpitLayout,
    faction: CockpitFaction,
) -> bool {
    if layout.scale <= 0.0 || ctx.is_pointer_over_area() {
        return false;
    }
    let (released, pointer) = ctx.input(|input| {
        (
            input
                .pointer
                .button_released(egui::PointerButton::Secondary),
            input.pointer.interact_pos(),
        )
    });
    let Some(pointer) = pointer.filter(|_| released) else {
        return false;
    };
    // The rectangle's right and bottom edges are exclusive, as Win32's
    // `PtInRect` treats them; egui's `Rect::contains` includes them.
    let hit = logical_rect_to_screen(layout, day_readout_rect(faction));
    if !(hit.x_range().min..hit.x_range().max).contains(&pointer.x)
        || !(hit.y_range().min..hit.y_range().max).contains(&pointer.y)
    {
        return false;
    }
    ui_state.menu_anchor = Some((
        (pointer.x - layout.canvas.x) / layout.scale,
        (pointer.y - layout.canvas.y) / layout.scale,
    ));
    true
}

/// Where the open speed menu lies on screen.
#[must_use]
pub fn game_speed_menu_rect(ctx: &egui::Context) -> Option<egui::Rect> {
    ctx.memory(|memory| memory.area_rect(egui::Id::new(SPEED_MENU_ID)))
}

/// Draw the open speed menu and return the chosen speed.
///
/// A choice, an outside press, or Escape closes the menu.
pub fn draw_game_speed_menu(
    ctx: &egui::Context,
    ui_state: &mut GameSpeedUiState,
    cache: &mut BmpCache,
    layout: CockpitLayout,
    faction: CockpitFaction,
    input_enabled: bool,
) -> Option<GameSpeed> {
    let anchor = ui_state.menu_anchor?;
    let items = game_speed_menu_items(faction);
    // FUN_0042d190 adds every row with flags 0, which FUN_00442590 makes
    // enabled (only flag 4 disables): no speed row is ever greyed.
    let entries = items.map(|item| GameMenuEntry {
        label: item.label,
        icon: Some(item.icon_resource),
        enabled: true,
        submenu: false,
        check: false,
    });
    match draw_game_menu(
        ctx,
        egui::Id::new(SPEED_MENU_ID),
        cache,
        layout,
        faction,
        GameMenuPlacement::in_frame(anchor),
        &entries,
        input_enabled,
    ) {
        GameMenuResponse::Open | GameMenuResponse::ChosenChild(_) => None,
        GameMenuResponse::Dismissed => {
            ui_state.menu_anchor = None;
            None
        }
        GameMenuResponse::Chosen(index) => {
            ui_state.menu_anchor = None;
            Some(items[index].speed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_records_match_strategy_rcdata() {
        // Source: STRATEGY.DLL RCDATA records via FUN_0042d190 (ghidra/notes/FUN_0042d190.c).
        let alliance = game_speed_menu_items(CockpitFaction::Alliance);
        let empire = game_speed_menu_items(CockpitFaction::Empire);
        assert_eq!(
            alliance.map(|item| item.item_id),
            [0x20, 0x21, 0x22, 0x23, 0x24]
        );
        assert_eq!(
            empire.map(|item| item.item_id),
            [0x25, 0x26, 0x27, 0x28, 0x29]
        );
        assert_eq!(
            alliance.map(|item| item.icon_resource),
            [11580, 11581, 11582, 11583, 11588]
        );
        assert_eq!(
            empire.map(|item| item.icon_resource),
            [11584, 11585, 11586, 11587, 11589]
        );
        for items in [alliance, empire] {
            assert_eq!(items.map(|item| item.speed), GameSpeed::ALL);
            assert_eq!(
                items.map(|item| item.label_string_id),
                [0x8600, 0x8601, 0x8602, 0x8603, 0x8604]
            );
            assert_eq!(
                items.map(|item| item.label),
                ["Pause", "Very Slow", "Slow", "Medium", "Fast"]
            );
        }
    }

    #[test]
    fn day_readout_uses_recovered_rectangles_and_anchors() {
        // Source: FUN_00422ce0 day readout rects and FUN_00601b30 text anchor (ghidra/notes/).
        let alliance = day_readout_rect(CockpitFaction::Alliance);
        assert_eq!(
            (alliance.x, alliance.y, alliance.right(), alliance.bottom()),
            (103.0, 21.0, 185.0, 33.0)
        );
        let empire = day_readout_rect(CockpitFaction::Empire);
        assert_eq!(
            (empire.x, empire.y, empire.right(), empire.bottom()),
            (499.0, 19.0, 580.0, 31.0)
        );
        assert_eq!(day_text_origin(CockpitFaction::Alliance), (104.0, 18.0));
        assert_eq!(day_text_origin(CockpitFaction::Empire), (500.0, 18.0));
        assert_eq!(
            faction_text_color(CockpitFaction::Alliance),
            egui::Color32::from_rgb(255, 0, 0)
        );
        assert_eq!(
            faction_text_color(CockpitFaction::Empire),
            egui::Color32::from_rgb(0, 255, 0)
        );
    }

    fn running(speed: GameSpeed) -> GameClock {
        let mut clock = GameClock::new();
        clock.set_speed(speed);
        clock
    }

    #[test]
    fn advice_drops_to_very_slow_once_and_hiding_it_restores_the_speed() {
        // FUN_00487ff0: +0x58 saves +0x54 only when empty, then speed 1;
        // a hide restores +0x58 and clears it.
        let mut clock = running(GameSpeed::Fast);
        let mut saved = None;
        hold_speed_for_advice(&mut clock, &mut saved, true);
        assert_eq!(clock.speed, GameSpeed::VerySlow);
        clock.set_speed(GameSpeed::Medium);
        hold_speed_for_advice(&mut clock, &mut saved, true);
        assert_eq!(
            clock.speed,
            GameSpeed::Medium,
            "a second show saves nothing"
        );
        hold_speed_for_advice(&mut clock, &mut saved, false);
        assert_eq!(clock.speed, GameSpeed::Fast);
        assert_eq!(saved, None);
        hold_speed_for_advice(&mut clock, &mut saved, false);
        assert_eq!(
            clock.speed,
            GameSpeed::Fast,
            "a hide with nothing saved holds"
        );
    }

    #[test]
    fn the_advice_hold_changes_the_rate_and_never_the_pause() {
        // FUN_00487eb0 sets the rate +0x54 only; the pause (FUN_0041d2f0)
        // is apart. FUN_00487ff0 saves nothing for a +0x54 of 0.
        let mut clock = running(GameSpeed::Medium);
        choose_game_speed(&mut clock, GameSpeed::Paused);
        let mut saved = None;
        hold_speed_for_advice(&mut clock, &mut saved, true);
        assert_eq!(clock.speed, GameSpeed::VerySlow);
        assert!(clock.pause_requested(), "the pause stays");
        hold_speed_for_advice(&mut clock, &mut saved, false);
        assert_eq!(clock.speed, GameSpeed::Medium);
        assert!(clock.pause_requested());

        let mut paused = GameClock::new();
        hold_speed_for_advice(&mut paused, &mut saved, true);
        assert_eq!(paused.speed, GameSpeed::Paused);
        assert_eq!(saved, None);
        hold_speed_for_advice(&mut paused, &mut saved, false);
        assert_eq!(paused.speed, GameSpeed::Paused);
        assert!(!paused.pause_requested());
    }

    #[test]
    fn pause_keeps_the_running_speed_for_resume() {
        let mut clock = running(GameSpeed::Slow);
        choose_game_speed(&mut clock, GameSpeed::Paused);
        assert!(clock.pause_requested());
        assert_eq!(clock.speed, GameSpeed::Slow);
        clock.resume();
        assert!(!clock.pause_requested());
    }

    #[test]
    fn pausing_again_while_held_runs_no_further_day() {
        let mut clock = running(GameSpeed::Medium);
        choose_game_speed(&mut clock, GameSpeed::Paused);
        clock.advance(5.0);
        assert_eq!(clock.tick, 1);
        choose_game_speed(&mut clock, GameSpeed::Paused);
        assert!(clock.advance(5.0).is_empty());
        assert_eq!(clock.tick, 1);
    }

    #[test]
    fn speed_choice_while_paused_waits_for_the_alert() {
        let mut clock = running(GameSpeed::Medium);
        choose_game_speed(&mut clock, GameSpeed::Paused);
        choose_game_speed(&mut clock, GameSpeed::Fast);
        choose_game_speed(&mut clock, GameSpeed::Paused);
        assert!(clock.pause_requested());
        assert_eq!(clock.speed, GameSpeed::Fast);
    }

    #[test]
    fn key_steps_do_nothing_while_paused() {
        let mut clock = running(GameSpeed::Medium);
        assert_eq!(stepped_game_speed(&clock, true), Some(GameSpeed::Fast));
        assert_eq!(stepped_game_speed(&clock, false), Some(GameSpeed::Slow));
        clock.pause();
        assert_eq!(stepped_game_speed(&clock, true), None);
        assert_eq!(stepped_game_speed(&clock, false), None);
        assert_eq!(stepped_game_speed(&GameClock::new(), true), None);
    }

    #[test]
    fn a_clock_paused_without_the_alert_runs_at_the_chosen_speed() {
        // A new game starts at Paused speed without an original pause.
        let mut clock = GameClock::new();
        choose_game_speed(&mut clock, GameSpeed::Paused);
        assert!(!clock.pause_requested());
        choose_game_speed(&mut clock, GameSpeed::Slow);
        assert_eq!(clock.speed, GameSpeed::Slow);
    }

    #[test]
    fn pause_alert_owns_its_pixels_only_while_open() {
        let layout = CockpitLayout {
            canvas: CockpitViewport {
                x: 100.0,
                y: 0.0,
                width: 1280.0,
                height: 960.0,
            },
            galaxy: CockpitViewport {
                x: 0.0,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            },
            scale: 2.0,
        };
        let mut clock = running(GameSpeed::Medium);
        let checkmark = (100.0 + 318.0 * 2.0, 300.0 * 2.0);
        assert!(!pause_alert_contains_screen_point(
            &clock, layout, checkmark
        ));
        clock.pause();
        assert!(pause_alert_contains_screen_point(&clock, layout, checkmark));
        assert!(!pause_alert_contains_screen_point(
            &clock,
            layout,
            (100.0 + 113.0 * 2.0, 300.0 * 2.0)
        ));
        assert!(!pause_alert_contains_screen_point(
            &clock,
            layout,
            (100.0 + 526.0 * 2.0, 300.0 * 2.0)
        ));
    }

    #[test]
    fn pause_alert_is_centered_in_the_owner() {
        // Source: FUN_005ffeb0 centering, FUN_00417020 alert 412x176, rect at 0x00658920.
        assert_eq!(pause_alert_origin(), (114.0, 152.0));
        assert_eq!(
            (ALERT_TEXT_RECT.right(), ALERT_TEXT_RECT.bottom()),
            (368.0, 112.0)
        );
    }

    #[test]
    fn pause_alert_hit_area_matches_its_scaled_rectangle() {
        let layout = CockpitLayout {
            canvas: CockpitViewport {
                x: 100.0,
                y: 40.0,
                width: 1280.0,
                height: 960.0,
            },
            galaxy: CockpitViewport {
                x: 0.0,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            },
            scale: 2.0,
        };
        let mut clock = running(GameSpeed::Slow);
        clock.pause();
        let (left, top) = (100.0 + 114.0 * 2.0, 40.0 + 152.0 * 2.0);
        let (right, bottom) = (left + 412.0 * 2.0, top + 176.0 * 2.0);
        let hit = |x, y| pause_alert_contains_screen_point(&clock, layout, (x, y));
        assert!(hit(left, top));
        assert!(!hit(left - 0.5, top));
        assert!(!hit(left, top - 0.5));
        assert!(hit(right - 0.5, bottom - 0.5));
        assert!(!hit(right, top));
        assert!(!hit(left, bottom));
    }

    fn primary(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        }
    }

    fn key(key: egui::Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::default(),
        }
    }

    /// Run one egui frame with the pointer at `pointer` and `events` after it,
    /// returning the shapes it painted.
    fn frame(
        ctx: &egui::Context,
        pointer: egui::Pos2,
        events: Vec<egui::Event>,
        draw: impl FnMut(&egui::Context),
    ) -> Vec<egui::epaint::ClippedShape> {
        let mut all = vec![egui::Event::PointerMoved(pointer)];
        all.extend(events);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1400.0, 1040.0),
            )),
            events: all,
            ..Default::default()
        };
        ctx.run(input, draw).shapes
    }

    fn strategic_layout(scale: f32) -> CockpitLayout {
        crate::cockpit::CockpitState::new(CockpitFaction::Alliance)
            .layout_for(640.0 * scale, 480.0 * scale)
    }

    fn screen(layout: CockpitLayout, (x, y): (f32, f32)) -> egui::Pos2 {
        egui::pos2(
            layout.canvas.x + x * layout.scale,
            layout.canvas.y + y * layout.scale,
        )
    }

    #[test]
    fn a_right_release_on_the_day_readout_opens_the_menu_at_the_pointer() {
        // FUN_00422ce0: WM_RBUTTONUP inside (103,21)-(185,33) opens the menu
        // at the cursor; PtInRect excludes the right and bottom edges.
        // An offset canvas, so the anchor must subtract it.
        let mut layout = strategic_layout(2.0);
        layout.canvas.x += 10.0;
        layout.canvas.y += 20.0;
        let open_at = |point: (f32, f32), button: egui::PointerButton, covered: bool| {
            let ctx = egui::Context::default();
            let mut state = GameSpeedUiState::default();
            let pos = screen(layout, point);
            let button_event = |pressed| egui::Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: egui::Modifiers::default(),
            };
            let mut opened = false;
            for events in [vec![], vec![button_event(true)], vec![button_event(false)]] {
                frame(&ctx, pos, events, |ctx| {
                    if covered {
                        // Another window, such as an open menu, over the readout.
                        egui::Area::new(egui::Id::new("cover"))
                            .fixed_pos(egui::Pos2::ZERO)
                            .show(ctx, |ui| {
                                ui.allocate_exact_size(
                                    egui::vec2(1400.0, 1040.0),
                                    egui::Sense::hover(),
                                );
                            });
                    }
                    opened |= open_game_speed_menu_on_right_click(
                        ctx,
                        &mut state,
                        layout,
                        CockpitFaction::Alliance,
                    );
                });
            }
            (opened, state.menu_anchor)
        };
        let secondary = egui::PointerButton::Secondary;
        assert_eq!(
            open_at((120.0, 27.0), secondary, false),
            (true, Some((120.0, 27.0)))
        );
        assert_eq!(
            open_at((103.0, 21.0), secondary, false),
            (true, Some((103.0, 21.0)))
        );
        assert_eq!(open_at((185.0, 27.0), secondary, false), (false, None));
        assert_eq!(open_at((120.0, 33.0), secondary, false), (false, None));
        assert_eq!(
            open_at((120.0, 27.0), egui::PointerButton::Primary, false),
            (false, None)
        );
        assert_eq!(open_at((120.0, 27.0), secondary, true), (false, None));
    }

    #[test]
    fn choosing_a_speed_menu_row_returns_its_speed_and_closes_the_menu() {
        // FUN_004424c0 reports the chosen item; FUN_0042d190's records map
        // the five rows to the five speeds in order.
        for index in 0..GameSpeed::ALL.len() {
            let layout = strategic_layout(1.0);
            let ctx = egui::Context::default();
            let mut cache = BmpCache::new();
            let mut state = GameSpeedUiState {
                menu_anchor: Some((100.0, 100.0)),
            };
            let mut chosen = None;
            let mut draw = |ctx: &egui::Context| {
                chosen = chosen.or(draw_game_speed_menu(
                    ctx,
                    &mut state,
                    &mut cache,
                    layout,
                    CockpitFaction::Alliance,
                    true,
                ));
            };
            frame(&ctx, egui::Pos2::ZERO, vec![], &mut draw);
            frame(&ctx, egui::Pos2::ZERO, vec![], &mut draw);
            let rect = game_speed_menu_rect(&ctx).expect("the speed menu is laid out");
            let row = (rect.height() - 2.0) / GameSpeed::ALL.len() as f32;
            let at = egui::pos2(
                rect.center().x,
                rect.min.y + 2.0 + row * (index as f32 + 0.5),
            );
            frame(&ctx, at, vec![primary(at, true)], &mut draw);
            frame(&ctx, at, vec![primary(at, false)], &mut draw);
            assert_eq!(chosen, Some(GameSpeed::ALL[index]), "row {index}");
            assert_eq!(state.menu_anchor, None);
        }
    }

    #[test]
    fn a_press_outside_the_speed_menu_closes_it_without_a_choice() {
        let layout = strategic_layout(1.0);
        let ctx = egui::Context::default();
        let mut cache = BmpCache::new();
        let mut state = GameSpeedUiState {
            menu_anchor: Some((100.0, 100.0)),
        };
        let mut chosen = None;
        let outside = screen(layout, (600.0, 450.0));
        for events in [vec![], vec![], vec![primary(outside, true)]] {
            frame(&ctx, outside, events, |ctx| {
                chosen = chosen.or(draw_game_speed_menu(
                    ctx,
                    &mut state,
                    &mut cache,
                    layout,
                    CockpitFaction::Alliance,
                    true,
                ));
            });
        }
        assert_eq!(chosen, None);
        assert_eq!(state.menu_anchor, None);
    }

    /// Draw the alert with the pointer at logical `point`: two layout frames,
    /// then a frame with the presses in `last` and one with the rest. Returns
    /// whether any frame asked to resume.
    fn alert_resumes(clock: &GameClock, point: (f32, f32), last: Vec<egui::Event>) -> bool {
        let layout = strategic_layout(2.0);
        let ctx = egui::Context::default();
        crate::theme::load_fonts(&ctx);
        let mut cache = BmpCache::new();
        let pos = screen(layout, point);
        let mut resumed = false;
        let last = last
            .into_iter()
            .map(|event| match event {
                egui::Event::PointerButton { pressed, .. } => primary(pos, pressed),
                other => other,
            })
            .collect::<Vec<_>>();
        let (press, release): (Vec<_>, Vec<_>) = last
            .into_iter()
            .partition(|event| matches!(event, egui::Event::PointerButton { pressed: true, .. }));
        for events in [vec![], vec![], press, release] {
            frame(&ctx, pos, events, |ctx| {
                resumed |= draw_pause_alert(ctx, clock, &mut cache, layout, true);
            });
        }
        resumed
    }

    #[test]
    fn the_pause_alert_checkmark_or_enter_resumes_and_nothing_else_does() {
        // FUN_00417150: the checkmark button at (176,134), 57 by 28, inside the
        // alert centred by FUN_005ffeb0; Enter is its default button.
        let mut paused = running(GameSpeed::Slow);
        paused.pause();
        let (x, y) = pause_alert_origin();
        let checkmark = (x + 176.0 + 28.0, y + 134.0 + 14.0);
        let click = vec![
            primary(egui::Pos2::ZERO, true),
            primary(egui::Pos2::ZERO, false),
        ];
        assert!(alert_resumes(&paused, checkmark, click.clone()));
        assert!(alert_resumes(
            &paused,
            (x + 20.0, y + 20.0),
            vec![key(egui::Key::Enter)]
        ));
        assert!(!alert_resumes(&paused, (x + 20.0, y + 20.0), click.clone()));
        assert!(!alert_resumes(&paused, checkmark, vec![]));
        let running = running(GameSpeed::Slow);
        assert!(!alert_resumes(&running, checkmark, click));
        assert!(!alert_resumes(
            &running,
            checkmark,
            vec![key(egui::Key::Enter)]
        ));
    }

    #[test]
    fn the_pause_alert_message_is_centred_in_its_rectangle() {
        // The message rectangle (43,25)-(368,112) read from 0x00658920;
        // Class_00658950_vt3c centres the line in it with DT_VCENTER, whose
        // top is (87 - 16) / 2 = 35 whole pixels down, in font 5.
        let layout = strategic_layout(2.0);
        let mut paused = running(GameSpeed::Slow);
        paused.pause();
        let ctx = egui::Context::default();
        crate::theme::load_fonts(&ctx);
        let mut cache = BmpCache::new();
        let mut shapes = Vec::new();
        for _ in 0..2 {
            shapes = frame(&ctx, egui::Pos2::ZERO, vec![], |ctx| {
                draw_pause_alert(ctx, &paused, &mut cache, layout, true);
            });
        }
        let lines = crate::theme::test_lines(&shapes);
        let text = lines
            .iter()
            .find(|line| line.text == RESUME_GAME_PLAY)
            .expect("the message is painted");
        // DT_CENTER: the line's GDI width's spare halved; its baseline font
        // 5's tmAscent 13 below the line's top.
        let (x, y) = pause_alert_origin();
        let (_, width) = crate::theme::gdi_pen_positions(5, RESUME_GAME_PLAY).unwrap();
        let pen = screen(
            layout,
            (
                x + ALERT_TEXT_RECT.x + ((ALERT_TEXT_RECT.width - width) / 2.0).floor(),
                y + ALERT_TEXT_RECT.y + 35.0 + 13.0,
            ),
        );
        assert!((text.pen - pen).length() < 0.5, "{:?} vs {pen:?}", text.pen);
        assert_eq!(text.color, ALERT_TEXT_COLOR);
        assert_eq!(text.size, crate::theme::gdi_font(5, 2.0).size);
        // FUN_00417020: the 412 by 176 alert, at twice the size.
        let rect = ctx
            .memory(|memory| memory.area_rect(egui::Id::new("original_pause_alert")))
            .expect("the alert is laid out");
        assert_eq!(rect.size(), egui::vec2(ALERT_WIDTH, ALERT_HEIGHT) * 2.0);
    }

    #[test]
    fn the_time_bar_shows_each_speed_in_its_sides_bitmap_beside_the_day() {
        // FUN_0042d230: STRATEGY 0x2d3c + speed (Empire + 4) for speeds
        // 0..3, 0x2d44 / 0x2d45 at Fast, at (0xa7, 0x14) or (0x231, 0x14).
        use CockpitFaction::{Alliance, Empire};
        let alliance: Vec<_> = (0..=4).map(|i| time_bar_resource(Alliance, i)).collect();
        let empire: Vec<_> = (0..=4).map(|i| time_bar_resource(Empire, i)).collect();
        assert_eq!(
            alliance,
            [11580, 11581, 11582, 11583, 11588].map(Some).to_vec()
        );
        assert_eq!(
            empire,
            [11584, 11585, 11586, 11587, 11589].map(Some).to_vec()
        );
        assert_eq!(time_bar_resource(Alliance, 5), None);
        assert_eq!(time_bar_origin(Alliance), (167.0, 20.0));
        assert_eq!(time_bar_origin(Empire), (561.0, 20.0));

        let mut clock = GameClock::new();
        let indices: Vec<u8> = GameSpeed::ALL
            .into_iter()
            .map(|speed| {
                clock.set_speed(speed);
                time_bar_index(&clock)
            })
            .collect();
        assert_eq!(indices, [0, 1, 2, 3, 4]);
        clock.set_speed(GameSpeed::Fast);
        assert!(clock.pause());
        assert_eq!(time_bar_index(&clock), 0);
    }

    #[test]
    fn the_time_bar_is_blank_on_the_opening_day() {
        // Squakenet 0119-0149 and 0712-0732 and pravus 0121 (day 0) show the
        // box empty; pravus 0157 (day 2) shows the bar.
        let mut clock = GameClock::new();
        clock.set_speed(GameSpeed::Medium);
        assert_eq!(time_bar_shown(CockpitFaction::Alliance, &clock), None);
        clock.tick = 2;
        assert_eq!(
            time_bar_shown(CockpitFaction::Alliance, &clock),
            Some(11583)
        );
    }

    #[test]
    fn the_day_readout_is_blank_on_the_opening_day() {
        // Squakenet frames 0119-0149 (Alliance) and 0712-0732 (Empire) and
        // pravus frame 0121, all on day 0, show the day field empty.
        for faction in [CockpitFaction::Alliance, CockpitFaction::Empire] {
            let layout = crate::cockpit::CockpitState::new(faction).layout_for(1280.0, 960.0);
            let ctx = egui::Context::default();
            let shapes = frame(&ctx, egui::Pos2::ZERO, vec![], |ctx| {
                draw_day_readout(ctx, layout, faction, 0);
            });
            assert!(
                !shapes
                    .iter()
                    .any(|clipped| matches!(clipped.shape, egui::Shape::Text(_))),
                "{faction:?}"
            );
        }
    }

    #[test]
    fn the_day_readout_is_font_10_centred_in_its_60_pixel_text_object() {
        // FUN_00422ce0: the corner (0x68, 0x12) or (500, 0x12), width 0x3c,
        // DT_CENTER, font 10; A0 speed2/05 centres "166" on x 134. This
        // replaces a test taken from a Pravus frame (a bold double pass in
        // a box measured from the shell art), which A0 contradicts.
        for (faction, corner) in [
            (CockpitFaction::Alliance, (104.0, 18.0)),
            (CockpitFaction::Empire, (500.0, 18.0)),
        ] {
            // Twice the size in a wider viewport: the canvas sits right of 0.
            let layout = crate::cockpit::CockpitState::new(faction).layout_for(1500.0, 960.0);
            assert!(layout.canvas.x > 0.0 && (layout.scale - 2.0).abs() < 0.01);
            let ctx = egui::Context::default();
            crate::theme::load_fonts(&ctx);
            let shapes = frame(&ctx, egui::Pos2::ZERO, vec![], |ctx| {
                draw_day_readout(ctx, layout, faction, 166);
            });
            let lines = crate::theme::test_lines(&shapes);
            assert_eq!(lines.len(), 1, "{faction:?}: one pass");
            let line = &lines[0];
            assert_eq!(line.text, "166");
            let left = screen(layout, corner).x;
            let right = screen(layout, (corner.0 + 60.0, corner.1)).x;
            let centre = (line.pen.x + line.width / 2.0 - (left + right) / 2.0).abs();
            assert!(centre <= 2.0, "{faction:?}: {line:?}");
            // DT_TOP: the baseline one ascent below the corner.
            let (ascent, _) = crate::theme::original_font_metrics(10);
            let top = screen(layout, corner).y;
            assert!(
                (line.pen.y - (top + ascent * layout.scale)).abs() <= 2.0,
                "{faction:?}: {line:?}"
            );
        }
    }
}
