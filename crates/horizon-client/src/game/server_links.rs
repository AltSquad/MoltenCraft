//! `ServerLinksDialogScreen`: the pause menu's "Server Links..." button opens
//! the `minecraft:server_links` dialog (the `pause_screen_additions` tag's
//! fallback when a server sent ClientboundServerLinksPacket): a scrollable
//! list of the server's links, each opened through `ConfirmLinkScreen`
//! (Screen.clickUrlAction), and the `dialog/warning_button`'s
//! DialogScreen.WarningScreen ("Note about custom screens").
//! https://mcsrc.dev/2/26.3/net/minecraft/client/gui/screens/dialog/ServerLinksDialogScreen
use super::{Game, Screen, packs::open_uri};
use horizon_client::{
    Result,
    clipboard::Clipboard,
    hud::HudBatch,
    ore_ui::{self, ButtonVariant},
    text::Text,
    ui,
};
use horizon_protocol::packets::configuration::{ServerLink, ServerLinkKind};

/// HeaderAndFooterLayout's header and footer heights; the content wants to
/// start 30 pixels under the header (its `CONTENTS_MARGIN_TOP`).
const HEADER: f32 = 33.0;
const FOOTER: f32 = 33.0;
const CONTENT_TOP: f32 = HEADER + 30.0;
/// `server_links.json`: `columns` 1, `button_width` 310, `exit_action`'s 200.
const LINK_WIDTH: f32 = 310.0;
/// packControlsIntoColumns: rowSpacing 2 under the 20-pixel buttons.
const ROW: f32 = 22.0;
/// ScrollableLayout's BOTH reserve (scrollbarSpacing 4 + SCROLLBAR_WIDTH 6).
const SCROLL_RESERVE: f32 = 10.0;
/// DialogScreen's `dialog/warning_button` ImageButton.
const WARNING_BUTTON: f32 = 20.0;

/// The ServerLinks screen's state: ScrollableLayout's scroll and the link
/// ConfirmLinkScreen is asking about (`Screen::ConfirmLink`).
#[derive(Default)]
pub(super) struct LinksUi {
    pub scroll: f32,
    pub confirm: Option<String>,
}

/// `Util.parseAndValidateUntrustedUri`: an absolute `http`/`https` URI
/// (java.net.URI's scheme then the allowlist; whitespace-free).
pub(super) fn valid_untrusted_uri(uri: &str) -> bool {
    let Some(colon) = uri.find(':') else {
        return false;
    };
    let scheme = &uri[..colon];
    let mut chars = scheme.chars();
    if !chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        || !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
        return false;
    }
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https") {
        return false;
    }
    !uri.chars().any(|c| c.is_control() || c == ' ')
}
/// `ClientCommonPacketListenerImpl.handleServerLinks`: keep only the links
/// that validate, warning about the dropped ones.
pub(super) fn trusted(links: Vec<ServerLink>) -> Vec<ServerLink> {
    links
        .into_iter()
        .filter(|l| {
            let ok = valid_untrusted_uri(&l.link);
            if !ok {
                log::warn!("Horizon: server sent an invalid link: {}", l.link);
            }
            ok
        })
        .collect()
}
/// `ServerLinks.Entry.displayName`: `known_server_link.<name>` for a known
/// type (ByIdMap.ZERO reads unknown ids as `report_bug`), the component else.
fn link_label(link: &ServerLink) -> Text {
    const KNOWN: [&str; 10] = [
        "report_bug",
        "community_guidelines",
        "support",
        "status",
        "feedback",
        "community",
        "website",
        "forums",
        "news",
        "announcements",
    ];
    match &link.kind {
        ServerLinkKind::Known(id) => Text::translate(
            &format!(
                "known_server_link.{}",
                KNOWN.get(*id as usize).copied().unwrap_or(KNOWN[0])
            ),
            &[],
        ),
        ServerLinkKind::Custom(tag) => {
            horizon_client::scoreboard::comp_text(&horizon_client::scoreboard::tag_to_json(tag))
        }
    }
}

/// The scrolled column of link buttons: content height and, for a list that
/// fits, the `HeaderAndFooterLayout` contents frame's top.
fn list_height(n: usize) -> f32 {
    n as f32 * ROW - 2.0
}
fn list_top(h: f32, n: usize) -> f32 {
    CONTENT_TOP.min(h - FOOTER - list_height(n).min(h - HEADER - FOOTER))
}
fn scroll_limit(h: f32, n: usize) -> f32 {
    (list_height(n) - (h - HEADER - FOOTER)).max(0.0)
}

/// `ServerLinksScreen`'s buttons as (x, y) over the scrolled content, and the
/// footer `Back` button's corner. `top` includes the scroll.
fn link_buttons(w: f32, top: f32, n: usize) -> Vec<(f32, f32)> {
    let x = ((w - LINK_WIDTH - 2.0 * SCROLL_RESERVE) / 2.0 + SCROLL_RESERVE).floor();
    (0..n).map(|i| (x, top + i as f32 * ROW)).collect()
}
/// The warning button beside the title (DialogScreen's title row: 10 pixels
/// apart), clamped onto the screen (makeSureWarningButtonIsInBounds).
fn warning_button(w: f32, h: f32, title_width: f32) -> (f32, f32) {
    let x = ((w - title_width - 30.0) / 2.0).floor() + title_width + 10.0;
    let y = ((HEADER - WARNING_BUTTON) / 2.0).floor();
    if x < 0.0 || y < 0.0 || x > w - WARNING_BUTTON || y > h - WARNING_BUTTON {
        (0.0f32.max(w - 40.0), 5.0f32.min(h))
    } else {
        (x, y)
    }
}
fn back_button(w: f32, h: f32) -> (f32, f32) {
    (
        ((w - 200.0) / 2.0).floor(),
        h - FOOTER + ((FOOTER - 20.0) / 2.0).floor(),
    )
}

/// Ore UI mobile layout metrics for Server Links, Confirm Link, and Dialog Warning.
const ORE_LINKS_HEADER_H: f32 = 26.0;
const ORE_LINKS_FOOTER_H: f32 = 34.0;
const ORE_LINK_BTN_H: f32 = 22.0;
const ORE_LINK_ROW: f32 = 26.0;

struct OreLinksLayout {
    panel: [f32; 4],
    warning: [f32; 4],
    list_top: f32,
    list_bottom: f32,
    link_x: f32,
    link_w: f32,
    bar_x: f32,
    content_h: f32,
    back: [f32; 4],
}

fn ore_links_layout(w: f32, h: f32, scale: f32, n: usize) -> OreLinksLayout {
    let insets = ore_ui::safe_insets_gui(scale);
    let [cx, cy, cw, ch] = insets.content_rect(w, h);
    let panel_w = (cw - 16.0).min(336.0).max(200.0);
    let panel_h = (ch - 12.0).min(264.0).max(150.0);
    let px = (cx + (cw - panel_w) * 0.5).floor();
    let py = (cy + (ch - panel_h) * 0.5).floor();
    let warning = [px + panel_w - 24.0, py + 3.0, 20.0, 20.0];
    let list_top = py + ORE_LINKS_HEADER_H + 6.0;
    let list_bottom = py + panel_h - ORE_LINKS_FOOTER_H - 4.0;
    let link_x = px + 10.0;
    let link_w = panel_w - 28.0;
    let bar_x = px + panel_w - 10.0;
    let content_h = if n == 0 {
        0.0
    } else {
        n as f32 * ORE_LINK_ROW + 4.0
    };
    let back_w = (panel_w - 24.0).min(180.0);
    let back = [
        (px + (panel_w - back_w) * 0.5).floor(),
        (py + panel_h - ORE_LINKS_FOOTER_H + (ORE_LINKS_FOOTER_H - ORE_LINK_BTN_H) * 0.5).floor(),
        back_w,
        ORE_LINK_BTN_H,
    ];
    OreLinksLayout {
        panel: [px, py, panel_w, panel_h],
        warning,
        list_top,
        list_bottom,
        link_x,
        link_w,
        bar_x,
        content_h,
        back,
    }
}

struct OreConfirmLinkLayout {
    panel: [f32; 4],
    title: Text,
    well: [f32; 4],
    url_lines: Vec<(Text, f32, f32)>,
    warn_lines: Vec<(Text, f32, f32)>,
    buttons: [([f32; 4], &'static str, ButtonVariant); 3],
}

fn ore_confirm_link_layout(
    atlas: &horizon_client::hud::HudAtlas,
    (w, h): (f32, f32),
    scale: f32,
    url: &str,
) -> OreConfirmLinkLayout {
    let insets = ore_ui::safe_insets_gui(scale);
    let [cx, cy, cw, ch] = insets.content_rect(w, h);
    let panel_w = (cw - 16.0).min(336.0).max(210.0);
    let inner_w = panel_w - 20.0;
    let text_w = (inner_w - 12.0).max(80.0);
    let title = Text::translate("chat.link.confirm", &[]);
    let url_raw: Vec<Text> = atlas
        .font
        .split_lines(&Text::literal(url.to_owned()), text_w)
        .into_iter()
        .take(4)
        .map(|(l, _)| l)
        .collect();
    let warn_raw: Vec<Text> = atlas
        .font
        .split_lines(
            &Text::translate("chat.link.warning", &[]).with_color(0xFF6B6B),
            inner_w,
        )
        .into_iter()
        .take(4)
        .map(|(l, _)| l)
        .collect();
    let well_h = (10.0 * url_raw.len().max(1) as f32 + 10.0).max(24.0);
    let warn_h = 10.0 * warn_raw.len() as f32;
    let btn_h = 24.0;
    let panel_h = (ORE_LINKS_HEADER_H + 10.0 + well_h + 8.0 + warn_h + 12.0 + btn_h + 10.0)
        .min((ch - 12.0).max(ORE_LINKS_HEADER_H + btn_h + 64.0));
    let px = (cx + (cw - panel_w) * 0.5).floor();
    let py = (cy + (ch - panel_h) * 0.5).floor();
    let mid = px + (panel_w * 0.5).floor();
    let well_y = py + ORE_LINKS_HEADER_H + 8.0;
    let url_lines = url_raw
        .into_iter()
        .enumerate()
        .map(|(i, line)| {
            let x = mid - (atlas.font.width_text(&line) * 0.5).trunc();
            (line, x, well_y + 6.0 + 10.0 * i as f32)
        })
        .collect();
    let warn_y = well_y + well_h + 8.0;
    let warn_lines = warn_raw
        .into_iter()
        .enumerate()
        .map(|(i, line)| {
            let x = mid - (atlas.font.width_text(&line) * 0.5).trunc();
            (line, x, warn_y + 10.0 * i as f32)
        })
        .collect();
    let gap = 6.0;
    let btn_w = ((inner_w - gap * 2.0) / 3.0).floor().max(54.0);
    let row_w = btn_w * 3.0 + gap * 2.0;
    let bx = (px + (panel_w - row_w) * 0.5).floor();
    let by = (py + panel_h - btn_h - 10.0).floor();
    OreConfirmLinkLayout {
        panel: [px, py, panel_w, panel_h],
        title,
        well: [px + 10.0, well_y, inner_w, well_h],
        url_lines,
        warn_lines,
        buttons: [
            ([bx, by, btn_w, btn_h], "gui.yes", ButtonVariant::Primary),
            (
                [bx + btn_w + gap, by, btn_w, btn_h],
                "gui.copy_link_to_clipboard",
                ButtonVariant::Secondary,
            ),
            (
                [bx + (btn_w + gap) * 2.0, by, btn_w, btn_h],
                "gui.no",
                ButtonVariant::Secondary,
            ),
        ],
    }
}

struct OreDialogWarningLayout {
    panel: [f32; 4],
    title: Text,
    lines: Vec<(Text, f32, f32)>,
    buttons: [[f32; 4]; 2],
}

fn ore_dialog_warning_layout(
    atlas: &horizon_client::hud::HudAtlas,
    (w, h): (f32, f32),
    scale: f32,
) -> OreDialogWarningLayout {
    let insets = ore_ui::safe_insets_gui(scale);
    let [cx, cy, cw, ch] = insets.content_rect(w, h);
    let panel_w = (cw - 20.0).min(320.0).max(200.0);
    let title = Text::translate("menu.custom_screen_info.title", &[]);
    let msg_raw: Vec<Text> = atlas
        .font
        .split_lines(
            &Text::translate("menu.custom_screen_info.contents", &[]),
            (panel_w - 24.0).max(80.0),
        )
        .into_iter()
        .take(12)
        .map(|(l, _)| l)
        .collect();
    let msg_h = 10.0 * msg_raw.len() as f32;
    let btn_h = 24.0;
    let panel_h = (ORE_LINKS_HEADER_H + 14.0 + msg_h + 14.0 + btn_h + 10.0)
        .min((ch - 12.0).max(ORE_LINKS_HEADER_H + btn_h + 44.0));
    let px = (cx + (cw - panel_w) * 0.5).floor();
    let py = (cy + (ch - panel_h) * 0.5).floor();
    let mid = px + (panel_w * 0.5).floor();
    let lines = msg_raw
        .into_iter()
        .enumerate()
        .map(|(i, line)| {
            let x = mid - (atlas.font.width_text(&line) * 0.5).trunc();
            (line, x, py + ORE_LINKS_HEADER_H + 12.0 + 10.0 * i as f32)
        })
        .collect();
    let gap = 8.0;
    let btn_w = ((panel_w - 20.0 - gap) * 0.5).floor().min(144.0).max(68.0);
    let bx = (px + (panel_w - (btn_w * 2.0 + gap)) * 0.5).floor();
    let by = (py + panel_h - btn_h - 10.0).floor();
    OreDialogWarningLayout {
        panel: [px, py, panel_w, panel_h],
        title,
        lines,
        buttons: [[bx, by, btn_w, btn_h], [bx + btn_w + gap, by, btn_w, btn_h]],
    }
}

impl Game<'_> {
    /// `connection.serverLinks()`: the links the open server sent (empty for
    /// a world without a connection or one that sent none).
    pub(super) fn server_links(&self) -> &[ServerLink] {
        self.remote
            .as_ref()
            .map_or(&[], |r| r.server_links.as_slice())
    }
    /// DialogScreen over the pause menu: `menu.server_links.title`, the
    /// scrollable link buttons and `gui.back` in the footer.
    pub(super) fn draw_server_links(&mut self, batch: &mut HudBatch) {
        let atlas = &self.gui.atlas;
        let (w, h) = (batch.width, batch.height);
        let links = self.server_links().to_vec();
        if ore_ui::mobile_ui_active() {
            ore_ui::screen_backdrop(batch, atlas, true);
            let l = ore_links_layout(w, h, batch.scale, links.len());
            let limit = (l.content_h - (l.list_bottom - l.list_top)).max(0.0);
            self.links_ui.scroll = self.links_ui.scroll.clamp(0.0, limit);
            let [px, py, pw, ph] = l.panel;
            ore_ui::panel(batch, atlas, px, py, pw, ph, true);
            ore_ui::header_bar_text(
                batch,
                atlas,
                px,
                py,
                pw,
                ORE_LINKS_HEADER_H,
                &Text::translate("menu.server_links.title", &[]),
                true,
            );
            let [wx, wy, ww, wh] = l.warning;
            let warn_hover =
                ore_ui::rect_contains_touch(wx, wy, ww, wh, self.cursor.0, self.cursor.1);
            horizon_client::widgets::record("menu.custom_screen_info.tooltip", l.warning, true);
            ore_ui::icon_button(
                batch,
                atlas,
                wx,
                wy,
                ww,
                wh,
                if warn_hover {
                    "gui/sprites/dialog/warning_button_highlighted"
                } else {
                    "gui/sprites/dialog/warning_button"
                },
                14.0,
                ButtonVariant::Secondary,
                true,
                warn_hover,
                false,
            );
            ore_ui::inset_well(
                batch,
                atlas,
                px + 6.0,
                l.list_top,
                pw - 12.0,
                (l.list_bottom - l.list_top).max(0.0),
            );
            let first = batch.vertices.len();
            let inside = self.cursor.1 >= l.list_top && self.cursor.1 < l.list_bottom;
            let top = l.list_top + 4.0 - self.links_ui.scroll.trunc();
            for (i, link) in links.iter().enumerate() {
                let y = top + i as f32 * ORE_LINK_ROW;
                if y + ORE_LINK_BTN_H < l.list_top || y > l.list_bottom {
                    continue;
                }
                let hover = inside
                    && ore_ui::rect_contains_touch(
                        l.link_x,
                        y,
                        l.link_w,
                        ORE_LINK_BTN_H,
                        self.cursor.0,
                        self.cursor.1,
                    );
                ore_ui::button_text(
                    batch,
                    atlas,
                    l.link_x,
                    y,
                    l.link_w,
                    ORE_LINK_BTN_H,
                    &link_label(link),
                    ButtonVariant::Secondary,
                    true,
                    hover,
                    false,
                );
            }
            batch.clip_since(
                first,
                px + 8.0,
                l.list_top + 2.0,
                px + pw - 8.0,
                l.list_bottom - 2.0,
            );
            ore_ui::scrollbar(
                batch,
                atlas,
                l.bar_x,
                l.list_top + 2.0,
                l.list_bottom - 2.0,
                l.content_h,
                self.links_ui.scroll.trunc(),
                6.0,
            );
            let [bx, by, bw, bh] = l.back;
            let back_hover =
                ore_ui::rect_contains_touch(bx, by, bw, bh, self.cursor.0, self.cursor.1);
            ore_ui::button_text(
                batch,
                atlas,
                bx,
                by,
                bw,
                bh,
                &Text::translate("gui.back", &[]),
                ButtonVariant::Secondary,
                true,
                back_hover,
                false,
            );
            if warn_hover {
                ore_ui::tooltip_card(
                    batch,
                    atlas,
                    &[Text::translate("menu.custom_screen_info.tooltip", &[])],
                    self.cursor,
                );
            }
            return;
        }
        ui::menu_background(batch, atlas, 0.0, 0.0, w, h, true);
        self.links_ui.scroll = self
            .links_ui
            .scroll
            .clamp(0.0, scroll_limit(h, links.len()));
        let top = list_top(h, links.len()) - self.links_ui.scroll.trunc();
        // The title row: the title, then 10 pixels on the warning button.
        let title = Text::translate("menu.server_links.title", &[]);
        let tw = atlas.font.width_text(&title);
        let tx = ((w - tw - 30.0) / 2.0).floor();
        batch.text_styled(atlas, &title, tx, 12.0, u32::MAX, true);
        let (wx, wy) = warning_button(w, h, tw);
        let wh = ui::hovered(self.cursor, wx, wy, WARNING_BUTTON, WARNING_BUTTON);
        horizon_client::widgets::record(
            "menu.custom_screen_info.tooltip",
            [wx, wy, WARNING_BUTTON, WARNING_BUTTON],
            true,
        );
        batch.sprite_scaled(
            atlas,
            if wh {
                "gui/sprites/dialog/warning_button_highlighted"
            } else {
                "gui/sprites/dialog/warning_button"
            },
            wx,
            wy,
            WARNING_BUTTON,
            WARNING_BUTTON,
            u32::MAX,
        );
        let first = batch.vertices.len();
        let inside = self.cursor.1 >= HEADER && self.cursor.1 < h - FOOTER;
        for (link, (x, y)) in links.iter().zip(link_buttons(w, top, links.len())) {
            let hover = inside && ui::hovered(self.cursor, x, y, LINK_WIDTH, 20.0);
            ui::button(
                batch,
                atlas,
                x,
                y,
                LINK_WIDTH,
                20.0,
                &link_label(link),
                true,
                hover,
            );
        }
        batch.clip_since(first, 0.0, HEADER, w, h - FOOTER);
        ui::scrollbar(
            batch,
            atlas,
            (w / 2.0).floor() + 155.0 + 4.0,
            HEADER,
            h - FOOTER,
            list_height(links.len()),
            self.links_ui.scroll.trunc(),
        );
        let (bx, by) = back_button(w, h);
        let hover = ui::hovered(self.cursor, bx, by, 200.0, 20.0);
        ui::button(
            batch,
            atlas,
            bx,
            by,
            200.0,
            20.0,
            &Text::translate("gui.back", &[]),
            true,
            hover,
        );
        if wh {
            ui::tooltip(
                batch,
                atlas,
                &[Text::translate("menu.custom_screen_info.tooltip", &[])],
                self.cursor,
            );
        }
    }
    /// A click on `Screen::ServerLinks`: a link, the warning button or Back.
    pub(super) fn server_links_click(&mut self) -> Result<()> {
        let b = self.gui_scale().unwrap_or_else(|| HudBatch::new([1280, 720]));
        let (w, h, scale) = (b.width, b.height, b.scale);
        let links = self.server_links().to_vec();
        if ore_ui::mobile_ui_active() {
            let l = ore_links_layout(w, h, scale, links.len());
            let inside = self.cursor.1 >= l.list_top && self.cursor.1 < l.list_bottom;
            let top = l.list_top + 4.0 - self.links_ui.scroll.trunc();
            if inside
                && let Some(i) = (0..links.len()).find(|&i| {
                    let y = top + i as f32 * ORE_LINK_ROW;
                    ore_ui::rect_contains_touch(
                        l.link_x,
                        y,
                        l.link_w,
                        ORE_LINK_BTN_H,
                        self.cursor.0,
                        self.cursor.1,
                    )
                })
            {
                self.audio.play_button_click();
                self.click_link(&links[i].link);
                return Ok(());
            }
            if ore_ui::rect_contains_touch(
                l.warning[0],
                l.warning[1],
                l.warning[2],
                l.warning[3],
                self.cursor.0,
                self.cursor.1,
            ) {
                self.audio.play_button_click();
                self.screen = Screen::DialogWarning;
                return Ok(());
            }
            if ore_ui::rect_contains_touch(
                l.back[0],
                l.back[1],
                l.back[2],
                l.back[3],
                self.cursor.0,
                self.cursor.1,
            ) {
                self.audio.play_button_click();
                self.screen = Screen::Paused;
            }
            return Ok(());
        }
        let top = list_top(h, links.len()) - self.links_ui.scroll.trunc();
        let inside = self.cursor.1 >= HEADER && self.cursor.1 < h - FOOTER;
        if inside
            && let Some(i) = link_buttons(w, top, links.len())
                .iter()
                .position(|(x, y)| ui::hovered(self.cursor, *x, *y, LINK_WIDTH, 20.0))
        {
            self.audio.play_button_click();
            self.click_link(&links[i].link);
            return Ok(());
        }
        let title = Text::translate("menu.server_links.title", &[]);
        let tw = self.gui.atlas.font.width_text(&title);
        let (wx, wy) = warning_button(w, h, tw);
        if ui::hovered(self.cursor, wx, wy, WARNING_BUTTON, WARNING_BUTTON) {
            self.audio.play_button_click();
            self.screen = Screen::DialogWarning;
            return Ok(());
        }
        let (bx, by) = back_button(w, h);
        if ui::hovered(self.cursor, bx, by, 200.0, 20.0) {
            self.audio.play_button_click();
            self.screen = Screen::Paused;
        }
        Ok(())
    }
    /// `Screen.clickUrlAction`: "Web Links" off ignores the click; "Prompt on
    /// Links" asks with ConfirmLinkScreen, else the browser opens directly.
    fn click_link(&mut self, url: &str) {
        if !self.settings.chat_links {
            return;
        }
        if self.settings.chat_links_prompt {
            self.links_ui.confirm = Some(url.to_owned());
            self.screen = Screen::ConfirmLink;
        } else {
            open_uri(url);
        }
    }
    /// `ScrollableLayout`'s mouse wheel over the links.
    pub(super) fn server_links_scroll(&mut self, delta: f32) {
        let b = self.gui_scale().unwrap_or_else(|| HudBatch::new([1280, 720]));
        let limit = if ore_ui::mobile_ui_active() {
            let l = ore_links_layout(b.width, b.height, b.scale, self.server_links().len());
            (l.content_h - (l.list_bottom - l.list_top)).max(0.0)
        } else {
            scroll_limit(b.height, self.server_links().len())
        };
        self.links_ui.scroll = (self.links_ui.scroll - delta * 10.0).clamp(0.0, limit);
    }
    /// `ConfirmLinkScreen` (untrusted): "Are you sure you want to open the
    /// following website?", the link, the red warning, and Yes / Copy Link to
    /// Clipboard / No.
    pub(super) fn draw_confirm_link(&mut self, batch: &mut HudBatch) {
        let atlas = &self.gui.atlas;
        let (w, h) = (batch.width, batch.height);
        let url = self.links_ui.confirm.clone().unwrap_or_default();
        if ore_ui::mobile_ui_active() {
            ore_ui::screen_backdrop(batch, atlas, true);
            let l = ore_confirm_link_layout(atlas, (w, h), batch.scale, &url);
            let [px, py, pw, ph] = l.panel;
            ore_ui::panel(batch, atlas, px, py, pw, ph, true);
            ore_ui::header_bar_text(batch, atlas, px, py, pw, ORE_LINKS_HEADER_H, &l.title, true);
            let [wx, wy, ww, wh] = l.well;
            ore_ui::inset_well(batch, atlas, wx, wy, ww, wh);
            let first = batch.vertices.len();
            let fg = ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY);
            for (line, x, y) in &l.url_lines {
                batch.text_styled(atlas, line, *x, *y, fg, true);
            }
            batch.clip_since(first, wx + 4.0, wy + 2.0, wx + ww - 4.0, wy + wh - 2.0);
            for (line, x, y) in &l.warn_lines {
                batch.text_styled(
                    atlas,
                    line,
                    *x,
                    *y,
                    ore_ui::argb_to_abgr(ore_ui::TEXT_DANGER),
                    true,
                );
            }
            for ([bx, by, bw, bh], key, variant) in l.buttons {
                let hover =
                    ore_ui::rect_contains_touch(bx, by, bw, bh, self.cursor.0, self.cursor.1);
                ore_ui::button_text(
                    batch,
                    atlas,
                    bx,
                    by,
                    bw,
                    bh,
                    &Text::translate(key, &[]),
                    variant,
                    true,
                    hover,
                    false,
                );
            }
            return;
        }
        ui::menu_background(batch, atlas, 0.0, 0.0, w, h, true);
        let layout = confirm_link_layout(atlas, (w, h), &url);
        for (line, x, y) in &layout.lines {
            batch.text_styled(atlas, line, *x, *y, u32::MAX, true);
        }
        let labels = ["gui.yes", "gui.copy_link_to_clipboard", "gui.no"];
        for ((x, y), key) in layout.buttons.iter().zip(labels) {
            let hover = ui::hovered(self.cursor, *x, *y, 100.0, 20.0);
            ui::button(
                batch,
                atlas,
                *x,
                *y,
                100.0,
                20.0,
                &Text::translate(key, &[]),
                true,
                hover,
            );
        }
    }
    /// ConfirmLinkScreen's answer: yes opens the browser, the middle button
    /// copies the link, no closes; all return to Server Links.
    pub(super) fn confirm_link_click(&mut self) {
        let b = self.gui_scale().unwrap_or_else(|| HudBatch::new([1280, 720]));
        let (w, h, scale) = (b.width, b.height, b.scale);
        let url = self.links_ui.confirm.clone().unwrap_or_default();
        let hit = if ore_ui::mobile_ui_active() {
            let l = ore_confirm_link_layout(&self.gui.atlas, (w, h), scale, &url);
            l.buttons.iter().position(|([bx, by, bw, bh], _, _)| {
                ore_ui::rect_contains_touch(*bx, *by, *bw, *bh, self.cursor.0, self.cursor.1)
            })
        } else {
            let layout = confirm_link_layout(&self.gui.atlas, (w, h), &url);
            layout
                .buttons
                .iter()
                .position(|(x, y)| ui::hovered(self.cursor, *x, *y, 100.0, 20.0))
        };
        if let Some(i) = hit {
            self.audio.play_button_click();
            match i {
                0 => open_uri(&url),
                1 => {
                    self.clipboard.set(&url);
                }
                _ => {}
            }
            self.screen = Screen::ServerLinks;
        }
    }
    /// `DialogScreen.WarningScreen`: the custom-screens note, a disconnect
    /// button ("Custom screen rejected" is the shown reason) and Back.
    pub(super) fn draw_dialog_warning(&mut self, batch: &mut HudBatch) {
        let atlas = &self.gui.atlas;
        let (w, h) = (batch.width, batch.height);
        let quit = if self.external_server() {
            "menu.disconnect"
        } else {
            "menu.returnToMenu"
        };
        if ore_ui::mobile_ui_active() {
            ore_ui::screen_backdrop(batch, atlas, true);
            let l = ore_dialog_warning_layout(atlas, (w, h), batch.scale);
            let [px, py, pw, ph] = l.panel;
            ore_ui::panel(batch, atlas, px, py, pw, ph, true);
            ore_ui::header_bar_text(batch, atlas, px, py, pw, ORE_LINKS_HEADER_H, &l.title, true);
            let fg = ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY);
            for (line, x, y) in &l.lines {
                batch.text_styled(atlas, line, *x, *y, fg, true);
            }
            for ([bx, by, bw, bh], (key, variant)) in l
                .buttons
                .into_iter()
                .zip([(quit, ButtonVariant::Danger), ("gui.back", ButtonVariant::Secondary)])
            {
                let hover =
                    ore_ui::rect_contains_touch(bx, by, bw, bh, self.cursor.0, self.cursor.1);
                ore_ui::button_text(
                    batch,
                    atlas,
                    bx,
                    by,
                    bw,
                    bh,
                    &Text::translate(key, &[]),
                    variant,
                    true,
                    hover,
                    false,
                );
            }
            return;
        }
        ui::menu_background(batch, atlas, 0.0, 0.0, w, h, true);
        let layout = dialog_warning_layout(atlas, (w, h));
        for (line, x, y) in &layout.lines {
            batch.text_styled(atlas, line, *x, *y, u32::MAX, true);
        }
        for ((x, y), key) in layout.buttons.into_iter().zip([quit, "gui.back"]) {
            let hover = ui::hovered(self.cursor, x, y, 150.0, 20.0);
            ui::button(
                batch,
                atlas,
                x,
                y,
                150.0,
                20.0,
                &Text::translate(key, &[]),
                true,
                hover,
            );
        }
    }
    /// WarningScreen's answer: disconnect, or back to Server Links.
    pub(super) fn dialog_warning_click(&mut self) -> Result<()> {
        let b = self.gui_scale().unwrap_or_else(|| HudBatch::new([1280, 720]));
        let (w, h, scale) = (b.width, b.height, b.scale);
        let hit = if ore_ui::mobile_ui_active() {
            let l = ore_dialog_warning_layout(&self.gui.atlas, (w, h), scale);
            l.buttons.iter().position(|&[bx, by, bw, bh]| {
                ore_ui::rect_contains_touch(bx, by, bw, bh, self.cursor.0, self.cursor.1)
            })
        } else {
            let layout = dialog_warning_layout(&self.gui.atlas, (w, h));
            layout
                .buttons
                .iter()
                .position(|(x, y)| ui::hovered(self.cursor, *x, *y, 150.0, 20.0))
        };
        if let Some(i) = hit {
            self.audio.play_button_click();
            if i == 0 {
                // DialogConnectionAccess.disconnect: leave with the custom
                // screens' reason.
                let reason = self.translate(
                    "menu.custom_screen_info.disconnect",
                    "Custom screen rejected",
                );
                self.leave_server(Some(reason))?;
            } else {
                self.screen = Screen::ServerLinks;
            }
        }
        Ok(())
    }
}

/// A confirm screen's laid-out text (title, message, extra warning lines) and
/// button corners; the whole column centred (ConfirmScreen.init).
struct ConfirmLayout {
    lines: Vec<(Text, f32, f32)>,
    buttons: Vec<(f32, f32)>,
}
/// `ConfirmScreen.init`: title, message wrapped to `width - 50` (15 rows at
/// most), the extra lines, then a button row `spacing` 4 with `paddingTop` 16.
fn confirm_layout(
    font: &horizon_client::font::Font,
    (w, h): (f32, f32),
    title: &Text,
    message: &Text,
    extra: &[Text],
    button_widths: &[f32],
) -> ConfirmLayout {
    let message: Vec<Text> = font
        .split_lines(message, w - 50.0)
        .into_iter()
        .take(15)
        .map(|(line, _)| line)
        .collect();
    // LinearLayout vertical spacing 8; the button row's children pad 16 on top.
    let extra_h = 17.0 * extra.len() as f32;
    let mh = 9.0 * message.len() as f32;
    let total = 9.0 + 8.0 + mh + extra_h + 8.0 + 16.0 + 20.0;
    let mut y = ((h - total) / 2.0).trunc();
    let mut lines = Vec::new();
    let mut push = |line: &Text, at: f32| {
        let lw = font.width_text(line);
        lines.push((line.clone(), ((w - lw) / 2.0).trunc(), at));
    };
    push(title, y);
    y += 17.0;
    for line in &message {
        push(line, y);
        y += 9.0;
    }
    for line in extra {
        y += 8.0;
        push(line, y);
        y += 9.0;
    }
    let row_w: f32 = button_widths.iter().sum::<f32>() + 4.0 * (button_widths.len() - 1) as f32;
    let by = y + 8.0 + 16.0;
    let mut bx = ((w - row_w) / 2.0).trunc();
    let buttons = button_widths
        .iter()
        .map(|bw| {
            let p = (bx, by);
            bx += bw + 4.0;
            p
        })
        .collect();
    ConfirmLayout { lines, buttons }
}
fn confirm_link_layout(
    atlas: &horizon_client::hud::HudAtlas,
    size: (f32, f32),
    url: &str,
) -> ConfirmLayout {
    // ConfirmLinkScreen (untrusted): `chat.link.confirm`, the link as the
    // message, `chat.link.warning` in its red (0xFFCCCC).
    confirm_layout(
        &atlas.font,
        size,
        &Text::translate("chat.link.confirm", &[]),
        &Text::literal(url.to_owned()),
        &[Text::translate("chat.link.warning", &[]).with_color(0xFFCCCC)],
        &[100.0; 3],
    )
}
fn dialog_warning_layout(atlas: &horizon_client::hud::HudAtlas, size: (f32, f32)) -> ConfirmLayout {
    confirm_layout(
        &atlas.font,
        size,
        &Text::translate("menu.custom_screen_info.title", &[]),
        &Text::translate("menu.custom_screen_info.contents", &[]),
        &[],
        &[150.0; 2],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untrusted_uris_are_http_or_https_with_a_scheme() {
        for ok in [
            "https://example.net/x",
            "http://example.net",
            "HTTPS://EXAMPLE.NET",
        ] {
            assert!(valid_untrusted_uri(ok), "{ok}");
        }
        for bad in [
            "example.net/no-scheme",
            "ftp://example.net",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "https://exa mple.net",
            "://example.net",
            "",
        ] {
            assert!(!valid_untrusted_uri(bad), "{bad}");
        }
    }
}
