//! A server's dialogs bound to the game (`ClientCommonPacketListenerImpl.
//! showDialog` and `clearDialog`, `DialogScreen`, its `WarningScreen` and the
//! `WaitingForResponseScreen`): the screen over whatever is open (the
//! connecting screen in configuration), its inputs, and the actions its
//! buttons send back.
use super::Game;
use horizon_client::{
    Result,
    clipboard::EditShortcut,
    confirm_screen::Confirm,
    dialog::{AfterAction, Click, Control, Dialog, InputValue, Kind},
    dialog_screen::{BOX, Layout, Part, WARNING_SPRITES, waiting_button},
    hud::{HudBatch, rgba},
    ore_ui::{self, ButtonVariant},
    text::Text,
    ui,
};
use horizon_world::nbt::Tag;
use std::time::Instant;
use winit::keyboard::KeyCode;

/// An open `DialogScreen`.
struct Open {
    dialog: Dialog,
    values: Vec<InputValue>,
    /// The box of each text input.
    fields: Vec<Option<ui::EditBox>>,
    focus: Option<usize>,
    scroll: ui::Scroll,
}

/// The dialog screens a server can open.
#[derive(Default)]
pub(super) struct DialogState {
    open: Option<Open>,
    /// `WaitingForResponseScreen`, since when.
    waiting: Option<Instant>,
    /// `DialogScreen.WarningScreen`, over the dialog.
    warning: bool,
}

fn warning_texts() -> (Text, Text, [Text; 2]) {
    let t = |key: &str| Text::translate(key, &[]);
    (
        t("menu.custom_screen_info.title"),
        t("menu.custom_screen_info.contents"),
        [t("menu.disconnect"), t("gui.back")],
    )
}

fn ore_waiting_layout((w, h): (f32, f32), scale: f32) -> ([f32; 4], f32, [f32; 4]) {
    let insets = ore_ui::safe_insets_gui(scale);
    let [cx, cy, cw, ch] = insets.content_rect(w, h);
    let panel_w = (cw - 24.0).min(260.0).max(190.0);
    let header_h: f32 = 26.0;
    let btn_h: f32 = 24.0;
    let panel_h = (header_h + 14.0 + btn_h + 14.0).min((ch - 12.0).max(header_h + btn_h + 24.0));
    let px = (cx + (cw - panel_w) * 0.5).floor();
    let py = (cy + (ch - panel_h) * 0.5).floor();
    let bw = (panel_w - 28.0).min(180.0);
    let bx = (px + (panel_w - bw) * 0.5).floor();
    let by = (py + panel_h - btn_h - 12.0).floor();
    ([px, py, panel_w, panel_h], header_h, [bx, by, bw, btn_h])
}

fn dialog_button_variant(kind: &Kind, index: usize) -> ButtonVariant {
    match kind {
        Kind::Notice(_) => ButtonVariant::Primary,
        Kind::Confirmation { .. } => {
            if index == 0 {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            }
        }
        Kind::MultiAction { .. } | Kind::ServerLinks { .. } | Kind::DialogList { .. } => {
            ButtonVariant::Secondary
        }
    }
}

fn ensure_dialog_field_visible(open: &mut Open, layout: &Layout) {
    let Some(focus) = open.focus else {
        return;
    };
    let [_, ay, _, ah] = layout.area;
    let Some([_, fy, _, fh]) = layout.field_rect(focus, open.scroll.amount) else {
        return;
    };
    if fy < ay {
        open.scroll.amount -= ay - fy;
    } else if fy + fh > ay + ah {
        open.scroll.amount += (fy + fh) - (ay + ah);
    }
    open.scroll.clamp(ay, ay + ah, layout.content);
}

impl Game<'_> {
    /// Whether a dialog screen takes the input.
    pub(super) fn dialog_open(&self) -> bool {
        let d = &self.dialogs;
        d.open.is_some() || d.waiting.is_some() || d.warning
    }

    /// Whether a dialog screen currently has a focused text input.
    pub(super) fn dialog_typing(&self) -> bool {
        !self.dialogs.warning
            && self.dialogs.waiting.is_none()
            && self.dialogs.open.as_ref().is_some_and(|o| {
                o.focus
                    .is_some_and(|i| matches!(o.fields.get(i), Some(Some(_))))
            })
    }

    /// `showDialog`: the dialog replaces an open one (and a waiting screen);
    /// under the warning screen, it is what Back returns to.
    pub(super) fn show_dialog(&mut self, tag: &Tag) {
        let Some(dialog) = Dialog::parse(tag) else {
            log::warn!("Horizon: failed to show dialog for data {tag:?}");
            return;
        };
        let values = dialog.inputs.iter().map(|i| i.control.initial()).collect();
        let fields = dialog
            .inputs
            .iter()
            .map(|i| match &i.control {
                Control::Text {
                    width,
                    initial,
                    max_length,
                    ..
                } => {
                    let mut edit = ui::EditBox::new(0.0, 0.0, *width as f32, 20.0);
                    edit.max_length = (*max_length).max(1) as usize;
                    edit.set_value(initial);
                    edit.focused = false;
                    Some(edit)
                }
                _ => None,
            })
            .collect();
        self.dialogs.open = Some(Open {
            dialog,
            values,
            fields,
            focus: None,
            scroll: ui::Scroll::default(),
        });
        self.dialogs.waiting = None;
        self.capture(false);
    }

    /// `clearDialog`: the dialog closes (under the warning screen, Back then
    /// returns to what was open before it).
    pub(super) fn clear_dialog(&mut self) {
        if self.dialogs.open.take().is_some() && !self.dialog_open() {
            self.dialog_closed();
        }
    }

    /// Every dialog screen goes (a disconnect, or the level loading screen).
    pub(super) fn close_dialogs(&mut self) {
        self.dialogs = DialogState::default();
    }

    fn dialog_closed(&mut self) {
        if self.player.is_some() && self.screen == super::Screen::Playing && self.title.is_none() {
            self.capture(true);
        }
    }

    /// The input values as the controls hold them now.
    fn dialog_values(open: &mut Open) {
        for (value, field) in open.values.iter_mut().zip(&open.fields) {
            if let Some(f) = field {
                *value = InputValue::Text(f.value.clone());
            }
        }
    }

    /// `DialogScreen.runAction`: the click event, then the screen the dialog's
    /// `after_action` leaves.
    fn run_dialog_action(&mut self, click: Option<Click>, after: AfterAction) -> Result<()> {
        match after {
            AfterAction::None => {}
            AfterAction::Close => self.dialogs.open = None,
            AfterAction::WaitForResponse => {
                self.dialogs.open = None;
                self.dialogs.waiting = Some(Instant::now());
            }
        }
        match click {
            Some(Click::Custom { id, payload }) => {
                if let Some(r) = &self.remote {
                    r.session.send_custom_click(&id, payload);
                }
            }
            Some(Click::RunCommand(command)) => {
                // In configuration there is nothing to run it (vanilla warns).
                if self.player.is_some() {
                    let command = command.strip_prefix('/').unwrap_or(&command);
                    self.send_chat(&format!("/{command}"));
                } else {
                    log::warn!(
                        "Horizon: commands are not supported in configuration, trying to run '{command}'"
                    );
                }
            }
            Some(Click::ShowDialog(dialog)) => self.show_dialog_ref(&dialog),
            Some(Click::CopyToClipboard(value)) => {
                use horizon_client::clipboard::Clipboard;
                self.clipboard.set(&value);
            }
            Some(other) => log::info!("Horizon: dialog action {other:?} is not supported yet"),
            None => {}
        }
        if !self.dialog_open() {
            self.dialog_closed();
        }
        Ok(())
    }

    /// A `show_dialog` click event's dialog: a registry id or the dialog itself.
    fn show_dialog_ref(&mut self, dialog: &Tag) {
        match dialog {
            Tag::String(id) => {
                let id = id.to_string_lossy();
                let name = if id.contains(':') {
                    id.clone()
                } else {
                    format!("minecraft:{id}")
                };
                let found = self.remote.as_ref().and_then(|r| {
                    let entries = r.registries.registries.get("minecraft:dialog")?;
                    entries.iter().find(|(n, _)| *n == name)?.1.clone()
                });
                match found {
                    Some(tag) => self.show_dialog(&tag),
                    None => log::warn!("Horizon: unknown dialog {id}"),
                }
            }
            tag => self.show_dialog(tag),
        }
    }

    /// `ClientboundShowDialogPacket` in play: a registry entry or the dialog.
    pub(super) fn show_play_dialog(
        &mut self,
        dialog: &horizon_protocol::packets::play::DialogHolder,
    ) {
        use horizon_protocol::packets::play::DialogHolder;
        match dialog {
            DialogHolder::Direct(tag) => self.show_dialog(tag),
            DialogHolder::Registry(id) => {
                let tag = self
                    .remote
                    .as_ref()
                    .and_then(|r| r.registries.data("minecraft:dialog", *id).cloned());
                match tag {
                    Some(tag) => self.show_dialog(&tag),
                    None => log::warn!("Horizon: unknown dialog {id}"),
                }
            }
        }
    }

    fn dialog_layout_for(&self, size: (f32, f32), scale: f32) -> Option<Layout> {
        let open = self.dialogs.open.as_ref()?;
        let base = Layout::new_with_scale(&open.dialog, &self.gui.atlas.font, size, scale);
        let lift = base.ime_lift(open.focus, open.scroll.amount, size.1, scale);
        Some(if lift > 0.0 { base.shifted(-lift) } else { base })
    }

    pub(super) fn draw_dialog(&mut self, batch: &mut HudBatch) {
        if !self.dialog_open() {
            return;
        }
        let (w, h, scale) = (batch.width, batch.height, batch.scale);
        let cursor = self.cursor;
        let mobile = ore_ui::mobile_ui_active();
        let atlas = &self.gui.atlas;
        if mobile {
            ore_ui::screen_backdrop(batch, atlas, self.player.is_some());
        } else {
            if self.player.is_none() {
                // In place of the connecting screen, on its background.
                batch.fill(atlas, 0.0, 0.0, w, h, rgba(20, 20, 20, 255));
            }
            ui::menu_background(batch, atlas, 0.0, 0.0, w, h, self.player.is_some());
        }
        if self.dialogs.warning {
            let (title, message, [disconnect, back]) = warning_texts();
            Confirm::new_with_scale(&atlas.font, (w, h), scale, &title, &message).draw_variants(
                batch,
                atlas,
                cursor,
                [&disconnect, &back],
                [ButtonVariant::Danger, ButtonVariant::Secondary],
                true,
            );
            return;
        }
        if let Some(since) = self.dialogs.waiting {
            // HeaderAndFooterLayout(33, 0) centred: the title, the button 33 below.
            let ticks = (since.elapsed().as_millis() / 50) as u32;
            let (label, visible, active) = waiting_button(ticks);
            let title = Text::translate("gui.waitingForResponse.title", &[]);
            if mobile {
                let ([px, py, pw, ph], header_h, [bx, by, bw, bh]) =
                    ore_waiting_layout((w, h), scale);
                ore_ui::panel(batch, atlas, px, py, pw, ph, true);
                ore_ui::header_bar_text(batch, atlas, px, py, pw, header_h, &title, true);
                if visible {
                    let hover = active
                        && ore_ui::rect_contains_touch(bx, by, bw, bh, cursor.0, cursor.1);
                    ore_ui::button_text(
                        batch,
                        atlas,
                        bx,
                        by,
                        bw,
                        bh,
                        &label,
                        ButtonVariant::Secondary,
                        active,
                        hover,
                        false,
                    );
                }
                return;
            }
            let top = ((h - 53.0) / 2.0).trunc();
            let tw = atlas.font.width_text(&title);
            batch.text_styled(
                atlas,
                &title,
                ((w - tw) / 2.0).trunc(),
                top + 12.0,
                u32::MAX,
                true,
            );
            if visible {
                let (bx, by) = (((w - 200.0) / 2.0).trunc(), top + 33.0);
                let hover = ui::hovered(cursor, bx, by, 200.0, 20.0);
                ui::button(batch, atlas, bx, by, 200.0, 20.0, &label, active, hover);
            }
            return;
        }
        let Some(base_layout) = self
            .dialogs
            .open
            .as_ref()
            .map(|o| Layout::new_with_scale(&o.dialog, &self.gui.atlas.font, (w, h), scale))
        else {
            return;
        };
        let Some(open) = self.dialogs.open.as_mut() else {
            return;
        };
        let [_, base_ay, _, base_ah] = base_layout.area;
        open.scroll.clamp(base_ay, base_ay + base_ah, base_layout.content);
        ensure_dialog_field_visible(open, &base_layout);
        let lift = base_layout.ime_lift(open.focus, open.scroll.amount, h, scale);
        let layout = if lift > 0.0 {
            base_layout.shifted(-lift)
        } else {
            base_layout
        };
        let atlas = &self.gui.atlas;
        let [ax, ay, aw, ah] = layout.area;
        let [wx, wy, ww, wh] = layout.warning;
        let warn_hover = if mobile {
            ore_ui::rect_contains_touch(wx, wy, ww, wh, cursor.0, cursor.1)
        } else {
            ui::hovered(cursor, wx, wy, ww, wh)
        };
        if mobile {
            let [px, py, pw, ph] = layout.panel_rect();
            ore_ui::panel(batch, atlas, px, py, pw, ph, true);
            ore_ui::header_bar_text(
                batch,
                atlas,
                px,
                py,
                pw,
                layout.header_height(),
                &open.dialog.title,
                true,
            );
            horizon_client::widgets::record("warning", layout.warning, true);
            ore_ui::icon_button(
                batch,
                atlas,
                wx,
                wy,
                ww,
                wh,
                WARNING_SPRITES[if warn_hover { 2 } else { 0 }],
                14.0,
                ButtonVariant::Secondary,
                true,
                warn_hover,
                false,
            );
        } else {
            batch.text_styled(
                atlas,
                &open.dialog.title,
                layout.title.0,
                layout.title.1,
                u32::MAX,
                true,
            );
            horizon_client::widgets::record("warning", layout.warning, true);
            batch.sprite_scaled(
                atlas,
                WARNING_SPRITES[if warn_hover { 2 } else { 0 }],
                wx,
                wy,
                ww,
                wh,
                u32::MAX,
            );
        }
        let buttons = open.dialog.buttons();
        let in_area = |y: f32| y >= ay && y < ay + ah;
        let mut tooltip = None;
        let mut start = None;
        for (part, clipped) in layout.placed(open.scroll.amount) {
            if clipped && start.is_none() {
                start = Some(batch.vertices.len());
            } else if !clipped && let Some(s) = start.take() {
                batch.clip_since(s, ax, ay, ax + aw, ay + ah);
            }
            match part {
                Part::Line(text, x, y) => {
                    let fg = if mobile {
                        ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY)
                    } else {
                        u32::MAX
                    };
                    batch.text_styled(atlas, &text, x, y, fg, true);
                }
                Part::Field { input, rect } => {
                    if let Some(Some(edit)) = open.fields.get_mut(input) {
                        [edit.x, edit.y, edit.width, edit.height] = rect;
                        edit.focused = open.focus == Some(input);
                        edit.draw(batch, atlas, None);
                    }
                }
                Part::Check { input, rect } => {
                    let [x, y, cw, ch] = rect;
                    let hover = in_area(cursor.1)
                        && if mobile {
                            ore_ui::rect_contains_touch(x, y, cw, ch, cursor.0, cursor.1)
                        } else {
                            ui::hovered(cursor, x, y, cw, ch)
                        };
                    let on = open.values.get(input) == Some(&InputValue::Bool(true));
                    let Control::Boolean { label, .. } = &open.dialog.inputs[input].control else {
                        continue;
                    };
                    horizon_client::widgets::record(&label.plain(), rect, true);
                    if mobile {
                        let bg = if on {
                            if hover {
                                ore_ui::ACCENT_GREEN_BRIGHT
                            } else {
                                ore_ui::ACCENT_GREEN
                            }
                        } else if hover {
                            ore_ui::BG_PANEL_ELEVATED
                        } else {
                            ore_ui::BG_PANEL_DARK
                        };
                        ore_ui::fill_argb(batch, atlas, x, y, BOX, BOX, bg);
                        let border = if hover {
                            ore_ui::ACCENT_GREEN_BRIGHT
                        } else {
                            ore_ui::BORDER_OUTER
                        };
                        ore_ui::border_2px(batch, atlas, x, y, BOX, BOX, border);
                        if on {
                            ore_ui::fill_argb(
                                batch,
                                atlas,
                                x + 4.0,
                                y + 4.0,
                                BOX - 8.0,
                                BOX - 8.0,
                                ore_ui::TEXT_PRIMARY,
                            );
                        }
                        batch.text_styled(
                            atlas,
                            label,
                            x + BOX + 4.0,
                            y + 4.0,
                            ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY),
                            true,
                        );
                    } else {
                        let sprite = match (on, hover) {
                            (true, true) => "gui/sprites/widget/checkbox_selected_highlighted",
                            (true, false) => "gui/sprites/widget/checkbox_selected",
                            (false, true) => "gui/sprites/widget/checkbox_highlighted",
                            (false, false) => "gui/sprites/widget/checkbox",
                        };
                        batch.sprite_scaled(atlas, sprite, x, y, BOX, BOX, u32::MAX);
                        batch.text_styled(
                            atlas,
                            label,
                            x + BOX + 4.0,
                            y + 4.0,
                            rgba(224, 224, 224, 255),
                            true,
                        );
                    }
                }
                Part::Button { index, rect } => {
                    let [x, y, bw, bh] = rect;
                    let b = buttons[index];
                    if mobile {
                        let hover = (!clipped || in_area(cursor.1))
                            && ore_ui::rect_contains_touch(x, y, bw, bh, cursor.0, cursor.1);
                        let variant = dialog_button_variant(&open.dialog.kind, index);
                        ore_ui::button_text(
                            batch, atlas, x, y, bw, bh, &b.label, variant, true, hover, false,
                        );
                        if hover && let Some(t) = &b.tooltip {
                            tooltip = Some(t.clone());
                        }
                    } else {
                        let hover =
                            (!clipped || in_area(cursor.1)) && ui::hovered(cursor, x, y, bw, bh);
                        ui::button(batch, atlas, x, y, bw, bh, &b.label, true, hover);
                        if hover && let Some(t) = &b.tooltip {
                            tooltip = Some(t.clone());
                        }
                    }
                }
            }
        }
        if let Some(s) = start {
            batch.clip_since(s, ax, ay, ax + aw, ay + ah);
        }
        if layout.content > ah {
            if mobile {
                ore_ui::scrollbar(
                    batch,
                    atlas,
                    ax + aw - 6.0,
                    ay,
                    ay + ah,
                    layout.content,
                    open.scroll.amount,
                    6.0,
                );
            } else {
                ui::scrollbar(
                    batch,
                    atlas,
                    ax + aw - 6.0,
                    ay,
                    ay + ah,
                    layout.content,
                    open.scroll.amount,
                );
            }
        }
        if warn_hover {
            tooltip = Some(Text::translate("menu.custom_screen_info.tooltip", &[]));
        }
        if let Some(t) = tooltip {
            let lines: Vec<Text> = atlas
                .font
                .split_lines(&t, 170.0)
                .into_iter()
                .map(|l| l.0)
                .collect();
            if mobile {
                ore_ui::tooltip_card(batch, atlas, &lines, cursor);
            } else {
                ui::tooltip(batch, atlas, &lines, cursor);
            }
        }
    }

    /// A left click on a dialog screen.
    pub(super) fn dialog_click(&mut self) -> Result<()> {
        let cursor = self.cursor;
        let b = self.gui_scale().unwrap_or_else(|| HudBatch::new([1280, 720]));
        let (w, h, scale) = (b.width, b.height, b.scale);
        let mobile = ore_ui::mobile_ui_active();
        if self.dialogs.warning {
            let (title, message, _) = warning_texts();
            let answer =
                Confirm::new_with_scale(&self.gui.atlas.font, (w, h), scale, &title, &message)
                    .answer_at(cursor);
            match answer {
                Some(true) => {
                    self.audio.play_button_click();
                    let reason = Text::translate("menu.custom_screen_info.disconnect", &[]);
                    return self.leave_server(Some(reason.plain()));
                }
                Some(false) => {
                    self.audio.play_button_click();
                    self.dialogs.warning = false;
                    if !self.dialog_open() {
                        self.dialog_closed();
                    }
                }
                None => {}
            }
            return Ok(());
        }
        if let Some(since) = self.dialogs.waiting {
            let active = waiting_button((since.elapsed().as_millis() / 50) as u32).2;
            let hit = if mobile {
                let (_, _, [bx, by, bw, bh]) = ore_waiting_layout((w, h), scale);
                active && ore_ui::rect_contains_touch(bx, by, bw, bh, cursor.0, cursor.1)
            } else {
                let (bx, by) = (
                    ((w - 200.0) / 2.0).trunc(),
                    ((h - 53.0) / 2.0).trunc() + 33.0,
                );
                active && ui::hovered(cursor, bx, by, 200.0, 20.0)
            };
            if hit {
                self.audio.play_button_click();
                self.dialogs.waiting = None;
                self.dialog_closed();
            }
            return Ok(());
        }
        let Some(layout) = self.dialog_layout_for((w, h), scale) else {
            return Ok(());
        };
        let hit_rect = |x: f32, y: f32, rw: f32, rh: f32| {
            if mobile {
                ore_ui::rect_contains_touch(x, y, rw, rh, cursor.0, cursor.1)
            } else {
                ui::hovered(cursor, x, y, rw, rh)
            }
        };
        let [wx, wy, ww, wh] = layout.warning;
        if hit_rect(wx, wy, ww, wh) {
            self.audio.play_button_click();
            self.dialogs.warning = true;
            return Ok(());
        }
        let Some(open) = self.dialogs.open.as_mut() else {
            return Ok(());
        };
        let [_, ay, _, ah] = layout.area;
        let mut action = None;
        open.focus = None;
        for (part, clipped) in layout.placed(open.scroll.amount) {
            if clipped && !(cursor.1 >= ay && cursor.1 < ay + ah) {
                continue;
            }
            match part {
                Part::Field {
                    input,
                    rect: [x, y, fw, fh],
                } if hit_rect(x, y, fw, fh) => {
                    open.focus = Some(input);
                    if let Some(Some(edit)) = open.fields.get_mut(input) {
                        [edit.x, edit.y, edit.width, edit.height] = [x, y, fw, fh];
                        edit.focused = true;
                        edit.reset_blink();
                        edit.click(&self.gui.atlas, cursor.0, false, false);
                    }
                }
                Part::Check {
                    input,
                    rect: [x, y, cw, ch],
                } if hit_rect(x, y, cw, ch) => {
                    if let Some(InputValue::Bool(b)) = open.values.get_mut(input) {
                        *b = !*b;
                    }
                    action = Some(None);
                }
                Part::Button {
                    index,
                    rect: [x, y, bw, bh],
                } if hit_rect(x, y, bw, bh) => {
                    action = Some(Some(index));
                }
                _ => {}
            }
        }
        let Some(action) = action else {
            return Ok(());
        };
        self.audio.play_button_click();
        let Some(index) = action else {
            return Ok(());
        };
        let Some(open) = self.dialogs.open.as_mut() else {
            return Ok(());
        };
        Self::dialog_values(open);
        let d = &open.dialog;
        let click = d.buttons()[index]
            .action
            .as_ref()
            .and_then(|a| a.click(&d.inputs, &open.values));
        let after = d.after_action;
        self.run_dialog_action(click, after)
    }

    /// The mouse wheel over a dialog: its body scrolls 10 a step.
    pub(super) fn dialog_scroll(&mut self, delta: f32) {
        let b = self.gui_scale().unwrap_or_else(|| HudBatch::new([1280, 720]));
        let Some(layout) = self.dialog_layout_for((b.width, b.height), b.scale) else {
            return;
        };
        if let Some(open) = self.dialogs.open.as_mut() {
            let [_, ay, _, ah] = layout.area;
            open.scroll.wheel(delta, 10.0, ay, ay + ah, layout.content);
        }
    }

    /// A key pressed on a dialog screen: Escape closes what allows it, Tab
    /// moves between the text inputs, the rest goes to the focused one
    /// (`shortcut`: the press as an edit shortcut; `text`: what it types).
    pub(super) fn dialog_key(
        &mut self,
        key: KeyCode,
        shortcut: Option<EditShortcut>,
        text: Option<&str>,
    ) -> Result<()> {
        let escape = key == KeyCode::Escape;
        if self.dialogs.warning {
            if escape {
                self.dialogs.warning = false;
                if !self.dialog_open() {
                    self.dialog_closed();
                }
            }
            return Ok(());
        }
        if let Some(since) = self.dialogs.waiting {
            // shouldCloseOnEsc: once Back works.
            if escape && waiting_button((since.elapsed().as_millis() / 50) as u32).2 {
                self.dialogs.waiting = None;
                self.dialog_closed();
            }
            return Ok(());
        }
        let ctrl = self.modifiers.control_key() || self.modifiers.super_key();
        let shift = self.modifiers.shift_key();
        let Some(open) = self.dialogs.open.as_mut() else {
            return Ok(());
        };
        if escape {
            if !open.dialog.can_close_with_escape {
                return Ok(());
            }
            // onClose: the cancel action, and the screen closes.
            Self::dialog_values(open);
            let d = &open.dialog;
            let click = d.on_cancel().and_then(|a| a.click(&d.inputs, &open.values));
            return self.run_dialog_action(click, AfterAction::Close);
        }
        if key == KeyCode::Tab {
            let texts: Vec<usize> = (0..open.fields.len())
                .filter(|&i| open.fields[i].is_some())
                .collect();
            if !texts.is_empty() {
                let at = open.focus.and_then(|f| texts.iter().position(|&i| i == f));
                let next = match at {
                    None if shift => texts.len() - 1,
                    None => 0,
                    Some(p) if shift => (p + texts.len() - 1) % texts.len(),
                    Some(p) => (p + 1) % texts.len(),
                };
                open.focus = Some(texts[next]);
            }
            return Ok(());
        }
        let Some(Some(edit)) = open.focus.and_then(|f| open.fields.get_mut(f)) else {
            return Ok(());
        };
        if let Some(shortcut) = shortcut {
            edit.shortcut(shortcut, &mut self.clipboard);
            return Ok(());
        }
        if edit.key(key, ctrl, shift) {
            return Ok(());
        }
        let typed: String = text
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_control())
            .collect();
        if !typed.is_empty() {
            edit.insert_text(&typed);
        }
        Ok(())
    }

    /// `type TEXT` with a dialog open: into the focused text input, or the
    /// first one.
    pub(super) fn dialog_type(&mut self, text: &str) -> bool {
        let Some(open) = self.dialogs.open.as_mut() else {
            return false;
        };
        let focus = open
            .focus
            .or_else(|| open.fields.iter().position(Option::is_some));
        let Some(Some(edit)) = focus.and_then(|f| open.fields.get_mut(f)) else {
            return false;
        };
        open.focus = focus;
        edit.insert_text(text);
        true
    }

    /// What `state` reports: the open dialog and its values, or the waiting
    /// and warning screens.
    pub(super) fn dialog_status(&self) -> serde_json::Value {
        let d = &self.dialogs;
        let screen = if d.warning {
            Some("warning")
        } else if d.waiting.is_some() {
            Some("waiting_for_response")
        } else {
            None
        };
        let open = d.open.as_ref().map(|open| {
            let mut values = open.values.clone();
            for (value, field) in values.iter_mut().zip(&open.fields) {
                if let Some(f) = field {
                    *value = InputValue::Text(f.value.clone());
                }
            }
            open.dialog.json(&values)
        });
        serde_json::json!({ "open": open, "screen": screen })
    }
}
