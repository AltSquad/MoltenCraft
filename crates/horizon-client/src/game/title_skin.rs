//! Horizon's own: the player at the right of the title screen, turning, with the name under
//! it, and the Microsoft account (Android, where no launcher signs in: `horizon_client::msa`).
//! A tap on the player picks a skin image on the device, kept as skin.png in the game folder
//! and worn in the world too (seen here only: an offline skin reaches no server). Signed in,
//! the account's name and skin are the player's.
use super::Game;
use horizon_client::{
    hud::HudBatch,
    mobs::Mob,
    msa,
    ore_ui::{self, ButtonVariant},
    title::Mode,
};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// The worn skin's sprite name in the GUI atlas (a skin slot).
pub(super) const SKIN_LOCATION: &str = "horizon/custom_skin";

/// What the sign-in thread is doing, for the title screen to show.
#[derive(Clone, Default)]
enum SignIn {
    #[default]
    Idle,
    /// Waiting for the player at the verification page.
    Code { code: String, uri: String, shown: bool },
    Working,
    Failed(String),
}

/// What the sign-in thread hands the game.
#[derive(Default)]
struct Shared {
    state: SignIn,
    cancel: bool,
    /// A finished sign-in: the account, its tokens and its skin image.
    done: Option<(msa::Account, msa::Secrets, Option<Vec<u8>>)>,
}

#[derive(Default)]
pub(super) struct TitleSkin {
    model: Option<Mob>,
    /// The figure's turn (degrees), and when it was last drawn and dragged.
    turn: f32,
    drawn: Option<Instant>,
    dragged: Option<Instant>,
    /// skin.png and account.json were read (or found missing) this run.
    loaded: bool,
    /// A custom or the account's skin is in the atlas.
    pub(super) custom: bool,
    /// That skin has the slim arms.
    pub(super) slim: bool,
    /// The wardrobe's cape is in the atlas and worn.
    pub(super) cape: bool,
    /// The account's skin image and model, worn when the wardrobe wears none.
    account_skin: Option<(Vec<u8>, bool)>,
    /// The signed-in account.
    account: Option<msa::Account>,
    shared: Arc<Mutex<Shared>>,
}

/// Where the title's parts are (GUI units).
struct Layout {
    preview: [f32; 4],
    wardrobe_btn: [f32; 4],
    button: [f32; 4],
    panel: [f32; 4],
    panel_close: [f32; 4],
    panel_primary: [f32; 4],
    panel_secondary: [f32; 4],
}

impl Game<'_> {
    fn title_layout(batch: &HudBatch) -> Layout {
        let insets = ore_ui::safe_insets_gui(batch.scale);
        let [sx, sy, sw, sh] = insets.content_rect(batch.width, batch.height);
        let right_zone = (sw * 0.5 - 104.0).max(76.0);
        let cx = (sx + sw - right_zone * 0.5).floor();
        let half_w = (right_zone * 0.5 - 6.0).clamp(44.0, 56.0).floor();
        let preview_h = (sh * 0.44).clamp(64.0, 96.0).floor();
        let preview_y0 = (sy + (sh - preview_h - 62.0) * 0.5).max(sy + 8.0).floor();
        let preview_y1 = preview_y0 + preview_h;
        let preview = [cx - 35.0, preview_y0, cx + 35.0, preview_y1];
        let wardrobe_y = preview_y1 + 14.0;
        let wardrobe_btn = [cx - half_w, wardrobe_y, cx + half_w, wardrobe_y + 22.0];
        let btn_y = wardrobe_y + 26.0;
        let button = [cx - half_w, btn_y, cx + half_w, btn_y + 22.0];

        let pw = (sw - 20.0).min(276.0).max(200.0);
        let ph = (sh - 20.0).min(148.0).max(112.0);
        let px0 = (sx + (sw - pw) * 0.5).floor();
        let py0 = (sy + (sh - ph) * 0.5).floor();
        let px1 = px0 + pw;
        let py1 = py0 + ph;
        let close_sz = 20.0;
        let panel_close = [px1 - close_sz - 4.0, py0 + 4.0, px1 - 4.0, py0 + 4.0 + close_sz];
        let bw = ((pw - 24.0 - 6.0) * 0.5).floor();
        let by = py1 - 28.0;
        let panel_primary = [px0 + 12.0, by, px0 + 12.0 + bw, by + 22.0];
        let panel_secondary = [px0 + 12.0 + bw + 6.0, by, px1 - 12.0, by + 22.0];

        Layout {
            preview,
            wardrobe_btn,
            button,
            panel: [px0, py0, px1, py1],
            panel_close,
            panel_primary,
            panel_secondary,
        }
    }

    /// The title's main page shows the preview (never behind Options, dialogs, or prompts).
    fn title_skin_shown(&self) -> bool {
        self.screen == super::Screen::Playing
            && !self.dialog_open()
            && self.server_packs.prompt.is_none()
            && self.link_prompt.is_none()
            && self
                .title
                .as_ref()
                .is_some_and(|t| matches!(t.mode, Mode::Main))
    }

    fn sign_in_state(&self) -> SignIn {
        self.title_skin.shared.lock().map(|s| s.state.clone()).unwrap_or_default()
    }

    fn set_sign_in(&self, state: SignIn) {
        if let Ok(mut shared) = self.title_skin.shared.lock() {
            shared.state = state;
        }
    }

    /// A finger dragging from `start` (GUI units) on the player turns it; true when it did.
    pub(super) fn title_skin_drag(&mut self, start: (f32, f32), dx: f32, batch: &HudBatch) -> bool {
        if !self.title_skin_shown() {
            return false;
        }
        let bounds = if self.wardrobe.open {
            super::wardrobe::preview_bounds(batch)
        } else {
            Self::title_layout(batch).preview
        };
        let [x0, y0, x1, y1] = bounds;
        if !((x0..x1).contains(&start.0) && (y0..y1).contains(&start.1)) {
            return false;
        }
        self.title_skin.turn -= dx * 3.0;
        self.title_skin.dragged = Some(Instant::now());
        true
    }

    /// A tap at `at` (GUI units) on the title's own parts: the sign-in panel (cancel, or close
    /// a failure), the account button, the player (pick a skin). True when it took the tap.
    pub(super) fn title_skin_tap(&mut self, at: (f32, f32), batch: &HudBatch) -> bool {
        if !self.title_skin_shown() {
            return false;
        }
        if self.wardrobe.open {
            self.wardrobe_tap(at, batch);
            return true;
        }
        let inside = |[x0, y0, x1, y1]: [f32; 4]| {
            ore_ui::rect_contains_touch(x0, y0, x1 - x0, y1 - y0, at.0, at.1)
        };
        let layout = Self::title_layout(batch);
        match self.sign_in_state() {
            SignIn::Code { code, uri, .. } => {
                if inside(layout.panel_close) || inside(layout.panel_secondary) || !inside(layout.panel) {
                    if let Ok(mut shared) = self.title_skin.shared.lock() {
                        shared.cancel = true;
                        shared.state = SignIn::Idle;
                    }
                    return true;
                }
                if inside(layout.panel_primary) {
                    horizon_client::event_loop::copy_text(&code);
                    horizon_client::event_loop::open_url(&uri);
                }
                return true;
            }
            SignIn::Working => {
                if inside(layout.panel_close) || inside(layout.panel_secondary) || !inside(layout.panel) {
                    if let Ok(mut shared) = self.title_skin.shared.lock() {
                        shared.cancel = true;
                        shared.state = SignIn::Idle;
                    }
                }
                return true;
            }
            SignIn::Failed(_) => {
                if inside(layout.panel_close) || inside(layout.panel_secondary) || !inside(layout.panel) || inside(layout.panel_primary) {
                    self.set_sign_in(SignIn::Idle);
                }
                return true;
            }
            SignIn::Idle => {}
        }
        if inside(layout.button) {
            if self.title_skin.account.is_some() {
                self.sign_out();
            } else {
                self.start_sign_in();
            }
            return true;
        }
        if inside(layout.wardrobe_btn) {
            self.open_wardrobe();
            return true;
        }
        let [x0, y0, x1, y1] = layout.preview;
        if inside([x0, y0, x1, y1 + 14.0]) {
            self.open_wardrobe();
            return true;
        }
        false
    }

    fn start_sign_in(&mut self) {
        let Some(client_id) = msa::client_id() else {
            self.set_sign_in(SignIn::Failed(
                "This build has no Microsoft app (client ID) yet.".into(),
            ));
            return;
        };
        let shared = self.title_skin.shared.clone();
        if let Ok(mut s) = shared.lock() {
            *s = Shared {
                state: SignIn::Working,
                ..Default::default()
            };
        }
        let spawned = std::thread::Builder::new()
            .name("Microsoft sign-in".into())
            .spawn(move || {
                let ep = msa::Endpoints::live();
                let set = |state: SignIn| {
                    if let Ok(mut s) = shared.lock() {
                        s.state = state;
                    }
                };
                let result = msa::device_code(&ep, &client_id).and_then(|code| {
                    set(SignIn::Code {
                        code: code.user_code.clone(),
                        uri: code.verification_uri.clone(),
                        shown: false,
                    });
                    let cancelled = || shared.lock().map_or(true, |s| s.cancel);
                    let tokens = msa::wait_for_sign_in(&ep, &client_id, &code, &cancelled)?;
                    set(SignIn::Working);
                    msa::finish_sign_in(&ep, tokens)
                });
                match result {
                    Ok((account, secrets)) => {
                        let _ = msa::save(&account, &secrets);
                        let skin = account
                            .skin
                            .as_ref()
                            .and_then(|(url, _)| msa::download(url).ok());
                        if let Ok(mut s) = shared.lock() {
                            s.done = Some((account, secrets, skin));
                            s.state = SignIn::Idle;
                        }
                    }
                    Err(e) => {
                        if let Ok(mut s) = shared.lock()
                            && !s.cancel
                        {
                            s.state = SignIn::Failed(e);
                        }
                    }
                }
            });
        if spawned.is_err() {
            self.set_sign_in(SignIn::Failed("Could not start the sign-in.".into()));
        }
    }

    /// A kept account: its token renewed, its name and skin brought up to date (a thread).
    fn renew_account(&mut self, secrets: msa::Secrets) {
        let Some(client_id) = msa::client_id() else {
            return;
        };
        let shared = self.title_skin.shared.clone();
        let _ = std::thread::Builder::new()
            .name("Microsoft renew".into())
            .spawn(move || {
                let ep = msa::Endpoints::live();
                match msa::renew(&ep, &client_id, secrets) {
                    Ok((account, secrets)) => {
                        let _ = msa::save(&account, &secrets);
                        let skin = account
                            .skin
                            .as_ref()
                            .and_then(|(url, _)| msa::download(url).ok());
                        if let Ok(mut s) = shared.lock() {
                            s.done = Some((account, secrets, skin));
                        }
                    }
                    Err(e) => log::warn!("Horizon: the Microsoft account was not renewed: {e}"),
                }
            });
    }

    fn sign_out(&mut self) {
        msa::forget();
        horizon_client::auth::clear_current();
        self.title_skin.account = None;
        self.title_skin.account_skin = None;
        self.options.player_name = None;
        self.wardrobe_wear();
    }

    /// An account signed in or renewed: it is the player from now on.
    fn use_account(
        &mut self,
        account: msa::Account,
        secrets: &msa::Secrets,
        skin: Option<Vec<u8>>,
    ) {
        if let Some(session) = msa::session(&account, secrets) {
            horizon_client::auth::set_current(session);
            self.options.player_name = Some(account.name.clone());
        }
        let slim = account.skin.as_ref().is_some_and(|(_, model)| model == "slim");
        if let Some(bytes) = skin {
            self.title_skin.account_skin = Some((bytes, slim));
        }
        self.title_skin.account = Some(account);
        self.wardrobe_wear();
    }

    /// Once: skin.png and the kept account. A token with an hour left plays at once, renewed
    /// meanwhile; an older one only once renewed.
    fn load_title_skin(&mut self) {
        if std::mem::replace(&mut self.title_skin.loaded, true) {
            return;
        }
        self.wardrobe_wear();
        if let Some((account, secrets)) = msa::load() {
            if secrets.fresh(3600) {
                self.use_account(account, &secrets, None);
            } else {
                self.title_skin.account = Some(account);
            }
            self.renew_account(secrets);
        }
    }

    /// No skin of the wardrobe's: the account's, else the name's default.
    pub(super) fn wear_default_skin(&mut self) {
        if let Some((bytes, slim)) = self.title_skin.account_skin.clone()
            && self.wear_skin(&bytes, slim)
        {
            return;
        }
        self.title_skin.custom = false;
        self.title_skin.slim = false;
        if let Some(m) = self.player_model.as_mut() {
            // The next skin update gives it the profile's default again.
            m.skin = None;
        }
    }

    pub(super) fn wear_skin(&mut self, bytes: &[u8], slim: bool) -> bool {
        let skin = horizon_client::hud::decode_bytes(bytes)
            .ok()
            .and_then(|(w, h, rgba)| horizon_client::skins::process_legacy_skin(w, h, &rgba));
        let Some(rgba) = skin else {
            log::warn!("Horizon: the image is not a 64x64 or 64x32 skin");
            return false;
        };
        self.store_skin(SKIN_LOCATION.into(), rgba);
        self.title_skin.custom = true;
        self.title_skin.slim = slim;
        if let Some(m) = self.player_model.as_mut() {
            m.skin = Some(SKIN_LOCATION.into());
            m.slim = slim;
        }
        true
    }

    pub(super) fn draw_title_skin(&mut self, batch: &mut HudBatch) {
        // The player's model comes with the world's resources, a moment after the title.
        if !self.title_skin_shown() || !self.res.rest_ready() {
            return;
        }
        self.load_title_skin();
        let done = self
            .title_skin
            .shared
            .lock()
            .ok()
            .and_then(|mut s| s.done.take());
        if let Some((account, secrets, skin)) = done {
            self.use_account(account, &secrets, skin);
        }
        if self.wardrobe.open {
            self.draw_wardrobe(batch);
            return;
        }
        let layout = Self::title_layout(batch);
        let [_, _, _, y1] = layout.preview;
        let cx = ((layout.preview[0] + layout.preview[2]) * 0.5).floor();
        let name = self.options.player_name();
        let figure_size = ((layout.preview[3] - layout.preview[1]) * 0.5).clamp(34.0, 48.0);
        self.draw_player_figure(batch, layout.preview, figure_size);
        let white = ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY);
        let secondary = ore_ui::argb_to_abgr(ore_ui::TEXT_SECONDARY);
        let danger = ore_ui::argb_to_abgr(ore_ui::TEXT_DANGER);
        let warning = ore_ui::argb_to_abgr(ore_ui::TEXT_WARNING);
        let atlas = &self.gui.atlas;
        let centred = |batch: &mut HudBatch, text: &str, x: f32, y: f32, color: u32| {
            let tw = HudBatch::text_width(atlas, text);
            batch.text(atlas, text, (x - tw * 0.5).floor(), y, color, true);
        };
        centred(batch, &name, cx, y1 + 3.0, white);

        // Dressing Room Ore UI button directly under the player figure.
        let [wx0, wy0, wx1, wy1] = layout.wardrobe_btn;
        let w_hover = ore_ui::rect_contains_touch(
            wx0,
            wy0,
            wx1 - wx0,
            wy1 - wy0,
            self.cursor.0,
            self.cursor.1,
        );
        ore_ui::button(
            batch,
            atlas,
            wx0,
            wy0,
            wx1 - wx0,
            wy1 - wy0,
            "Dressing Room",
            ButtonVariant::Secondary,
            true,
            w_hover,
            false,
        );

        // Microsoft Account Ore UI button.
        let [bx0, by0, bx1, by1] = layout.button;
        let b_hover = ore_ui::rect_contains_touch(
            bx0,
            by0,
            bx1 - bx0,
            by1 - by0,
            self.cursor.0,
            self.cursor.1,
        );
        let signed_in = self.title_skin.account.is_some();
        let label = if signed_in { "Sign Out" } else { "Sign In" };
        ore_ui::button(
            batch,
            atlas,
            bx0,
            by0,
            bx1 - bx0,
            by1 - by0,
            label,
            if signed_in {
                ButtonVariant::Secondary
            } else {
                ButtonVariant::Light
            },
            true,
            b_hover,
            false,
        );

        // The Ore UI Microsoft Account modal card over everything.
        let state = self.sign_in_state();
        if matches!(state, SignIn::Idle) {
            return;
        }
        ore_ui::screen_backdrop(batch, atlas, true);
        let [px0, py0, px1, py1] = layout.panel;
        let pw = px1 - px0;
        let ph = py1 - py0;
        let pcx = (px0 + px1) * 0.5;
        ore_ui::panel(batch, atlas, px0, py0, pw, ph, true);
        ore_ui::header_bar(batch, atlas, px0, py0, pw, 28.0, "Microsoft Account", true);
        let [cx0, cy0, cx1, cy1] = layout.panel_close;
        let c_hover = ore_ui::rect_contains_touch(
            cx0,
            cy0,
            cx1 - cx0,
            cy1 - cy0,
            self.cursor.0,
            self.cursor.1,
        );
        ore_ui::close_button(batch, atlas, cx0, cy0, cx1 - cx0, c_hover, false);

        let body_y = py0 + 38.0;
        let [pr0, pr1_y, pr1_x, pr_y1] = layout.panel_primary;
        let [sc0, sc_y0, sc1, sc_y1] = layout.panel_secondary;
        match state {
            SignIn::Idle => {}
            SignIn::Working => {
                centred(batch, "Connecting to Microsoft...", pcx, body_y + 18.0, white);
                centred(batch, "Please wait", pcx, body_y + 32.0, secondary);
                let sc_hover = ore_ui::rect_contains_touch(
                    sc0,
                    sc_y0,
                    sc1 - sc0,
                    sc_y1 - sc_y0,
                    self.cursor.0,
                    self.cursor.1,
                );
                ore_ui::button(
                    batch,
                    atlas,
                    px0 + 12.0,
                    sc_y0,
                    pw - 24.0,
                    sc_y1 - sc_y0,
                    "Cancel",
                    ButtonVariant::Secondary,
                    true,
                    sc_hover,
                    false,
                );
            }
            SignIn::Code { code, uri, shown } => {
                if !shown {
                    horizon_client::event_loop::copy_text(&code);
                    horizon_client::event_loop::open_url(&uri);
                    self.set_sign_in(SignIn::Code {
                        code: code.clone(),
                        uri: uri.clone(),
                        shown: true,
                    });
                }
                centred(batch, &format!("Open {uri}"), pcx, body_y, white);
                centred(
                    batch,
                    "Enter this code (copied to clipboard):",
                    pcx,
                    body_y + 12.0,
                    secondary,
                );
                ore_ui::inset_well(batch, atlas, px0 + 24.0, body_y + 26.0, pw - 48.0, 24.0);
                centred(batch, &code, pcx, body_y + 34.0, warning);

                let p_hover = ore_ui::rect_contains_touch(
                    pr0,
                    pr1_y,
                    pr1_x - pr0,
                    pr_y1 - pr1_y,
                    self.cursor.0,
                    self.cursor.1,
                );
                let s_hover = ore_ui::rect_contains_touch(
                    sc0,
                    sc_y0,
                    sc1 - sc0,
                    sc_y1 - sc_y0,
                    self.cursor.0,
                    self.cursor.1,
                );
                ore_ui::button(
                    batch,
                    atlas,
                    pr0,
                    pr1_y,
                    pr1_x - pr0,
                    pr_y1 - pr1_y,
                    "Open Page",
                    ButtonVariant::Primary,
                    true,
                    p_hover,
                    false,
                );
                ore_ui::button(
                    batch,
                    atlas,
                    sc0,
                    sc_y0,
                    sc1 - sc0,
                    sc_y1 - sc_y0,
                    "Cancel",
                    ButtonVariant::Secondary,
                    true,
                    s_hover,
                    false,
                );
            }
            SignIn::Failed(message) => {
                centred(batch, "Sign-in failed", pcx, body_y + 2.0, danger);
                for (i, line) in horizon_client::multiplayer::wrap(&message, pw - 28.0, atlas)
                    .iter()
                    .take(4)
                    .enumerate()
                {
                    centred(batch, line, pcx, body_y + 16.0 + i as f32 * 10.0, white);
                }
                let s_hover = ore_ui::rect_contains_touch(
                    px0 + 12.0,
                    sc_y0,
                    pw - 24.0,
                    sc_y1 - sc_y0,
                    self.cursor.0,
                    self.cursor.1,
                );
                ore_ui::button(
                    batch,
                    atlas,
                    px0 + 12.0,
                    sc_y0,
                    pw - 24.0,
                    sc_y1 - sc_y0,
                    "Close",
                    ButtonVariant::Secondary,
                    true,
                    s_hover,
                    false,
                );
            }
        }
    }


    /// The player turning in `bounds` (GUI units), `size` pixels a block: the worn skin (or
    /// the name's default) and cape.
    pub(super) fn draw_player_figure(&mut self, batch: &mut HudBatch, bounds: [f32; 4], size: f32) {
        let Some(kind) = self.res.player_type().clone() else {
            return;
        };
        // It turns by itself, but not for a while after a finger turned it.
        let now = Instant::now();
        let dt = self
            .title_skin
            .drawn
            .replace(now)
            .map_or(0.0, |t| now.duration_since(t).as_secs_f32().min(0.1));
        if self.title_skin.dragged.is_none_or(|t| t.elapsed().as_secs_f32() > 2.0) {
            self.title_skin.turn += dt * 40.0;
        }
        let model = self
            .title_skin
            .model
            .get_or_insert_with(|| Mob::new(0, kind, horizon_core::geometry::Vec3::ZERO, 0.0));
        let mut m = model.clone();
        let yaw = 180.0 + self.title_skin.turn;
        m.previous = m.position;
        m.body_yaw = yaw;
        m.previous_body_yaw = yaw;
        m.head_yaw = yaw;
        m.previous_head_yaw = yaw;
        m.head_pitch = 0.0;
        m.previous_head_pitch = 0.0;
        // The skin the world shows: the worn one, else the name's default
        // (DefaultPlayerSkin.get of the offline UUID), slim or wide.
        if self.title_skin.custom {
            m.skin = Some(SKIN_LOCATION.into());
            m.slim = self.title_skin.slim;
        } else {
            let name = self.options.player_name();
            let uuid = horizon_protocol::crypto::offline_uuid(&name);
            let skin = horizon_client::tab_list::default_skin(uuid);
            m.skin = Some(skin.into());
            m.slim = skin.contains("/slim/");
        }
        let camera = glam::DVec3::new(m.position.x, m.position.y, m.position.z);
        let [x0, y0, x1, y1] = bounds;
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let atlas = &self.gui.atlas;
        let lookup = |name: &str| atlas.sprites.get(name).map(|r| [r.u0, r.v0, r.u1, r.v1]);
        let mut verts = Vec::new();
        horizon_client::mobs::render::render_with(
            &m,
            1.0,
            camera,
            &lookup,
            240 | 240 << 8,
            self.res.mob_data(),
            &[],
            &mut verts,
        );
        self.cape_geometry(&m, camera, 1.0, 240 | 240 << 8, &mut verts);
        let gui = glam::Mat4::from_translation(glam::Vec3::new(cx, cy, 0.0))
            * glam::Mat4::from_scale(glam::Vec3::new(size, size, -size))
            * glam::Mat4::from_translation(glam::Vec3::new(0.0, 0.9, 0.0))
            * glam::Mat4::from_rotation_z(std::f32::consts::PI);
        let quads = super::perspective::player_preview_quads(verts, gui, None, &atlas.sprites);
        let start = batch.vertices.len();
        for (_, p, uv, color) in quads {
            batch.quad_3d(p, uv, color);
        }
        batch.depth_since(start, bounds);
    }
}
