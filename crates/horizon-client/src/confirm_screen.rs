//! `ConfirmScreen`: a title, a message wrapped to `width - 50` (15 lines at
//! most) and two 150-wide buttons 4 apart and 16 below it, the whole column
//! centred; Escape answers no.
use crate::{
    font::Font,
    hud::{HudAtlas, HudBatch},
    ore_ui::{self, ButtonVariant},
    text::Text,
    ui,
};
use std::sync::atomic::{AtomicU32, Ordering};

/// Last `HudBatch::scale` seen when drawing a `Confirm`, so callers of
/// [`Confirm::new`] that don't pass a scale still match drawn `SafeInsets`.
static LAST_SCALE_BITS: AtomicU32 = AtomicU32::new(0);

fn last_scale() -> f32 {
    let bits = LAST_SCALE_BITS.load(Ordering::Relaxed);
    if bits == 0 {
        1.0
    } else {
        f32::from_bits(bits).max(1.0)
    }
}

struct OreConfirm {
    panel: [f32; 4],
    header_h: f32,
    title: Text,
    message_lines: Vec<(Text, f32, f32)>,
    btn_w: f32,
    btn_h: f32,
}

pub struct Confirm {
    /// Each line and where it is drawn.
    pub lines: Vec<(Text, f32, f32)>,
    /// The yes and no buttons' corners.
    pub buttons: [(f32, f32); 2],
    ore: Option<OreConfirm>,
}
impl Confirm {
    pub fn new(font: &Font, size: (f32, f32), title: &Text, message: &Text) -> Self {
        Self::new_with_scale(font, size, last_scale(), title, message)
    }

    pub fn new_with_scale(
        font: &Font,
        (w, h): (f32, f32),
        scale: f32,
        title: &Text,
        message: &Text,
    ) -> Self {
        if ore_ui::mobile_ui_active() {
            let insets = ore_ui::safe_insets_gui(scale);
            let [cx, cy, cw, ch] = insets.content_rect(w, h);
            let panel_w = (cw - 20.0).min(320.0).max(200.0);
            let header_h = 26.0;
            let btn_h = 24.0;
            let btn_gap = 8.0;
            let btn_w = ((panel_w - 20.0 - btn_gap) * 0.5)
                .floor()
                .min(144.0)
                .max(68.0);
            let msg: Vec<Text> = if message.plain().is_empty() {
                Vec::new()
            } else {
                font.split_lines(message, (panel_w - 24.0).max(60.0))
                    .into_iter()
                    .map(|(line, _)| line)
                    .take(15)
                    .collect()
            };
            let msg_h = if msg.is_empty() {
                0.0
            } else {
                10.0 * msg.len() as f32 + 8.0
            };
            let min_h = header_h + btn_h + 24.0;
            let panel_h = (header_h + 12.0 + msg_h + 8.0 + btn_h + 10.0)
                .min((ch - 12.0).max(min_h));
            let px = (cx + (cw - panel_w) * 0.5).floor();
            let py = (cy + (ch - panel_h) * 0.5).floor();
            let mid = px + (panel_w * 0.5).floor();
            let body_y = py + header_h + 12.0;
            let message_lines: Vec<(Text, f32, f32)> = msg
                .into_iter()
                .enumerate()
                .map(|(i, line)| {
                    let x = mid - (font.width_text(&line) * 0.5).trunc();
                    (line, x, body_y + 10.0 * i as f32)
                })
                .collect();
            let by = (py + panel_h - btn_h - 10.0).floor();
            let row_w = btn_w * 2.0 + btn_gap;
            let bx = (px + (panel_w - row_w) * 0.5).floor();
            let buttons = [(bx, by), (bx + btn_w + btn_gap, by)];
            let mut lines = vec![(
                title.clone(),
                mid - (font.width_text(title) * 0.5).trunc(),
                py + ((header_h - 8.0) * 0.5).floor(),
            )];
            lines.extend(message_lines.iter().cloned());
            return Self {
                lines,
                buttons,
                ore: Some(OreConfirm {
                    panel: [px, py, panel_w, panel_h],
                    header_h,
                    title: title.clone(),
                    message_lines,
                    btn_w,
                    btn_h,
                }),
            };
        }
        let message: Vec<Text> = font
            .split_lines(message, w - 50.0)
            .into_iter()
            .map(|(line, _)| line)
            .take(15)
            .collect();
        let tw = font.width_text(title);
        let mw = message
            .iter()
            .map(|l| font.width_text(l))
            .fold(0.0, f32::max);
        let mh = 9.0 * message.len() as f32;
        let col = tw.max(mw).max(304.0);
        let total = 9.0 + 8.0 + mh + 8.0 + 36.0;
        let (lx, ly) = (((w - col) / 2.0).trunc(), ((h - total) / 2.0).trunc());
        let cell = |cw: f32| lx + ((col - cw) / 2.0).trunc();
        let mid = cell(mw) + (mw / 2.0).trunc();
        let mut lines = vec![(title.clone(), cell(tw), ly)];
        for (i, line) in message.into_iter().enumerate() {
            let x = mid - (font.width_text(&line) / 2.0).trunc();
            lines.push((line, x, ly + 17.0 + 9.0 * i as f32));
        }
        let (bx, by) = (cell(304.0), ly + 9.0 + 8.0 + mh + 8.0 + 16.0);
        Self {
            lines,
            buttons: [(bx, by), (bx + 154.0, by)],
            ore: None,
        }
    }
    /// The answer a click at `cursor` gives: true for yes, false for no.
    pub fn answer_at(&self, cursor: (f32, f32)) -> Option<bool> {
        let [yes, no] = self.buttons;
        if let Some(ore) = &self.ore {
            let on = |(x, y): (f32, f32)| {
                ore_ui::rect_contains_touch(x, y, ore.btn_w, ore.btn_h, cursor.0, cursor.1)
            };
            if on(yes) {
                Some(true)
            } else if on(no) {
                Some(false)
            } else {
                None
            }
        } else {
            let on = |(x, y): (f32, f32)| ui::hovered(cursor, x, y, 150.0, 20.0);
            if on(yes) {
                Some(true)
            } else if on(no) {
                Some(false)
            } else {
                None
            }
        }
    }
    /// The lines and the buttons (yes first), over whatever is behind.
    pub fn draw(
        &self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        cursor: (f32, f32),
        labels: [&Text; 2],
    ) {
        self.draw_active(batch, atlas, cursor, labels, true);
    }
    /// `draw` with the buttons greyed out while `setDelay` runs (`active` false).
    pub fn draw_active(
        &self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        cursor: (f32, f32),
        labels: [&Text; 2],
        active: bool,
    ) {
        self.draw_variants(
            batch,
            atlas,
            cursor,
            labels,
            [ButtonVariant::Primary, ButtonVariant::Secondary],
            active,
        );
    }
    /// `draw_active` with explicit Ore UI button variants for yes/no.
    pub fn draw_variants(
        &self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        cursor: (f32, f32),
        labels: [&Text; 2],
        variants: [ButtonVariant; 2],
        active: bool,
    ) {
        LAST_SCALE_BITS.store(batch.scale.max(1.0).to_bits(), Ordering::Relaxed);
        if let Some(ore) = &self.ore {
            let [px, py, pw, ph] = ore.panel;
            ore_ui::panel(batch, atlas, px, py, pw, ph, true);
            ore_ui::header_bar_text(batch, atlas, px, py, pw, ore.header_h, &ore.title, true);
            if !ore.message_lines.is_empty() {
                let first = batch.vertices.len();
                let fg = ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY);
                for (line, x, y) in &ore.message_lines {
                    batch.text_styled(atlas, line, *x, *y, fg, true);
                }
                batch.clip_since(
                    first,
                    px + 6.0,
                    py + ore.header_h + 2.0,
                    px + pw - 6.0,
                    (self.buttons[0].1 - 4.0).max(py + ore.header_h + 2.0),
                );
            }
            for (((bx, by), label), variant) in self
                .buttons
                .into_iter()
                .zip(labels)
                .zip(variants)
            {
                let hover = active
                    && ore_ui::rect_contains_touch(
                        bx, by, ore.btn_w, ore.btn_h, cursor.0, cursor.1,
                    );
                ore_ui::button_text(
                    batch, atlas, bx, by, ore.btn_w, ore.btn_h, label, variant, active, hover,
                    false,
                );
            }
            return;
        }
        for (line, x, y) in &self.lines {
            batch.text_styled(atlas, line, *x, *y, u32::MAX, true);
        }
        for ((bx, by), label) in self.buttons.into_iter().zip(labels) {
            let hover = active && ui::hovered(cursor, bx, by, 150.0, 20.0);
            ui::button(batch, atlas, bx, by, 150.0, 20.0, label, active, hover);
        }
    }
}
