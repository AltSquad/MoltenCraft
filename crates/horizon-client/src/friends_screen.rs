//! Play with Friends: Horizon's own sharing of the open world behind an
//! invite code (`game/friends.rs`). The pause menu's Friends button, the icon
//! vanilla's PauseScreen already has, opens it. It is drawn the way a mod adds
//! a screen to vanilla: the menu background, a centred title and text,
//! vanilla's buttons and Done in the footer.
use crate::{
    hud::{HudAtlas, HudBatch, rgba},
    multiplayer::wrap,
    ore_ui,
    text::Text,
    ui,
};

pub const TITLE: &str = "Play with Friends";
/// What the screen shows (game/friends.rs fills it).
#[derive(Clone, Debug, Default)]
pub struct FriendsView {
    /// A singleplayer world (not a server): sharing is offered.
    pub shown: bool,
    pub sharing: bool,
    pub code: Option<String>,
    /// Who can join and what to do when friends on the internet can't (or,
    /// before the code, what the game is doing).
    pub status: String,
    /// Friends on the internet can reach the host.
    pub reachable: bool,
    /// Where the troubleshooting is, when they can't.
    pub help: Option<String>,
    /// The players in the world besides the host.
    pub guests: Vec<String>,
    pub notice: Option<String>,
    /// The code was just copied.
    pub copied: bool,
}

/// A button's action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Share,
    Copy,
    Stop,
    /// Open the troubleshooting page.
    Help,
    Done,
}

fn grey() -> u32 {
    rgba(160, 160, 160, 255)
}
const WHITE: u32 = u32::MAX;
const HINT: &str = "Friends paste the code after the title screen's Friends button, in Direct Connection, or on the launcher's Play page.";

struct Button {
    x: f32,
    y: f32,
    w: f32,
    label: &'static str,
    action: Action,
    active: bool,
}

/// The centred lines (text, colour, y) and the buttons.
fn layout(
    atlas: &HudAtlas,
    (w, h): (f32, f32),
    view: &FriendsView,
) -> (Vec<(String, u32, f32)>, Vec<Button>) {
    let width = (w - 40.0).min(310.0);
    let cx = (w / 2.0).floor();
    let mut lines = Vec::new();
    let mut y = 40.0;
    let add = |lines: &mut Vec<(String, u32, f32)>, text: &str, color: u32, y: &mut f32| {
        for line in wrap(text, width, atlas) {
            lines.push((line, color, *y));
            *y += 10.0;
        }
    };
    let mut buttons = Vec::new();
    if view.sharing {
        lines.push(("Invite Code".to_owned(), grey(), y));
        y += 12.0;
        match &view.code {
            Some(code) => {
                for line in code_lines(atlas, code, width) {
                    lines.push((line, WHITE, y));
                    y += 10.0;
                }
            }
            None => add(&mut lines, &view.status, WHITE, &mut y),
        }
        y += 6.0;
        buttons.push(Button {
            x: cx - 154.0,
            y,
            w: 150.0,
            label: if view.copied { "Copied" } else { "Copy Code" },
            action: Action::Copy,
            active: view.code.is_some(),
        });
        buttons.push(Button {
            x: cx + 4.0,
            y,
            w: 150.0,
            label: "Stop Sharing",
            action: Action::Stop,
            active: true,
        });
        y += 30.0;
        if view.code.is_some() {
            // Who can join: grey when friends anywhere can, white (it asks
            // for something) when only the LAN and VPNs can.
            let tint = if view.reachable { grey() } else { WHITE };
            add(&mut lines, &view.status, tint, &mut y);
            y += 4.0;
        }
        let here = if view.guests.is_empty() {
            "No friends here yet.".to_owned()
        } else {
            format!("Here now: {}", view.guests.join(", "))
        };
        add(&mut lines, &here, grey(), &mut y);
        if let Some(notice) = &view.notice {
            add(&mut lines, notice, WHITE, &mut y);
        }
        // Where friends paste the code, while it fits above the footer.
        if y + 10.0 * wrap(HINT, width, atlas).len() as f32 <= h - 33.0 {
            add(&mut lines, HINT, grey(), &mut y);
        }
    } else {
        add(
            &mut lines,
            "Share this world behind an invite code: it opens to LAN, and friends on the internet join with the code. No server of ours is involved.",
            WHITE,
            &mut y,
        );
        y += 4.0;
        add(&mut lines, HINT, grey(), &mut y);
        buttons.push(Button {
            x: cx - 100.0,
            y: y + 8.0,
            w: 200.0,
            label: "Start Sharing",
            action: Action::Share,
            active: view.shown,
        });
    }
    // HeaderAndFooterLayout's footer: Done, beside Troubleshooting when
    // friends on the internet can't reach the host.
    if view.sharing && view.help.is_some() {
        buttons.push(Button {
            x: cx - 154.0,
            y: h - 27.0,
            w: 150.0,
            label: "Troubleshooting...",
            action: Action::Help,
            active: true,
        });
        buttons.push(Button {
            x: cx + 4.0,
            y: h - 27.0,
            w: 150.0,
            label: "gui.done",
            action: Action::Done,
            active: true,
        });
    } else {
        buttons.push(Button {
            x: cx - 100.0,
            y: h - 27.0,
            w: 200.0,
            label: "gui.done",
            action: Action::Done,
            active: true,
        });
    }
    (lines, buttons)
}
/// The code's groups packed into lines of at most `width`.
fn code_lines(atlas: &HudAtlas, code: &str, width: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for group in code.split('-') {
        match lines.last_mut() {
            Some(l) if HudBatch::text_width(atlas, &format!("{l}-{group}")) <= width => {
                l.push('-');
                l.push_str(group);
            }
            _ => lines.push(group.to_owned()),
        }
    }
    lines
}
fn label(key: &str) -> Text {
    if key.starts_with("gui.") {
        Text::translate(key, &[])
    } else {
        Text::literal(key)
    }
}
use std::sync::atomic::{AtomicU32, Ordering};

static LAST_SCALE_BITS: AtomicU32 = AtomicU32::new(0x3F80_0000); // 1.0f32

fn current_safe_insets() -> ore_ui::SafeInsets {
    let scale = f32::from_bits(LAST_SCALE_BITS.load(Ordering::Relaxed)).max(1.0);
    ore_ui::safe_insets_gui(scale)
}

fn ore_layout(
    atlas: &HudAtlas,
    (w, h): (f32, f32),
    view: &FriendsView,
) -> (
    [f32; 4],           // panel rect [x, y, w, h]
    [f32; 4],           // header rect [x, y, w, h]
    [f32; 4],           // close rect [x, y, size, size]
    Option<[f32; 4]>,   // invite code well
    Vec<(String, u32, f32)>,
    Vec<(f32, f32, f32, f32, &'static str, Action, bool, ore_ui::ButtonVariant)>,
) {
    let insets = current_safe_insets();
    let [sx, sy, sw, sh] = insets.content_rect(w, h);
    let header_h = 28.0;
    let footer_h = 34.0;
    let panel_w = (sw - 16.0).min(340.0).max(200.0);
    let panel_h = (sh - 12.0).min(240.0).max(160.0);
    let px = (sx + (sw - panel_w) * 0.5).floor();
    let py = (sy + (sh - panel_h) * 0.5).floor();
    let header = [px, py, panel_w, header_h];
    let close_size = 20.0;
    let close = [px + panel_w - close_size - 4.0, py + 4.0, close_size, close_size];
    let text_w = (panel_w - 24.0).max(80.0);
    let cx = (px + panel_w * 0.5).floor();

    let mut lines = Vec::new();
    let mut buttons = Vec::new();
    let mut y = py + header_h + 10.0;
    let mut code_well = None;

    let add = |lines: &mut Vec<(String, u32, f32)>, text: &str, color: u32, y: &mut f32| {
        for line in wrap(text, text_w, atlas) {
            lines.push((line, color, *y));
            *y += 10.0;
        }
    };

    if view.sharing {
        lines.push((
            "Invite Code".to_owned(),
            ore_ui::argb_to_abgr(ore_ui::TEXT_SECONDARY),
            y,
        ));
        y += 12.0;
        let well_y = y;
        let well_h;
        match &view.code {
            Some(code) => {
                let code_ls = code_lines(atlas, code, text_w - 12.0);
                well_h = (code_ls.len() as f32 * 10.0 + 10.0).max(24.0);
                let mut ly = well_y + 5.0;
                for line in code_ls {
                    lines.push((line, ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY), ly));
                    ly += 10.0;
                }
            }
            None => {
                let status_ls = wrap(&view.status, text_w - 12.0, atlas);
                well_h = (status_ls.len() as f32 * 10.0 + 10.0).max(24.0);
                let mut ly = well_y + 5.0;
                for line in status_ls {
                    lines.push((line, ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY), ly));
                    ly += 10.0;
                }
            }
        }
        code_well = Some([px + 12.0, well_y, text_w, well_h]);
        y = well_y + well_h + 8.0;

        let half = ((text_w - 6.0) * 0.5).floor();
        buttons.push((
            px + 12.0,
            y,
            half,
            24.0,
            if view.copied { "Copied!" } else { "Copy Code" },
            Action::Copy,
            view.code.is_some(),
            ore_ui::ButtonVariant::Primary,
        ));
        buttons.push((
            px + 12.0 + half + 6.0,
            y,
            half,
            24.0,
            "Stop Sharing",
            Action::Stop,
            true,
            ore_ui::ButtonVariant::Danger,
        ));
        y += 30.0;

        let max_y = py + panel_h - footer_h - 4.0;
        if view.code.is_some() && y + 10.0 <= max_y {
            let tint = if view.reachable {
                ore_ui::argb_to_abgr(ore_ui::TEXT_SECONDARY)
            } else {
                ore_ui::argb_to_abgr(ore_ui::TEXT_WARNING)
            };
            add(&mut lines, &view.status, tint, &mut y);
            y += 3.0;
        }
        if y + 10.0 <= max_y {
            let here = if view.guests.is_empty() {
                "No friends here yet.".to_owned()
            } else {
                format!("Here now: {}", view.guests.join(", "))
            };
            add(
                &mut lines,
                &here,
                ore_ui::argb_to_abgr(ore_ui::TEXT_SECONDARY),
                &mut y,
            );
        }
        if let Some(notice) = &view.notice
            && y + 10.0 <= max_y
        {
            add(
                &mut lines,
                notice,
                ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY),
                &mut y,
            );
        }
    } else {
        add(
            &mut lines,
            "Share this world behind an invite code: it opens to LAN, and friends on the internet join with the code. No server of ours is involved.",
            ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY),
            &mut y,
        );
        y += 6.0;
        add(
            &mut lines,
            HINT,
            ore_ui::argb_to_abgr(ore_ui::TEXT_SECONDARY),
            &mut y,
        );
        let bw = 180.0f32.min(text_w);
        buttons.push((
            cx - (bw * 0.5).floor(),
            (y + 10.0).min(py + panel_h - footer_h - 28.0),
            bw,
            26.0,
            "Start Sharing",
            Action::Share,
            view.shown,
            ore_ui::ButtonVariant::Primary,
        ));
    }

    let fy = py + panel_h - footer_h + 5.0;
    if view.sharing && view.help.is_some() && !cfg!(target_os = "android") {
        let half = ((text_w - 6.0) * 0.5).floor();
        buttons.push((
            px + 12.0,
            fy,
            half,
            24.0,
            "Troubleshooting...",
            Action::Help,
            true,
            ore_ui::ButtonVariant::Secondary,
        ));
        buttons.push((
            px + 12.0 + half + 6.0,
            fy,
            half,
            24.0,
            "gui.done",
            Action::Done,
            true,
            ore_ui::ButtonVariant::Secondary,
        ));
    } else {
        let bw = 160.0f32.min(text_w);
        buttons.push((
            cx - (bw * 0.5).floor(),
            fy,
            bw,
            24.0,
            "gui.done",
            Action::Done,
            true,
            ore_ui::ButtonVariant::Secondary,
        ));
    }

    ([px, py, panel_w, panel_h], header, close, code_well, lines, buttons)
}

pub fn draw(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    cursor: (f32, f32),
    view: &FriendsView,
    in_world: bool,
) {
    let (w, h) = (batch.width, batch.height);
    if ore_ui::mobile_ui_active() {
        LAST_SCALE_BITS.store(batch.scale.max(1.0).to_bits(), Ordering::Relaxed);
        ore_ui::screen_backdrop(batch, atlas, in_world);
        let (panel, header, close, code_well, lines, buttons) = ore_layout(atlas, (w, h), view);
        ore_ui::panel(batch, atlas, panel[0], panel[1], panel[2], panel[3], true);
        ore_ui::header_bar(
            batch,
            atlas,
            header[0],
            header[1],
            header[2],
            header[3],
            TITLE,
            true,
        );
        let close_hover = ore_ui::rect_contains_touch(close[0], close[1], close[2], close[3], cursor.0, cursor.1);
        ore_ui::close_button(batch, atlas, close[0], close[1], close[2], close_hover, false);
        if let Some(well) = code_well {
            ore_ui::inset_well(batch, atlas, well[0], well[1], well[2], well[3]);
        }
        let cx = panel[0] + panel[2] * 0.5;
        for (line, color, y) in lines {
            let lw = HudBatch::text_width(atlas, &line);
            batch.text(atlas, &line, (cx - lw * 0.5).floor(), y, color, true);
        }
        for (bx, by, bw, bh, lbl, _, active, variant) in buttons {
            let hover = active && ore_ui::rect_contains_touch(bx, by, bw, bh, cursor.0, cursor.1);
            ore_ui::button_text(batch, atlas, bx, by, bw, bh, &label(lbl), variant, active, hover, false);
        }
        return;
    }
    ui::menu_background(batch, atlas, 0.0, 0.0, w, h, in_world);
    let title = Text::literal(TITLE);
    let tw = atlas.font.width_text(&title);
    batch.text_styled(atlas, &title, ((w - tw) / 2.0).floor(), 15.0, WHITE, true);
    let (lines, buttons) = layout(atlas, (w, h), view);
    for (line, color, y) in lines {
        let lw = HudBatch::text_width(atlas, &line);
        batch.text(atlas, &line, ((w - lw) / 2.0).floor(), y, color, true);
    }
    for b in buttons {
        let hover = b.active && ui::hovered(cursor, b.x, b.y, b.w, 20.0);
        ui::button(
            batch,
            atlas,
            b.x,
            b.y,
            b.w,
            20.0,
            &label(b.label),
            b.active,
            hover,
        );
    }
}
/// The button under a click, if it is active.
pub fn click(
    atlas: &HudAtlas,
    size: (f32, f32),
    cursor: (f32, f32),
    view: &FriendsView,
) -> Option<Action> {
    if ore_ui::mobile_ui_active() {
        let (_, _, close, _, _, buttons) = ore_layout(atlas, size, view);
        if ore_ui::rect_contains_touch(close[0], close[1], close[2], close[3], cursor.0, cursor.1) {
            return Some(Action::Done);
        }
        return buttons
            .into_iter()
            .find(|(bx, by, bw, bh, _, _, active, _)| {
                *active && ore_ui::rect_contains_touch(*bx, *by, *bw, *bh, cursor.0, cursor.1)
            })
            .map(|(_, _, _, _, _, action, _, _)| action);
    }
    layout(atlas, size, view)
        .1
        .into_iter()
        .find(|b| b.active && ui::hovered(cursor, b.x, b.y, b.w, 20.0))
        .map(|b| b.action)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atlas() -> HudAtlas {
        HudAtlas::build(std::path::Path::new("/nonexistent/horizon-test-assets")).unwrap()
    }

    #[test]
    fn share_then_copy_and_stop() {
        let atlas = atlas();
        let size = (427.0, 240.0);
        let idle = FriendsView {
            shown: true,
            ..FriendsView::default()
        };
        let (_, buttons) = layout(&atlas, size, &idle);
        let share = buttons.iter().find(|b| b.action == Action::Share).unwrap();
        assert_eq!(
            click(&atlas, size, (share.x + 1.0, share.y + 1.0), &idle),
            Some(Action::Share)
        );
        let sharing = FriendsView {
            shown: true,
            sharing: true,
            status: "Finding how friends can reach you…".into(),
            ..FriendsView::default()
        };
        let (_, buttons) = layout(&atlas, size, &sharing);
        let copy = buttons.iter().find(|b| b.action == Action::Copy).unwrap();
        assert!(!copy.active, "nothing to copy before the code");
        let with_code = FriendsView {
            code: Some("0B33K-Q405Q-1Z5CV-X6NHY-R12N0-VK8T1-60N00-RA134-952PE-1HA08-910P0-K5M01-ST1NB-JDTB6-K4W1P-0".into()),
            status: "Friends on your network or VPN can join. For friends on the internet: turn on UPnP on your router, or forward TCP port 25580 to 10.0.0.2, or use a relay, or a VPN such as Tailscale or ZeroTier (the code already holds your VPN address).".into(),
            help: Some("https://example.invalid/help".into()),
            ..sharing
        };
        let (lines, buttons) = layout(&atlas, size, &with_code);
        assert!(
            lines.iter().all(|(_, _, y)| y + 9.0 <= size.1 - 27.0),
            "the text stays above the footer"
        );
        for action in [Action::Copy, Action::Stop, Action::Help, Action::Done] {
            let b = buttons.iter().find(|b| b.action == action).unwrap();
            assert_eq!(
                click(&atlas, size, (b.x + 1.0, b.y + 1.0), &with_code),
                Some(action)
            );
        }
    }

    #[test]
    fn a_server_offers_no_sharing() {
        let atlas = atlas();
        let view = FriendsView::default();
        let (_, buttons) = layout(&atlas, (427.0, 240.0), &view);
        let share = buttons.iter().find(|b| b.action == Action::Share).unwrap();
        assert!(!share.active);
    }
}
