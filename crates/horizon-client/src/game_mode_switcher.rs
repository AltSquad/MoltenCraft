//! Selection, Ore UI card rendering, and hit testing for the debug game-mode switcher.
use crate::{
    command::args::GameMode,
    hud::{HudAtlas, HudBatch},
    text::Text,
};

pub const MODES: [GameMode; 4] = [
    GameMode::Creative,
    GameMode::Survival,
    GameMode::Adventure,
    GameMode::Spectator,
];

pub const ICONS: [&str; 4] = [
    "minecraft:grass_block",
    "minecraft:iron_sword",
    "minecraft:buried_treasure_map",
    "minecraft:ender_eye",
];

pub const SLOT_SIZE: i32 = 26;

pub fn slot_origin(width: i32, height: i32, index: usize) -> (i32, i32) {
    (width / 2 - 59 + index as i32 * 31, height / 2 - 31)
}

/// Touch-friendly Ore UI selection card bounds `[x, y, w, h]` for mode `index`,
/// centred inside `safe_insets`.
pub fn mobile_slot_rect(width: i32, height: i32, index: usize) -> [f32; 4] {
    let insets = crate::hud_layout::current_insets();
    let card_w = 34.0;
    let card_h = 38.0;
    let gap = 6.0;
    let total_w = card_w * MODES.len() as f32 + gap * (MODES.len() - 1) as f32;
    let cx = insets.left + (width as f32 - insets.left - insets.right) * 0.5;
    let cy = insets.top + (height as f32 - insets.top - insets.bottom) * 0.5;
    let x = (cx - total_w * 0.5).floor() + index as f32 * (card_w + gap);
    let y = (cy - card_h * 0.5 - 4.0).floor();
    [x, y, card_w, card_h]
}

/// Hit-test a mode card using touch hit-slop (mobile card rects when mobile UI
/// is active, classic `SLOT_SIZE` rects on desktop).
pub fn hit_test(width: i32, height: i32, px: f32, py: f32) -> Option<usize> {
    let mobile = crate::ore_ui::mobile_ui_active();
    for index in 0..MODES.len() {
        let [x, y, w, h] = if mobile {
            mobile_slot_rect(width, height, index)
        } else {
            let (sx, sy) = slot_origin(width, height, index);
            [sx as f32, sy as f32, SLOT_SIZE as f32, SLOT_SIZE as f32]
        };
        if crate::ore_ui::rect_contains_touch(x, y, w, h, px, py) {
            return Some(index);
        }
    }
    None
}

pub struct GameModeSwitcher {
    pub selected: GameMode,
    first_mouse: Option<(i32, i32)>,
}

impl GameModeSwitcher {
    pub fn new(current: GameMode, previous: Option<GameMode>) -> Self {
        Self {
            selected: previous.unwrap_or(if current == GameMode::Creative {
                GameMode::Survival
            } else {
                GameMode::Creative
            }),
            first_mouse: None,
        }
    }

    pub fn cycle(&mut self) {
        let index = MODES.iter().position(|m| *m == self.selected).unwrap();
        self.selected = MODES[(index + 1) % MODES.len()];
        self.first_mouse = None;
    }

    pub fn hover(&mut self, width: i32, height: i32, cursor: (i32, i32)) {
        if *self.first_mouse.get_or_insert(cursor) == cursor {
            return;
        }
        for (index, mode) in MODES.iter().enumerate() {
            let (x, y) = slot_origin(width, height, index);
            if cursor.0 >= x
                && cursor.0 < x + SLOT_SIZE
                && cursor.1 >= y
                && cursor.1 < y + SLOT_SIZE
            {
                self.selected = *mode;
                return;
            }
        }
    }

    /// Tap-to-select a mode card. Returns `Some(mode)` when tapping the already
    /// selected card (confirming the switch), or `None` when changing selection
    /// or tapping outside the cards.
    pub fn tap(&mut self, width: i32, height: i32, px: f32, py: f32) -> Option<GameMode> {
        let index = hit_test(width, height, px, py)?;
        let mode = MODES[index];
        if self.selected == mode {
            Some(mode)
        } else {
            self.selected = mode;
            self.first_mouse = None;
            None
        }
    }

    /// Draw the crisp Ore UI panel and 4 selectable mode cards (`ACCENT_GREEN_BRIGHT`
    /// border on the selected card, 2px `BORDER_OUTER` frame, 0px corners).
    /// Returns the icon draw origin `(x, y)` for each card so callers can render
    /// the 16x16 item stacks directly inside each card.
    pub fn draw_ore_panel(
        &self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        title: &Text,
        help: &Text,
    ) -> [(f32, f32); 4] {
        crate::hud_layout::sync_gui_scale(batch.scale);
        let (w, h) = (batch.width as i32, batch.height as i32);
        let first = mobile_slot_rect(w, h, 0);
        let last = mobile_slot_rect(w, h, MODES.len() - 1);
        let panel_x = first[0] - 10.0;
        let panel_y = first[1] - 28.0;
        let panel_w = (last[0] + last[2]) - first[0] + 20.0;
        let panel_h = first[3] + 50.0;
        crate::ore_ui::panel(batch, atlas, panel_x, panel_y, panel_w, panel_h, true);
        crate::ore_ui::header_bar_text(batch, atlas, panel_x + 2.0, panel_y + 2.0, panel_w - 4.0, 20.0, title, true);
        let hw = HudBatch::text_width(atlas, &help.plain());
        let hx = panel_x + ((panel_w - hw) * 0.5).floor();
        batch.text_styled(
            atlas,
            help,
            hx,
            first[1] + first[3] + 8.0,
            crate::ore_ui::argb_to_abgr(crate::ore_ui::TEXT_SECONDARY),
            true,
        );
        let mut icons = [(0.0, 0.0); 4];
        for (index, mode) in MODES.into_iter().enumerate() {
            let [sx, sy, sw, sh] = mobile_slot_rect(w, h, index);
            let selected = mode == self.selected;
            crate::ore_ui::card(batch, atlas, sx, sy, sw, sh, selected, false);
            icons[index] = (sx + ((sw - 16.0) * 0.5).floor(), sy + ((sh - 16.0) * 0.5).floor());
        }
        icons
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_selection_and_cycle_follow_debug_order() {
        assert_eq!(
            GameModeSwitcher::new(GameMode::Creative, None).selected,
            GameMode::Survival
        );
        for current in [GameMode::Survival, GameMode::Adventure, GameMode::Spectator] {
            assert_eq!(
                GameModeSwitcher::new(current, None).selected,
                GameMode::Creative
            );
        }
        let mut state = GameModeSwitcher::new(GameMode::Survival, Some(GameMode::Adventure));
        for mode in [
            GameMode::Adventure,
            GameMode::Spectator,
            GameMode::Creative,
            GameMode::Survival,
        ] {
            assert_eq!(state.selected, mode);
            state.cycle();
        }
    }

    #[test]
    fn stationary_mouse_does_not_override_keyboard_selection() {
        let mut state = GameModeSwitcher::new(GameMode::Creative, None);
        let cursor = slot_origin(320, 240, 0);
        state.hover(320, 240, cursor);
        state.hover(320, 240, cursor);
        assert_eq!(state.selected, GameMode::Survival);
        state.hover(320, 240, (cursor.0 + 1, cursor.1));
        assert_eq!(state.selected, GameMode::Creative);
        state.cycle();
        state.hover(320, 240, (cursor.0 + 1, cursor.1));
        assert_eq!(state.selected, GameMode::Survival);
    }

    #[test]
    fn hover_slots_exclude_gaps_and_right_and_bottom_edges() {
        let mut state = GameModeSwitcher::new(GameMode::Creative, None);
        state.hover(320, 240, (0, 0));
        let (x, y) = slot_origin(320, 240, 2);
        for cursor in [(x - 1, y), (x + 26, y), (x, y - 1), (x, y + 26)] {
            state.hover(320, 240, cursor);
            assert_eq!(state.selected, GameMode::Survival);
        }
        state.hover(320, 240, (x + 25, y + 25));
        assert_eq!(state.selected, GameMode::Adventure);
    }
}
