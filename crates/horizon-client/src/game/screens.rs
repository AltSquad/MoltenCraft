//! The pause menu (PauseScreen) and death screen (DeathScreen) layouts.
use super::{Game, Screen};
use horizon_client::{
    Result,
    command::args::GameMode,
    confirm_screen::Confirm,
    hud::{HudAtlas, HudBatch, rgba},
    ore_ui::{self, ButtonVariant},
    text::{self, Text},
    ui,
};

impl Screen {
    /// Screen.extractBackground for non-isInGameUi screens, and
    /// PauseScreen.extractBackground only when showPauseMenu is true.
    pub(super) fn blurs_background(self, pause_menu: bool) -> bool {
        match self {
            Self::Paused => pause_menu,
            Self::Options
            | Self::Stats
            | Self::Advancements
            | Self::WorldOptions
            | Self::Friends
            | Self::ServerLinks
            | Self::ConfirmLink
            | Self::DialogWarning
            | Self::Mod => true,
            Self::Playing
            | Self::GameModeSwitcher
            | Self::Chat
            | Self::Creative
            | Self::Inventory
            | Self::Dead
            | Self::CommandBlock => false,
            // WinScreen.extractBackground: the poem fills the screen with the End portal, the
            // credits alone blur. Game::menu_blur knows which one rolls.
            Self::Win => false,
        }
    }
}

/// PauseScreen buttons: (x, y, width, label key, action id, active).
/// `links`: the `minecraft:server_links` dialog's button, which the
/// `pause_screen_additions` tag (empty in vanilla) falls back to when the
/// server sent links — a full-width row that pushes the last two rows down.
/// https://mcsrc.dev/2/26.3/net/minecraft/client/gui/screens/PauseScreen
fn pause_buttons(
    w: f32,
    h: f32,
    remote: bool,
    links: bool,
) -> Vec<(f32, f32, f32, &'static str, u8, bool)> {
    // GridLayout of two 98px columns (padding 4), aligned at (0.5, 0.25).
    let (grid_w, grid_h) = (212.0, 166.0 + if links { 24.0 } else { 0.0 });
    let x0 = ((w - grid_w) * 0.5).floor();
    let y0 = ((h - grid_h) * 0.25).floor();
    let down = if links { 24.0 } else { 0.0 };
    let mut v = vec![
        (x0 + 4.0, y0 + 50.0, 204.0, "menu.returnToGame", 0, true),
        (x0 + 4.0, y0 + 74.0, 98.0, "gui.advancements", 4, true),
        (x0 + 110.0, y0 + 74.0, 98.0, "gui.stats", 3, true),
    ];
    if links {
        // CommonDialogData.computeExternalTitle of Dialogs.SERVER_LINKS.
        v.push((x0 + 4.0, y0 + 122.0, 204.0, "menu.server_links", 11, true));
    }
    v.extend([
        (x0 + 4.0, y0 + 122.0 + down, 98.0, "menu.options", 1, true),
        (
            x0 + 110.0,
            y0 + 122.0 + down,
            98.0,
            "options.worldOptions.button",
            9,
            true,
        ),
        (
            x0 + 4.0,
            y0 + 146.0 + down,
            204.0,
            if remote {
                "menu.disconnect"
            } else {
                "menu.returnToMenu"
            },
            2,
            true,
        ),
    ]);
    v
}

/// The icon row: report bugs, feedback, friends, player reporting.
/// `FRIENDS_ICON` (vanilla's `CommonButtons.friends`) opens Horizon's
/// Play with Friends; the others stay inactive.
const FRIENDS_ICON: usize = 2;
fn pause_icons(w: f32, h: f32, links: bool) -> [(f32, f32, &'static str); 4] {
    let x0 = ((w - 212.0) * 0.5).floor() + 60.0;
    let y = ((h - 166.0 - if links { 24.0 } else { 0.0 }) * 0.25).floor() + 98.0;
    [
        (x0, y, "gui/sprites/pause_menu/bug"),
        (x0 + 24.0, y, "gui/sprites/pause_menu/social_interactions"),
        (x0 + 48.0, y, "gui/sprites/friends/friends"),
        (x0 + 72.0, y, "gui/sprites/pause_menu/player_reporting"),
    ]
}
/// DeathScreen.init: a hardcore player can only spectate.
/// `DeathScreen.TitleConfirmScreen`: its title and the yes and no labels.
fn death_confirm_texts() -> (Text, [Text; 2]) {
    let t = |key: &str| Text::translate(key, &[]);
    (
        t("deathScreen.quit.confirm"),
        [t("deathScreen.titleScreen"), t("deathScreen.respawn")],
    )
}
fn death_buttons(w: f32, h: f32, hardcore: bool) -> [(f32, f32, &'static str, u8); 2] {
    let respawn = if hardcore {
        "deathScreen.spectate"
    } else {
        "deathScreen.respawn"
    };
    [
        (w / 2.0 - 100.0, h / 4.0 + 72.0, respawn, 0),
        (
            w / 2.0 - 100.0,
            h / 4.0 + 96.0,
            "deathScreen.titleScreen",
            1,
        ),
    ]
}
struct OrePauseLayout {
    panel: [f32; 4],
    header_h: f32,
    close: [f32; 4],
    buttons: Vec<([f32; 4], Text, u8, bool, ButtonVariant)>,
}

fn ore_pause_layout(
    w: f32,
    h: f32,
    scale: f32,
    remote: bool,
    links: bool,
    friends: bool,
) -> OrePauseLayout {
    let insets = ore_ui::safe_insets_gui(scale);
    let [cx, cy, cw, ch] = insets.content_rect(w, h);
    let panel_w = (cw - 20.0).min(248.0).max(184.0);
    let header_h = 24.0;
    let has_social_row = friends || links;
    let rows: usize = if has_social_row { 5 } else { 4 };
    let gap = if ch >= 210.0 { 5.0 } else { 4.0 };
    let avail_h = (ch - 12.0 - header_h - 14.0).max(80.0);
    let btn_h = ((avail_h - gap * (rows - 1) as f32) / rows as f32)
        .clamp(18.0, 24.0)
        .floor();
    let panel_h = header_h + 8.0 + btn_h * rows as f32 + gap * (rows - 1) as f32 + 8.0;
    let px = (cx + (cw - panel_w) * 0.5).floor();
    let py = (cy + (ch - panel_h) * 0.5).floor();
    let close_size = 18.0;
    let close = [
        px + panel_w - close_size - 4.0,
        py + ((header_h - close_size) * 0.5).floor(),
        close_size,
        close_size,
    ];
    let ix = px + 10.0;
    let iw = panel_w - 20.0;
    let col_gap = 6.0;
    let col_w = ((iw - col_gap) * 0.5).floor();
    let rx = ix + col_w + col_gap;

    let mut y = py + header_h + 8.0;
    let mut buttons = Vec::with_capacity(8);
    buttons.push((
        [ix, y, iw, btn_h],
        Text::translate("menu.returnToGame", &[]),
        0,
        true,
        ButtonVariant::Primary,
    ));
    y += btn_h + gap;
    buttons.push((
        [ix, y, col_w, btn_h],
        Text::translate("menu.options", &[]),
        1,
        true,
        ButtonVariant::Secondary,
    ));
    buttons.push((
        [rx, y, col_w, btn_h],
        Text::translate("options.worldOptions.button", &[]),
        9,
        true,
        ButtonVariant::Secondary,
    ));
    y += btn_h + gap;
    buttons.push((
        [ix, y, col_w, btn_h],
        Text::translate("gui.advancements", &[]),
        4,
        true,
        ButtonVariant::Secondary,
    ));
    buttons.push((
        [rx, y, col_w, btn_h],
        Text::translate("gui.stats", &[]),
        3,
        true,
        ButtonVariant::Secondary,
    ));
    y += btn_h + gap;
    if friends && links {
        buttons.push((
            [ix, y, col_w, btn_h],
            Text::literal(horizon_client::friends_screen::TITLE),
            10,
            true,
            ButtonVariant::Secondary,
        ));
        buttons.push((
            [rx, y, col_w, btn_h],
            Text::translate("menu.server_links", &[]),
            11,
            true,
            ButtonVariant::Secondary,
        ));
        y += btn_h + gap;
    } else if friends {
        buttons.push((
            [ix, y, iw, btn_h],
            Text::literal(horizon_client::friends_screen::TITLE),
            10,
            true,
            ButtonVariant::Secondary,
        ));
        y += btn_h + gap;
    } else if links {
        buttons.push((
            [ix, y, iw, btn_h],
            Text::translate("menu.server_links", &[]),
            11,
            true,
            ButtonVariant::Secondary,
        ));
        y += btn_h + gap;
    }
    buttons.push((
        [ix, y, iw, btn_h],
        Text::translate(
            if remote {
                "menu.disconnect"
            } else {
                "menu.returnToMenu"
            },
            &[],
        ),
        2,
        true,
        ButtonVariant::Danger,
    ));
    OrePauseLayout {
        panel: [px, py, panel_w, panel_h],
        header_h,
        close,
        buttons,
    }
}

struct OreDeathLayout {
    panel: [f32; 4],
    header_h: f32,
    well: [f32; 4],
    cause_lines: Vec<(Text, f32, f32)>,
    score: (Text, f32, f32),
    buttons: [([f32; 4], &'static str, u8, ButtonVariant); 2],
}

fn ore_death_layout(
    atlas: &HudAtlas,
    (w, h): (f32, f32),
    scale: f32,
    hardcore: bool,
    cause: Option<&Text>,
    total_xp: i32,
) -> OreDeathLayout {
    let insets = ore_ui::safe_insets_gui(scale);
    let [cx, cy, cw, ch] = insets.content_rect(w, h);
    let panel_w = (cw - 24.0).min(272.0).max(196.0);
    let header_h = 26.0;
    let btn_h = 24.0;
    let btn_gap = 6.0;
    let inner_w = panel_w - 20.0;
    let text_w = (inner_w - 16.0).max(80.0);

    let wrapped_cause: Vec<Text> = cause
        .map(|c| {
            atlas
                .font
                .split_lines(c, text_w)
                .into_iter()
                .map(|(line, _)| line)
                .take(3)
                .collect()
        })
        .unwrap_or_default();
    let score_text = Text::translate(
        "deathScreen.score.value",
        &[Text::colored(total_xp.to_string(), text::YELLOW)],
    );
    let cause_h = if wrapped_cause.is_empty() {
        0.0
    } else {
        10.0 * wrapped_cause.len() as f32 + 6.0
    };
    let well_h = (10.0 + cause_h + 10.0 + 10.0).max(32.0);
    let panel_h = (header_h + 2.0 + 10.0 + well_h + 10.0 + btn_h * 2.0 + btn_gap + 10.0)
        .min((ch - 12.0).max(header_h + btn_h * 2.0 + 48.0));
    let px = (cx + (cw - panel_w) * 0.5).floor();
    let py = (cy + (ch - panel_h) * 0.5).floor();
    let ix = px + 10.0;
    let mid = px + (panel_w * 0.5).floor();

    let well_y = py + header_h + 10.0;
    let btn1_y = (py + panel_h - 10.0 - btn_h * 2.0 - btn_gap).floor();
    let btn2_y = btn1_y + btn_h + btn_gap;
    let actual_well_h = (btn1_y - 10.0 - well_y).max(24.0);

    let total_inner_h = cause_h + 10.0;
    let mut cur_y = well_y + ((actual_well_h - total_inner_h) * 0.5).floor().max(6.0);
    let mut cause_lines = Vec::with_capacity(wrapped_cause.len());
    for line in wrapped_cause {
        let lw = atlas.font.width_text(&line);
        cause_lines.push((line, mid - (lw * 0.5).floor(), cur_y));
        cur_y += 10.0;
    }
    if !cause_lines.is_empty() {
        cur_y += 5.0;
    }
    let sw = atlas.font.width_text(&score_text);
    let score = (score_text, mid - (sw * 0.5).floor(), cur_y);

    let respawn = if hardcore {
        "deathScreen.spectate"
    } else {
        "deathScreen.respawn"
    };
    OreDeathLayout {
        panel: [px, py, panel_w, panel_h],
        header_h,
        well: [ix, well_y, inner_w, actual_well_h],
        cause_lines,
        score,
        buttons: [
            ([ix, btn1_y, inner_w, btn_h], respawn, 0, ButtonVariant::Primary),
            (
                [ix, btn2_y, inner_w, btn_h],
                "deathScreen.titleScreen",
                1,
                ButtonVariant::Secondary,
            ),
        ],
    }
}

impl Game<'_> {
    /// Singleplayer also has a connection, backed by the integrated server.
    pub(super) fn external_server(&self) -> bool {
        self.remote.is_some() && self.integrated.is_none()
    }
    pub(super) fn draw_pause_menu(&mut self, batch: &mut HudBatch) {
        let friends = self.friends_view().shown;
        let atlas = &self.gui.atlas;
        let (w, h) = (batch.width, batch.height);
        let links = !self.server_links().is_empty();
        if ore_ui::mobile_ui_active() {
            ore_ui::screen_backdrop(batch, atlas, true);
            let layout = ore_pause_layout(w, h, batch.scale, self.external_server(), links, friends);
            let [px, py, pw, ph] = layout.panel;
            ore_ui::panel(batch, atlas, px, py, pw, ph, true);
            ore_ui::header_bar_text(
                batch,
                atlas,
                px,
                py,
                pw,
                layout.header_h,
                &Text::translate("menu.game", &[]),
                true,
            );
            let close_hover = ore_ui::rect_contains_touch(
                layout.close[0],
                layout.close[1],
                layout.close[2],
                layout.close[3],
                self.cursor.0,
                self.cursor.1,
            );
            ore_ui::close_button(
                batch,
                atlas,
                layout.close[0],
                layout.close[1],
                layout.close[2],
                close_hover,
                false,
            );
            let mut tooltip = None;
            for ([bx, by, bw, bh], label, id, active, variant) in layout.buttons {
                let hover = active
                    && ore_ui::rect_contains_touch(
                        bx, by, bw, bh, self.cursor.0, self.cursor.1,
                    );
                ore_ui::button_text(
                    batch, atlas, bx, by, bw, bh, &label, variant, active, hover, false,
                );
                if id == 11 && hover {
                    tooltip = Some(Text::translate("menu.custom_options.tooltip", &[]));
                }
            }
            if let Some(tip) = tooltip {
                let lines: Vec<Text> = atlas
                    .font
                    .split_lines(&tip, (w - 24.0).min(200.0).max(80.0))
                    .into_iter()
                    .map(|(line, _)| line)
                    .collect();
                ore_ui::tooltip_card(batch, atlas, &lines, self.cursor);
            }
            return;
        }
        ui::menu_background(batch, atlas, 0.0, 0.0, w, h, true);
        let title = Text::translate("menu.game", &[]);
        let tw = atlas.font.width_text(&title);
        batch.text_styled(
            atlas,
            &title,
            ((w - tw) / 2.0).floor(),
            40.0,
            u32::MAX,
            true,
        );
        let mut tooltip = None;
        for (x, y, bw, key, id, active) in pause_buttons(w, h, self.external_server(), links) {
            let hover = active && ui::hovered(self.cursor, x, y, bw, 20.0);
            ui::button(
                batch,
                atlas,
                x,
                y,
                bw,
                20.0,
                &Text::translate(key, &[]),
                active,
                hover,
            );
            // PauseScreen's customAdditions button: CUSTOM_OPTIONS_TOOLTIP.
            if id == 11 && hover {
                tooltip = Some(Text::translate("menu.custom_options.tooltip", &[]));
            }
        }
        for (i, (x, y, sprite)) in pause_icons(w, h, links).into_iter().enumerate() {
            let active = i == FRIENDS_ICON && friends;
            let hover = ui::hovered(self.cursor, x, y, 20.0, 20.0);
            // The icon has no label: name it for controller focus and the
            // control socket's widget tree.
            if i == FRIENDS_ICON {
                horizon_client::widgets::record(
                    horizon_client::friends_screen::TITLE,
                    [x, y, 20.0, 20.0],
                    active,
                );
            }
            ui::button(
                batch,
                atlas,
                x,
                y,
                20.0,
                20.0,
                &Text::empty(),
                active,
                active && hover,
            );
            // SpriteIconButton.CenteredIcon: the 15x15 sprite at
            // x + width / 2 - 15 / 2 in integer pixels, untinted even
            // when the button is inactive.
            batch.sprite_scaled(atlas, sprite, x + 3.0, y + 3.0, 15.0, 15.0, u32::MAX);
            if i == FRIENDS_ICON && hover {
                tooltip = Some(Text::literal(horizon_client::friends_screen::TITLE));
            }
        }
        // SpriteIconButton.withTootip: the label as a tooltip.
        if let Some(tip) = tooltip {
            let lines: Vec<Text> = atlas
                .font
                .split_lines(&tip, batch.width)
                .into_iter()
                .map(|(line, _)| line)
                .collect();
            ui::tooltip(batch, atlas, &lines, self.cursor);
        }
    }
    pub(super) fn pause_click(&mut self) -> Result<()> {
        let b = self.gui_scale().unwrap_or_else(|| HudBatch::new([1, 1]));
        let (w, h, scale) = (b.width, b.height, b.scale);
        let links = !self.server_links().is_empty();
        let hit = if ore_ui::mobile_ui_active() {
            let layout = ore_pause_layout(
                w,
                h,
                scale,
                self.external_server(),
                links,
                self.friends_view().shown,
            );
            if ore_ui::rect_contains_touch(
                layout.close[0],
                layout.close[1],
                layout.close[2],
                layout.close[3],
                self.cursor.0,
                self.cursor.1,
            ) {
                Some(0)
            } else {
                layout
                    .buttons
                    .into_iter()
                    .find(|([bx, by, bw, bh], _, _, active, _)| {
                        *active
                            && ore_ui::rect_contains_touch(
                                *bx,
                                *by,
                                *bw,
                                *bh,
                                self.cursor.0,
                                self.cursor.1,
                            )
                    })
                    .map(|(_, _, id, _, _)| id)
            }
        } else {
            let friends = pause_icons(w, h, links)[FRIENDS_ICON];
            pause_buttons(w, h, self.external_server(), links)
                .into_iter()
                .find(|b| b.5 && ui::hovered(self.cursor, b.0, b.1, b.2, 20.0))
                .map(|b| b.4)
                .or_else(|| {
                    (self.friends_view().shown
                        && ui::hovered(self.cursor, friends.0, friends.1, 20.0, 20.0))
                    .then_some(10)
                })
        };
        match hit {
            Some(0) => {
                self.screen = Screen::Playing;
                self.capture(true);
            }
            Some(1) => self.open_options(false),
            Some(3) => self.open_stats(),
            Some(4) => self.open_advancements(true),
            Some(9) => self.open_world_options(),
            Some(10) => self.screen = Screen::Friends,
            // DialogConnectionAccess.openDialog(Dialogs.SERVER_LINKS).
            Some(11) => {
                self.links_ui.scroll = 0.0;
                self.screen = Screen::ServerLinks;
            }
            Some(2) => self.close_world()?,
            _ => {}
        }
        if hit.is_some() {
            self.audio.play_button_click();
        }
        Ok(())
    }
    /// DeathScreen: gradient (desktop) or Ore UI crimson card (mobile), title, cause and score.
    pub(super) fn draw_death_screen(&mut self, batch: &mut HudBatch) {
        let atlas = &self.gui.atlas;
        let (w, h) = (batch.width, batch.height);
        if ore_ui::mobile_ui_active() {
            ore_ui::fill_argb(batch, atlas, 0.0, 0.0, w, h, 0xCC2A_1010);
            if let Some(opened) = self.ui.death_confirm {
                let (title, labels) = death_confirm_texts();
                Confirm::new_with_scale(
                    &atlas.font,
                    (w, h),
                    batch.scale,
                    &title,
                    &Text::literal(""),
                )
                .draw_variants(
                    batch,
                    atlas,
                    self.cursor,
                    [&labels[0], &labels[1]],
                    [ButtonVariant::Danger, ButtonVariant::Primary],
                    opened.elapsed().as_millis() >= 1000,
                );
                return;
            }
            let death_cause = self
                .ui
                .death_text
                .as_ref()
                .or_else(|| self.remote.as_ref().and_then(|r| r.death_message.as_ref()));
            let layout = ore_death_layout(
                atlas,
                (w, h),
                batch.scale,
                self.level.hardcore,
                death_cause,
                self.experience.total,
            );
            let [px, py, pw, ph] = layout.panel;
            ore_ui::panel(batch, atlas, px, py, pw, ph, true);
            let title_key = if self.level.hardcore {
                "deathScreen.title.hardcore"
            } else {
                "deathScreen.title"
            };
            ore_ui::header_bar_text(
                batch,
                atlas,
                px,
                py,
                pw,
                layout.header_h,
                &Text::translate(title_key, &[]),
                true,
            );
            ore_ui::fill_argb(
                batch,
                atlas,
                px + 2.0,
                py + layout.header_h,
                (pw - 4.0).max(0.0),
                2.0,
                ore_ui::BTN_DANGER,
            );
            let [wx, wy, ww, wh] = layout.well;
            ore_ui::inset_well(batch, atlas, wx, wy, ww, wh);
            let first = batch.vertices.len();
            let fg = ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY);
            for (line, lx, ly) in &layout.cause_lines {
                batch.text_styled(atlas, line, *lx, *ly, fg, true);
            }
            batch.text_styled(
                atlas,
                &layout.score.0,
                layout.score.1,
                layout.score.2,
                fg,
                true,
            );
            batch.clip_since(first, wx + 4.0, wy + 2.0, wx + ww - 4.0, wy + wh - 2.0);

            let active = self
                .ui
                .died_at
                .is_none_or(|t| t.elapsed().as_millis() >= 1000);
            for ([bx, by, bw, bh], key, _, variant) in layout.buttons {
                let hover = active
                    && ore_ui::rect_contains_touch(
                        bx, by, bw, bh, self.cursor.0, self.cursor.1,
                    );
                ore_ui::button_text(
                    batch,
                    atlas,
                    bx,
                    by,
                    bw,
                    bh,
                    &Text::translate(key, &[]),
                    variant,
                    active,
                    hover,
                    false,
                );
            }
            return;
        }
        // fillGradient(0x60500000 -> 0xA0803030).
        let rows = h.ceil() as i32;
        for y in 0..rows {
            let t = y as f32 / h.max(1.0);
            let lerp = |a: f32, b: f32| (a + (b - a) * t) as u8;
            batch.fill(
                atlas,
                0.0,
                y as f32,
                w,
                1.0,
                rgba(
                    lerp(80.0, 128.0),
                    lerp(0.0, 48.0),
                    lerp(0.0, 48.0),
                    lerp(96.0, 160.0),
                ),
            );
        }
        // DeathScreen.handleExitToTitleScreen: the TitleConfirmScreen takes the
        // screen over, on the same background.
        if let Some(opened) = self.ui.death_confirm {
            let (title, labels) = death_confirm_texts();
            let size = self.gui_size();
            Confirm::new(&atlas.font, size, &title, &Text::literal("")).draw_active(
                batch,
                atlas,
                self.cursor,
                [&labels[0], &labels[1]],
                opened.elapsed().as_millis() >= 1000,
            );
            return;
        }
        let title = if self.level.hardcore {
            "deathScreen.title.hardcore"
        } else {
            "deathScreen.title"
        };
        let title = Text::translate(title, &[]);
        let tw = atlas.font.width_text(&title);
        ui::text_scaled(
            batch,
            atlas,
            &title,
            (w / 2.0 - tw).floor(),
            60.0,
            2.0,
            u32::MAX,
        );
        if let Some(cause) = &self.ui.death_text {
            let cw = atlas.font.width_text(cause);
            batch.text_styled(atlas, cause, ((w - cw) / 2.0).floor(), 85.0, u32::MAX, true);
        }
        let score = Text::translate(
            "deathScreen.score.value",
            &[Text::colored(
                self.experience.total.to_string(),
                text::YELLOW,
            )],
        );
        let sw = atlas.font.width_text(&score);
        batch.text_styled(
            atlas,
            &score,
            ((w - sw) / 2.0).floor(),
            100.0,
            u32::MAX,
            true,
        );
        let active = self
            .ui
            .died_at
            .is_none_or(|t| t.elapsed().as_millis() >= 1000);
        for (x, y, key, _) in death_buttons(w, h, self.level.hardcore) {
            let hover = active && ui::hovered(self.cursor, x, y, 200.0, 20.0);
            ui::button(
                batch,
                atlas,
                x,
                y,
                200.0,
                20.0,
                &Text::translate(key, &[]),
                active,
                hover,
            );
        }
    }
    /// LocalPlayer.respawn: the player comes back (the death screen's
    /// button, or at once with `immediate_respawn`).
    pub(super) fn respawn_player(&mut self) -> Result<()> {
        if self.remote.is_none() {
            // PlayerList.respawn removes the dead player, and Player.remove's
            // inventoryMenu.removed drops what the cursor held, whatever
            // keep_inventory says (the 20-tick branch handles a later respawn).
            if let Some(stack) = self.carried.take()
                && let Some(eye) = self.eye_position()
            {
                self.throw_from_eyes(stack, eye, false);
            }
            let keep = self.ui.rules.bool("keep_inventory") || self.spectator();
            self.experience.respawn(keep);
            // The guests are sent the respawned host as a new entity, not the dead body.
            if let Some(host) = self.lan.as_mut() {
                let id = host.host_entity;
                host.hub.respawned(id);
            }
            // Autosaves keep a login position; death must resolve the respawn point instead.
            self.level.position = None;
        }
        if self.remote.is_some() {
            self.ui.death_text = None;
            self.toggles.respawn();
            self.remote_respawn();
        } else if self.respawn_config.is_some() {
            // LocalPlayer.respawn: KeyMapping.resetToggleKeys.
            self.toggles.respawn();
            // PlayerList.respawn at the respawn anchor, once it is loaded.
            self.begin_anchor_respawn()?;
            self.screen = Screen::Playing;
            self.ui.death_text = None;
            self.spawn_player()?;
            self.capture(true);
        } else {
            // LocalPlayer.respawn: KeyMapping.resetToggleKeys.
            self.toggles.respawn();
            self.respawn_out_of_end()?;
            self.player = None;
            self.screen = Screen::Playing;
            self.ui.death_text = None;
            self.spawn_player()?;
            self.capture(true);
        }
        // ServerGamePacketListenerImpl.handleClientCommand: a hardcore world's
        // respawned player only watches.
        if self.remote.is_none() && self.level.hardcore {
            self.set_mode(GameMode::Spectator);
        }
        Ok(())
    }
    pub(super) fn death_click(&mut self) -> Result<()> {
        if self
            .ui
            .died_at
            .is_some_and(|t| t.elapsed().as_millis() < 1000)
        {
            return Ok(());
        }
        let b = self.gui_scale().unwrap_or_else(|| HudBatch::new([1, 1]));
        let (w, h, scale) = (b.width, b.height, b.scale);
        if let Some(opened) = self.ui.death_confirm {
            // ConfirmScreen.setDelay: both buttons wait 20 ticks.
            if opened.elapsed().as_millis() < 1000 {
                return Ok(());
            }
            let (title, _) = death_confirm_texts();
            let confirm = Confirm::new_with_scale(
                &self.gui.atlas.font,
                (w, h),
                scale,
                &title,
                &Text::literal(""),
            );
            if let Some(yes) = confirm.answer_at(self.cursor) {
                self.death_confirm_answer(yes)?;
            }
            return Ok(());
        }
        let hit = if ore_ui::mobile_ui_active() {
            let death_cause = self
                .ui
                .death_text
                .as_ref()
                .or_else(|| self.remote.as_ref().and_then(|r| r.death_message.as_ref()));
            let layout = ore_death_layout(
                &self.gui.atlas,
                (w, h),
                scale,
                self.level.hardcore,
                death_cause,
                self.experience.total,
            );
            layout
                .buttons
                .into_iter()
                .find(|([bx, by, bw, bh], _, _, _)| {
                    ore_ui::rect_contains_touch(*bx, *by, *bw, *bh, self.cursor.0, self.cursor.1)
                })
                .map(|(_, _, id, _)| id)
        } else {
            death_buttons(w, h, self.level.hardcore)
                .into_iter()
                .find(|d| ui::hovered(self.cursor, d.0, d.1, 200.0, 20.0))
                .map(|d| d.3)
        };
        // handleExitToTitleScreen: outside hardcore, Title Screen asks first.
        if hit == Some(1) && !self.level.hardcore {
            self.ui.death_confirm = Some(std::time::Instant::now());
            self.audio.play_button_click();
            return Ok(());
        }
        self.death_action(hit)
    }
    /// The confirm screen's answer: yes leaves the world, no respawns
    /// (`DeathScreen.handleExitToTitleScreen`'s callback).
    pub(super) fn death_confirm_answer(&mut self, yes: bool) -> Result<()> {
        self.ui.death_confirm = None;
        if yes {
            self.audio.play_button_click();
            self.close_world()
        } else {
            self.death_action(Some(0))
        }
    }
    /// A death screen button: 0 respawns (or spectates in hardcore), 1 leaves.
    fn death_action(&mut self, hit: Option<u8>) -> Result<()> {
        match hit {
            Some(0) => self.respawn_player()?,
            Some(1) => self.close_world()?,
            _ => {}
        }
        if hit.is_some() {
            self.audio.play_button_click();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Screen, pause_buttons, pause_icons};

    #[test]
    fn menu_blur_matches_vanilla_screen_backgrounds() {
        for screen in [
            Screen::Options,
            Screen::Stats,
            Screen::Advancements,
            Screen::WorldOptions,
        ] {
            assert!(screen.blurs_background(false));
            assert!(screen.blurs_background(true));
        }
        assert!(Screen::Paused.blurs_background(true));
        assert!(!Screen::Paused.blurs_background(false));
        for screen in [
            Screen::Playing,
            Screen::GameModeSwitcher,
            Screen::Chat,
            Screen::Creative,
            Screen::Inventory,
            Screen::Dead,
            Screen::CommandBlock,
            Screen::Win,
        ] {
            assert!(!screen.blurs_background(true));
            assert!(!screen.blurs_background(false));
        }
    }

    #[test]
    fn pause_menu_uses_disconnect_for_servers_and_keeps_world_options() {
        for (remote, label) in [(false, "menu.returnToMenu"), (true, "menu.disconnect")] {
            let buttons = pause_buttons(427.0, 240.0, remote, false);
            let quit = buttons.iter().find(|b| b.4 == 2).unwrap();
            assert_eq!(quit.3, label);
            assert!(quit.5);
            assert!(buttons.iter().any(|b| b.4 == 9 && b.5));
        }
    }

    #[test]
    fn server_links_adds_a_full_width_row_above_options() {
        let with = pause_buttons(427.0, 240.0, true, true);
        let without = pause_buttons(427.0, 240.0, true, false);
        let links = with.iter().find(|b| b.4 == 11).unwrap();
        assert_eq!(links.2, 204.0);
        assert_eq!(links.3, "menu.server_links");
        assert!(links.5);
        // The icon row sits above it; Options and Disconnect move down 24.
        let icons = pause_icons(427.0, 240.0, true);
        let y0_icons = ((240.0f32 - 190.0) * 0.25).floor() + 98.0;
        assert_eq!(icons[0].1, y0_icons);
        assert!(links.1 > icons[0].1);
        for b in &with {
            if b.4 == 1 || b.4 == 9 || b.4 == 2 {
                let same = without.iter().find(|o| o.4 == b.4).unwrap();
                assert_eq!(b.1, same.1 + 24.0 - 6.0, "{}", b.3);
            }
        }
    }
}
