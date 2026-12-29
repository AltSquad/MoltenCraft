//! Player settings persisted in `options.txt` with vanilla's keys and value
//! encodings (Options.processOptions); lines Horizon does not know are kept.
//! The option screens live in `options_ui`.
use crate::keybinds::KeyBinds;
use crate::options_file::{OptionsFile, V};
use std::{fs, path::Path};

pub use horizon_client_core::sound_source::SOUND_SOURCES;

/// Horizon's touch and mobile UI profile settings (`horizon-touch.txt` beside `options.txt`).
pub const TOUCH_FILE: &str = "horizon-touch.txt";

/// Per-source volumes for the mixer (soundCategory_* except master).
static SOURCE_VOLUMES: std::sync::RwLock<[f32; 11]> = std::sync::RwLock::new([1.0; 11]);
pub fn set_source_volumes(volumes: [f32; 11]) {
    *SOURCE_VOLUMES.write().unwrap_or_else(|e| e.into_inner()) = volumes;
}
/// The SoundSource an event plays on. Vanilla callers pick the source; this
/// follows their conventions by event family.
pub fn sound_source(event: &str) -> usize {
    let e = event.trim_start_matches("minecraft:");
    let index = |name: &str| SOUND_SOURCES.iter().position(|n| *n == name).unwrap_or(0);
    const HOSTILE: [&str; 25] = [
        "zombie",
        "skeleton",
        "creeper",
        "spider",
        "cave_spider",
        "enderman",
        "witch",
        "slime",
        "magma_cube",
        "blaze",
        "ghast",
        "drowned",
        "husk",
        "stray",
        "phantom",
        "pillager",
        "vindicator",
        "evoker",
        "illusioner",
        "ravager",
        "guardian",
        "elder_guardian",
        "silverfish",
        "zombified_piglin",
        "wither_skeleton",
    ];
    if e == "block.potent_sulfur.noxious_gas" {
        // PotentSulfurBlock.animateTick, its only caller, plays it as AMBIENT.
        index("ambient")
    } else if e.starts_with("music_disc.") {
        index("record")
    } else if e.starts_with("music.") {
        index("music")
    } else if e.starts_with("weather.") || e.starts_with("entity.lightning_bolt") {
        index("weather")
    } else if e.starts_with("block.") {
        index("block")
    } else if e.starts_with("ambient.") {
        index("ambient")
    } else if e.starts_with("ui.") {
        index("ui")
    } else if e.starts_with("entity.player.")
        || e.starts_with("item.")
        || e.starts_with("entity.item.")
        || e.starts_with("entity.experience_orb")
        || e.starts_with("entity.arrow")
    {
        index("player")
    } else if let Some(rest) = e.strip_prefix("entity.") {
        let mob = rest.split('.').next().unwrap_or("");
        if HOSTILE.contains(&mob) {
            index("hostile")
        } else {
            index("neutral")
        }
    } else {
        index("master")
    }
}
/// Volume multiplier of a sound source by index.
pub fn source_volume(i: usize) -> f32 {
    if i == 0 {
        1.0
    } else {
        SOURCE_VOLUMES.read().unwrap_or_else(|e| e.into_inner())[i]
    }
}

#[derive(Clone, Debug)]
pub struct Settings {
    /// Degrees, 30..=110 (options.txt stores (fov - 70) / 40).
    pub fov: f32,
    /// Chunks, 2..=32.
    pub render_distance: i32,
    /// Chunks, 5..=32.
    pub simulation_distance: i32,
    /// 0..1, vanilla default 0.5.
    pub sensitivity: f32,
    /// 0..1 (soundCategory_master).
    pub master_volume: f32,
    /// Volumes of every other sound source, indexed like SOUND_SOURCES.
    pub volumes: [f32; 11],
    /// Requested scale (0 = auto); rendering caps it to the current framebuffer.
    pub gui_scale: u32,
    pub view_bobbing: bool,
    /// Brightness 0..1 (gamma).
    pub gamma: f32,
    /// 10..=260 (260 = unlimited).
    pub max_fps: u32,
    pub vsync: bool,
    pub fullscreen: bool,
    /// Smooth lighting (ao).
    pub smooth_lighting: bool,
    /// "false", "fast" or "true" (renderClouds).
    pub clouds: String,
    pub cloud_range: i32,
    /// 0 all, 1 decreased, 2 minimal.
    pub particles: u8,
    pub entity_distance: f32,
    pub entity_shadows: bool,
    pub biome_blend: i32,
    /// "fast", "fancy", "fabulous" or "custom".
    pub graphics_preset: String,
    pub mipmap_levels: i32,
    pub weather_radius: i32,
    pub chunk_fade: f32,
    pub vignette: bool,
    pub autosave_indicator: bool,
    pub cutout_leaves: bool,
    pub improved_transparency: bool,
    /// 0 off, 1 crosshair, 2 hotbar.
    pub attack_indicator: u8,
    pub inactivity_fps_limit: String,
    pub prioritize_chunk_updates: u8,
    pub menu_blur: i32,
    pub invert_y: bool,
    pub mouse_wheel_sensitivity: f32,
    pub discrete_scroll: bool,
    pub toggle_crouch: bool,
    pub toggle_sprint: bool,
    pub auto_jump: bool,
    pub language: String,
    pub force_unicode: bool,
    pub japanese_glyphs: bool,
    pub chat_visibility: u8,
    pub chat_colors: bool,
    pub chat_links: bool,
    pub chat_links_prompt: bool,
    pub chat_opacity: f32,
    pub text_background_opacity: f32,
    pub chat_scale: f32,
    pub chat_width: f32,
    pub chat_height_focused: f32,
    pub chat_height_unfocused: f32,
    pub chat_line_spacing: f32,
    pub auto_suggestions: bool,
    pub reduced_debug_info: bool,
    pub high_contrast: bool,
    /// `showSubtitles`: the closed-caption overlay.
    pub show_subtitles: bool,
    /// `notificationDisplayTime`: a multiplier for subtitle and toast times.
    pub notification_display_time: f32,
    pub main_hand_left: bool,
    /// Enabled resource packs, bottom first (resourcePacks).
    pub resource_packs: Vec<String>,
    pub keys: KeyBinds,
    /// Every option in its stored form (the typed fields above mirror it).
    pub file: OptionsFile,
    pub invert_x: bool,
    /// Allow widgets to replace the default mouse cursor icon.
    pub allow_cursor_changes: bool,
    pub toggle_attack: bool,
    pub toggle_use: bool,
    /// Taps of the sprint key counted as double taps (sprintWindow).
    pub sprint_window: i32,
    /// Horizon's own graphics settings (`horizon-graphics.txt`, not options.txt).
    pub horizon: crate::graphics::Graphics,
    /// Controller settings (`horizon-controller.txt`, Horizon's own).
    pub controller: crate::gamepad::PadSettings,
    /// Horizon's optional extras (`horizon-extras.txt`), all off by default.
    pub extras: crate::extras::Extras,
    /// The Horizon mods turned on (`horizon-mods.txt`), all off by default.
    pub mods: crate::mod_list::ModList,
    /// The packs in `shaderpacks/`, listed when the Shader Packs page opens; the pick is
    /// `horizon.shader_pack`.
    pub shader_packs: Vec<crate::shader_pack_list::Entry>,
    /// Touch control scheme: `0` = Joystick+Aim, `1` = Joystick+Tap, `2` = Classic D-Pad+Tap.
    pub touch_scheme: u8,
    /// Touch button scale multiplier (`0.6..=1.5`, default `1.0`).
    pub touch_button_scale: f32,
    /// Touch controls opacity (`0.2..=1.0`, default `0.75`).
    pub touch_opacity: f32,
    /// Touch look sensitivity multiplier (`0.25..=2.5`, default `1.0`).
    pub touch_sensitivity: f32,
    /// Haptic feedback on touch interactions (default `true`).
    pub touch_haptics: bool,
    /// Left-handed mirrored touch layout (default `false`).
    pub touch_left_handed: bool,
    /// Swap Jump and Sneak touch buttons (default `false`).
    pub touch_swap_jump_sneak: bool,
    /// Two-finger pinch gesture to zoom/change camera perspective (default `false`, off by default).
    pub touch_pinch_camera: bool,
    /// Customizable 5th top-bar touch button action:
    /// `0` = Players (Tab), `1` = Debug (F3), `2` = Screenshot (F2),
    /// `3` = Hide HUD (F1), `4` = Drop Item (Q), `5` = Hidden.
    pub touch_top_button: u8,
    /// Optional automatic conversion of Java `.jar` / Bedrock `.mcpack`/`.mcaddon` to `.hmod` on import.
    pub mod_auto_convert: bool,
    /// UI layout profile: `0` = Pocket (mobile default), `1` = Classic (desktop default).
    pub ui_profile: u8,
    /// Dynamic Ore UI accent preset (`0..ore_ui::ACCENT_PRESET_COUNT`, default `0` = Creeper Green).
    pub accent_mode: u8,
    /// Use Android Monet / system wallpaper colour as the Ore UI accent (default `false`).
    pub accent_monet: bool,
    /// Custom Ore UI accent hue in degrees (`0.0..=360.0`, default `106.0` = Creeper Green).
    pub accent_hue: f32,
    /// Per-control custom touch position offsets `(control_id, dx, dy)` in GUI pixels.
    pub touch_custom_offsets: Vec<(String, f32, f32)>,
    /// Per-control custom touch scales `(control_id, scale)` clamped to `0.6..=1.6`.
    pub touch_custom_scales: Vec<(String, f32)>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            fov: 70.0,
            render_distance: 12,
            simulation_distance: 12,
            sensitivity: 0.5,
            master_volume: 1.0,
            volumes: [1.0; 11],
            gui_scale: 0,
            view_bobbing: true,
            gamma: 0.5,
            // Vanilla's default, as for an options.txt without the key: a
            // capped frame rate leaves the cores idle when VSync is off.
            max_fps: 120,
            vsync: true,
            fullscreen: false,
            smooth_lighting: true,
            clouds: "true".into(),
            cloud_range: 128,
            particles: 0,
            entity_distance: 1.0,
            entity_shadows: true,
            biome_blend: 2,
            graphics_preset: "fancy".into(),
            mipmap_levels: 4,
            weather_radius: 10,
            chunk_fade: 0.75,
            vignette: true,
            autosave_indicator: true,
            cutout_leaves: true,
            improved_transparency: false,
            attack_indicator: 1,
            inactivity_fps_limit: "afk".into(),
            prioritize_chunk_updates: 0,
            menu_blur: 5,
            invert_y: false,
            mouse_wheel_sensitivity: 1.0,
            discrete_scroll: false,
            allow_cursor_changes: true,
            toggle_crouch: false,
            toggle_sprint: false,
            auto_jump: cfg!(target_os = "android"),
            language: "en_us".into(),
            force_unicode: false,
            japanese_glyphs: false,
            chat_visibility: 0,
            chat_colors: true,
            chat_links: true,
            chat_links_prompt: true,
            chat_opacity: 1.0,
            text_background_opacity: 0.5,
            chat_scale: 1.0,
            chat_width: 1.0,
            chat_height_focused: 1.0,
            chat_height_unfocused: 70.0 / 160.0,
            chat_line_spacing: 0.0,
            auto_suggestions: true,
            reduced_debug_info: false,
            high_contrast: false,
            show_subtitles: false,
            notification_display_time: 1.0,
            main_hand_left: false,
            resource_packs: Vec::new(),
            keys: KeyBinds::default(),
            file: OptionsFile::default(),
            invert_x: false,
            toggle_attack: false,
            toggle_use: false,
            sprint_window: 7,
            horizon: Default::default(),
            controller: Default::default(),
            extras: Default::default(),
            mods: Default::default(),
            shader_packs: Vec::new(),
            touch_scheme: 0,
            touch_button_scale: 1.0,
            touch_opacity: 0.75,
            touch_sensitivity: 1.0,
            touch_haptics: true,
            touch_left_handed: false,
            touch_swap_jump_sneak: false,
            touch_pinch_camera: false,
            touch_top_button: 0,
            mod_auto_convert: false,
            ui_profile: if cfg!(target_os = "android") { 0 } else { 1 },
            accent_mode: 0,
            accent_monet: false,
            accent_hue: crate::ore_ui::DEFAULT_ACCENT_HUE,
            touch_custom_offsets: Vec::new(),
            touch_custom_scales: Vec::new(),
        }
    }
}
fn put_f(f: &mut OptionsFile, key: &str, v: f32) {
    if v != f.double(key) as f32 {
        f.set(key, V::Double(f64::from(v)));
    }
}
fn put_i(f: &mut OptionsFile, key: &str, v: i32) {
    if v != f.int(key) {
        f.set(key, V::Int(v));
    }
}
fn put_b(f: &mut OptionsFile, key: &str, v: bool) {
    if v != f.bool(key) {
        f.set(key, V::Bool(v));
    }
}
fn put_name(f: &mut OptionsFile, key: &str, v: &str) {
    if v != f.name(key) {
        f.set_name(key, v);
    }
}
fn put_s(f: &mut OptionsFile, key: &str, v: &str) {
    if v != f.string(key) {
        f.set(key, V::Str(v.to_owned()));
    }
}
impl Settings {
    pub fn load(path: &Path) -> Self {
        let horizon = path
            .parent()
            .map(crate::graphics::Graphics::load)
            .unwrap_or_default();
        let controller = path
            .parent()
            .map(crate::gamepad::PadSettings::load)
            .unwrap_or_default();
        let extras = path
            .parent()
            .map(crate::extras::Extras::load)
            .unwrap_or_default();
        let mods = path
            .parent()
            .map(crate::mod_list::ModList::load)
            .unwrap_or_default();
        let mut settings = match fs::read(path) {
            Ok(bytes) => Self {
                horizon,
                controller,
                extras,
                mods,
                ..Self::parse(&String::from_utf8_lossy(&bytes))
            },
            Err(_) => Self {
                horizon,
                controller,
                extras,
                mods,
                ..Self::default()
            },
        };
        if let Some(dir) = path.parent()
            && let Ok(text) = fs::read_to_string(dir.join(TOUCH_FILE))
        {
            settings.apply_touch_lines(&text);
        }
        crate::ore_ui::set_ui_profile(settings.ui_profile);
        crate::ore_ui::set_accent_mode(settings.accent_mode);
        crate::ore_ui::set_accent_monet(settings.accent_monet);
        crate::ore_ui::set_accent_hue(settings.accent_hue);
        crate::ore_ui::set_mod_auto_convert(settings.mod_auto_convert);
        settings.describe_for_crashes();
        settings
    }
    /// The render settings and resource packs a crash report lists.
    fn describe_for_crashes(&self) {
        let on = |b: bool| if b { "on" } else { "off" };
        let scale = match self.gui_scale {
            0 => "auto".to_owned(),
            n => n.to_string(),
        };
        crate::crash::set_detail(
            "Render Settings",
            format!(
                "render distance {}, simulation distance {}, graphics {}, FOV {:.0}, max FPS {}, VSync {}, fullscreen {}, GUI scale {scale}, smooth lighting {}, clouds {}, biome blend {}, mipmap levels {}",
                self.render_distance,
                self.simulation_distance,
                self.graphics_preset,
                self.fov,
                if self.max_fps >= 260 {
                    "unlimited".to_owned()
                } else {
                    self.max_fps.to_string()
                },
                on(self.vsync),
                on(self.fullscreen),
                on(self.smooth_lighting),
                self.clouds,
                self.biome_blend,
                self.mipmap_levels,
            ),
        );
        crate::crash::set_detail(
            "Resource Packs",
            if self.resource_packs.is_empty() {
                "vanilla".to_owned()
            } else {
                self.resource_packs.join(", ")
            },
        );
    }
    pub fn parse(text: &str) -> Self {
        let mut s = Self::from_file(OptionsFile::parse(text));
        if cfg!(target_os = "android")
            && !text.lines().any(|line| {
                line.split_once(':')
                    .is_some_and(|(k, _)| k.trim() == "autoJump")
            })
        {
            s.auto_jump = true;
        }
        s.apply_touch_lines(text);
        crate::ore_ui::set_accent_mode(s.accent_mode);
        crate::ore_ui::set_accent_monet(s.accent_monet);
        crate::ore_ui::set_accent_hue(s.accent_hue);
        crate::ore_ui::set_mod_auto_convert(s.mod_auto_convert);
        s
    }
    /// Per-control custom touch offset `(dx, dy)` in GUI pixels (defaults to `(0.0, 0.0)`).
    pub fn touch_offset(&self, id: &str) -> (f32, f32) {
        self.touch_custom_offsets
            .iter()
            .find(|(k, _, _)| k == id)
            .map(|(_, dx, dy)| {
                (
                    if dx.is_finite() { *dx } else { 0.0_f32 },
                    if dy.is_finite() { *dy } else { 0.0_f32 },
                )
            })
            .unwrap_or((0.0_f32, 0.0_f32))
    }
    /// Set or clear a per-control custom touch offset `(dx, dy)` in GUI pixels.
    pub fn set_touch_offset(&mut self, id: &str, dx: f32, dy: f32) {
        if id.is_empty() || id.contains([':', '\n', '\r']) || !dx.is_finite() || !dy.is_finite() {
            return;
        }
        if dx.abs() < 1e-3_f32 && dy.abs() < 1e-3_f32 {
            self.touch_custom_offsets.retain(|(k, _, _)| k != id);
            return;
        }
        if let Some(entry) = self.touch_custom_offsets.iter_mut().find(|(k, _, _)| k == id) {
            entry.1 = dx;
            entry.2 = dy;
        } else {
            self.touch_custom_offsets.push((id.to_owned(), dx, dy));
        }
    }
    /// Per-control custom touch scale multiplier (defaults to `1.0`, clamped `0.6..=1.6`).
    pub fn touch_scale_for(&self, id: &str) -> f32 {
        self.touch_custom_scales
            .iter()
            .find(|(k, _)| k == id)
            .map(|(_, s)| {
                if s.is_finite() {
                    s.clamp(0.6_f32, 1.6_f32)
                } else {
                    1.0_f32
                }
            })
            .unwrap_or(1.0_f32)
    }
    /// Set or clear a per-control custom touch scale multiplier (clamped `0.6..=1.6`).
    pub fn set_touch_scale(&mut self, id: &str, scale: f32) {
        if id.is_empty() || id.contains([':', '\n', '\r']) || !scale.is_finite() {
            return;
        }
        let s = scale.clamp(0.6_f32, 1.6_f32);
        if (s - 1.0_f32).abs() < 1e-4_f32 {
            self.touch_custom_scales.retain(|(k, _)| k != id);
            return;
        }
        if let Some(entry) = self.touch_custom_scales.iter_mut().find(|(k, _)| k == id) {
            entry.1 = s;
        } else {
            self.touch_custom_scales.push((id.to_owned(), s));
        }
    }
    /// Reset all per-control custom touch offsets and scales to their defaults.
    pub fn reset_touch_layout(&mut self) {
        self.touch_custom_offsets.clear();
        self.touch_custom_scales.clear();
    }
    /// Apply touch and UI profile settings from `key:value` lines (`horizon-touch.txt`
    /// or inline in an options buffer), clamping numeric fields to valid ranges and
    /// leaving missing or invalid keys untouched.
    pub fn apply_touch_lines(&mut self, text: &str) {
        let mut saw_accent_mode: Option<u8> = None;
        let mut saw_accent_monet = false;
        let mut saw_accent_hue = false;
        for line in text.lines() {
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "touchScheme" => {
                    if let Ok(v) = value.parse::<u8>() {
                        self.touch_scheme = v.min(2);
                    }
                }
                "touchButtonScale" => {
                    if let Ok(v) = value.parse::<f32>()
                        && v.is_finite()
                    {
                        self.touch_button_scale = v.clamp(0.6, 1.5);
                    }
                }
                "touchOpacity" => {
                    if let Ok(v) = value.parse::<f32>()
                        && v.is_finite()
                    {
                        self.touch_opacity = v.clamp(0.2, 1.0);
                    }
                }
                "touchSensitivity" => {
                    if let Ok(v) = value.parse::<f32>()
                        && v.is_finite()
                    {
                        self.touch_sensitivity = v.clamp(0.25, 2.5);
                    }
                }
                "touchHaptics" => match value {
                    "true" => self.touch_haptics = true,
                    "false" => self.touch_haptics = false,
                    _ => {}
                },
                "touchLeftHanded" => match value {
                    "true" => self.touch_left_handed = true,
                    "false" => self.touch_left_handed = false,
                    _ => {}
                },
                "touchSwapJumpSneak" => match value {
                    "true" => self.touch_swap_jump_sneak = true,
                    "false" => self.touch_swap_jump_sneak = false,
                    _ => {}
                },
                "touchPinchCamera" => match value {
                    "true" => self.touch_pinch_camera = true,
                    "false" => self.touch_pinch_camera = false,
                    _ => {}
                },
                "touchTopButton" => {
                    if let Ok(v) = value.parse::<u8>() {
                        self.touch_top_button = v.min(5);
                    }
                }
                "modAutoConvert" => match value {
                    "true" => self.mod_auto_convert = true,
                    "false" => self.mod_auto_convert = false,
                    _ => {}
                },
                "uiProfile" => match value {
                    "pocket" => self.ui_profile = 0,
                    "classic" => self.ui_profile = 1,
                    _ => {
                        if let Ok(v) = value.parse::<u8>() {
                            self.ui_profile = v.min(1);
                        }
                    }
                },
                "accentMode" => {
                    if let Ok(v) = value.parse::<u8>() {
                        let clamped = v.min(crate::ore_ui::ACCENT_PRESET_COUNT.saturating_sub(1));
                        self.accent_mode = clamped;
                        saw_accent_mode = Some(clamped);
                    }
                }
                "accentMonet" => match value {
                    "true" => {
                        self.accent_monet = true;
                        saw_accent_monet = true;
                    }
                    "false" => {
                        self.accent_monet = false;
                        saw_accent_monet = true;
                    }
                    _ => {}
                },
                "accentHue" => {
                    if let Ok(v) = value.parse::<f32>()
                        && v.is_finite()
                    {
                        self.accent_hue = v.clamp(0.0_f32, 360.0_f32);
                        saw_accent_hue = true;
                    }
                }
                other => {
                    if let Some(id) = other.strip_prefix("touchOffset_") {
                        if let Some((dx_s, dy_s)) = value.split_once(',')
                            && let (Ok(dx), Ok(dy)) =
                                (dx_s.trim().parse::<f32>(), dy_s.trim().parse::<f32>())
                            && dx.is_finite()
                            && dy.is_finite()
                        {
                            self.set_touch_offset(id, dx, dy);
                        }
                    } else if let Some(id) = other.strip_prefix("touchScale_")
                        && let Ok(scale) = value.parse::<f32>()
                        && scale.is_finite()
                    {
                        self.set_touch_scale(id, scale);
                    }
                }
            }
        }
        // Backwards compatibility with older `horizon-touch.txt` files that only stored `accentMode`.
        if let Some(mode) = saw_accent_mode {
            if !saw_accent_monet && mode == 1 {
                self.accent_monet = true;
            }
            if !saw_accent_hue && (2..=8).contains(&mode) {
                self.accent_hue = crate::ore_ui::accent_preset_hue(mode);
            }
        }
    }
    /// Serialize the touch and UI profile settings for `horizon-touch.txt`.
    pub fn serialize_touch(&self) -> String {
        use std::fmt::Write as _;
        let b = |v: bool| if v { "true" } else { "false" };
        let hue = if self.accent_hue.is_finite() {
            self.accent_hue.clamp(0.0_f32, 360.0_f32)
        } else {
            crate::ore_ui::DEFAULT_ACCENT_HUE
        };
        let mut out = format!(
            "touchScheme:{}\ntouchButtonScale:{}\ntouchOpacity:{}\ntouchSensitivity:{}\ntouchHaptics:{}\ntouchLeftHanded:{}\ntouchSwapJumpSneak:{}\ntouchPinchCamera:{}\ntouchTopButton:{}\nmodAutoConvert:{}\nuiProfile:{}\naccentMode:{}\naccentMonet:{}\naccentHue:{:.1}\n",
            self.touch_scheme.min(2),
            self.touch_button_scale.clamp(0.6, 1.5),
            self.touch_opacity.clamp(0.2, 1.0),
            self.touch_sensitivity.clamp(0.25, 2.5),
            b(self.touch_haptics),
            b(self.touch_left_handed),
            b(self.touch_swap_jump_sneak),
            b(self.touch_pinch_camera),
            self.touch_top_button.min(5),
            b(self.mod_auto_convert),
            self.ui_profile.min(1),
            self.accent_mode
                .min(crate::ore_ui::ACCENT_PRESET_COUNT.saturating_sub(1)),
            b(self.accent_monet),
            hue,
        );
        for (id, dx, dy) in &self.touch_custom_offsets {
            if !id.is_empty()
                && !id.contains([':', '\n', '\r'])
                && dx.is_finite()
                && dy.is_finite()
            {
                let _ = writeln!(out, "touchOffset_{id}:{dx},{dy}");
            }
        }
        for (id, scale) in &self.touch_custom_scales {
            if !id.is_empty() && !id.contains([':', '\n', '\r']) && scale.is_finite() {
                let _ = writeln!(out, "touchScale_{id}:{}", scale.clamp(0.6_f32, 1.6_f32));
            }
        }
        out
    }
    fn touch_is_default(&self) -> bool {
        let d = Self::default();
        self.touch_scheme == d.touch_scheme
            && self.touch_button_scale == d.touch_button_scale
            && self.touch_opacity == d.touch_opacity
            && self.touch_sensitivity == d.touch_sensitivity
            && self.touch_haptics == d.touch_haptics
            && self.touch_left_handed == d.touch_left_handed
            && self.touch_swap_jump_sneak == d.touch_swap_jump_sneak
            && self.touch_pinch_camera == d.touch_pinch_camera
            && self.touch_top_button == d.touch_top_button
            && self.mod_auto_convert == d.mod_auto_convert
            && self.ui_profile == d.ui_profile
            && self.accent_mode == d.accent_mode
            && self.accent_monet == d.accent_monet
            && (self.accent_hue - d.accent_hue).abs() < 1e-3_f32
            && self.touch_custom_offsets.is_empty()
            && self.touch_custom_scales.is_empty()
    }
    /// Typed view of an options file.
    pub fn from_file(f: OptionsFile) -> Self {
        let mut keys = KeyBinds::default();
        for (name, _, _) in crate::keybinds::MAPPINGS {
            keys.set(name, &f.key_binding(name));
        }
        let mut volumes = [1.0; 11];
        for (i, source) in SOUND_SOURCES.iter().enumerate() {
            volumes[i] = f.double(&format!("soundCategory_{source}")) as f32;
        }
        Self {
            fov: f.int("fov") as f32,
            render_distance: f.int("renderDistance"),
            simulation_distance: f.int("simulationDistance"),
            sensitivity: f.double("mouseSensitivity") as f32,
            master_volume: volumes[0],
            volumes,
            gui_scale: f.int("guiScale").max(0) as u32,
            view_bobbing: f.bool("bobView"),
            gamma: f.double("gamma") as f32,
            max_fps: f.int("maxFps") as u32,
            vsync: f.bool("enableVsync"),
            fullscreen: f.bool("fullscreen"),
            smooth_lighting: f.bool("ao"),
            clouds: f.name("renderClouds"),
            cloud_range: f.int("cloudRange"),
            particles: f.int("particles") as u8,
            entity_distance: f.double("entityDistanceScaling") as f32,
            entity_shadows: f.bool("entityShadows"),
            biome_blend: f.int("biomeBlendRadius"),
            graphics_preset: f.name("graphicsPreset"),
            mipmap_levels: f.int("mipmapLevels"),
            weather_radius: f.int("weatherRadius"),
            chunk_fade: f.double("chunkSectionFadeInTime") as f32,
            vignette: f.bool("vignette"),
            autosave_indicator: f.bool("showAutosaveIndicator"),
            cutout_leaves: f.bool("cutoutLeaves"),
            improved_transparency: f.bool("improvedTransparency"),
            attack_indicator: f.int("attackIndicator") as u8,
            inactivity_fps_limit: f.name("inactivityFpsLimit"),
            prioritize_chunk_updates: f.int("prioritizeChunkUpdates") as u8,
            menu_blur: f.int("menuBackgroundBlurriness"),
            invert_x: f.bool("invertXMouse"),
            invert_y: f.bool("invertYMouse"),
            mouse_wheel_sensitivity: f.double("mouseWheelSensitivity") as f32,
            discrete_scroll: f.bool("discrete_mouse_scroll"),
            allow_cursor_changes: f.bool("allowCursorChanges"),
            toggle_crouch: f.bool("toggleCrouch"),
            toggle_sprint: f.bool("toggleSprint"),
            toggle_attack: f.bool("toggleAttack"),
            toggle_use: f.bool("toggleUse"),
            sprint_window: f.int("sprintWindow"),
            horizon: Default::default(),
            controller: Default::default(),
            extras: Default::default(),
            mods: Default::default(),
            shader_packs: Vec::new(),
            touch_scheme: 0,
            touch_button_scale: 1.0,
            touch_opacity: 0.75,
            touch_sensitivity: 1.0,
            touch_haptics: true,
            touch_left_handed: false,
            touch_swap_jump_sneak: false,
            touch_pinch_camera: false,
            touch_top_button: 0,
            mod_auto_convert: false,
            ui_profile: if cfg!(target_os = "android") { 0 } else { 1 },
            accent_mode: 0,
            accent_monet: false,
            accent_hue: crate::ore_ui::DEFAULT_ACCENT_HUE,
            touch_custom_offsets: Vec::new(),
            touch_custom_scales: Vec::new(),
            auto_jump: f.bool("autoJump"),
            language: f.string("lang"),
            force_unicode: f.bool("forceUnicodeFont"),
            japanese_glyphs: f.bool("japaneseGlyphVariants"),
            chat_visibility: f.int("chatVisibility") as u8,
            chat_colors: f.bool("chatColors"),
            chat_links: f.bool("chatLinks"),
            chat_links_prompt: f.bool("chatLinksPrompt"),
            chat_opacity: f.double("chatOpacity") as f32,
            text_background_opacity: f.double("textBackgroundOpacity") as f32,
            chat_scale: f.double("chatScale") as f32,
            chat_width: f.double("chatWidth") as f32,
            chat_height_focused: f.double("chatHeightFocused") as f32,
            chat_height_unfocused: f.double("chatHeightUnfocused") as f32,
            chat_line_spacing: f.double("chatLineSpacing") as f32,
            auto_suggestions: f.bool("autoSuggestions"),
            reduced_debug_info: f.bool("reducedDebugInfo"),
            high_contrast: f.bool("highContrast"),
            show_subtitles: f.bool("showSubtitles"),
            notification_display_time: f.double("notificationDisplayTime") as f32,
            main_hand_left: f.name("mainHand") == "left",
            resource_packs: f.list("resourcePacks"),
            keys,
            file: f,
        }
    }
    /// The options file reflecting the typed fields; values the game did not
    /// change keep their stored form.
    pub fn to_file(&self) -> OptionsFile {
        let mut f = self.file.clone();
        put_i(&mut f, "fov", self.fov as i32);
        put_i(&mut f, "renderDistance", self.render_distance);
        put_i(&mut f, "simulationDistance", self.simulation_distance);
        put_f(&mut f, "mouseSensitivity", self.sensitivity);
        for (i, source) in SOUND_SOURCES.iter().enumerate() {
            let v = if i == 0 {
                self.master_volume
            } else {
                self.volumes[i]
            };
            put_f(&mut f, &format!("soundCategory_{source}"), v);
        }
        put_i(&mut f, "guiScale", self.gui_scale as i32);
        put_b(&mut f, "bobView", self.view_bobbing);
        put_f(&mut f, "gamma", self.gamma);
        put_i(&mut f, "maxFps", self.max_fps as i32);
        put_b(&mut f, "enableVsync", self.vsync);
        put_b(&mut f, "fullscreen", self.fullscreen);
        put_b(&mut f, "ao", self.smooth_lighting);
        put_name(&mut f, "renderClouds", &self.clouds);
        put_i(&mut f, "cloudRange", self.cloud_range);
        put_i(&mut f, "particles", i32::from(self.particles));
        put_f(&mut f, "entityDistanceScaling", self.entity_distance);
        put_b(&mut f, "entityShadows", self.entity_shadows);
        put_i(&mut f, "biomeBlendRadius", self.biome_blend);
        put_name(&mut f, "graphicsPreset", &self.graphics_preset);
        put_i(&mut f, "mipmapLevels", self.mipmap_levels);
        put_i(&mut f, "weatherRadius", self.weather_radius);
        put_f(&mut f, "chunkSectionFadeInTime", self.chunk_fade);
        put_b(&mut f, "vignette", self.vignette);
        put_b(&mut f, "showAutosaveIndicator", self.autosave_indicator);
        put_b(&mut f, "cutoutLeaves", self.cutout_leaves);
        put_b(&mut f, "improvedTransparency", self.improved_transparency);
        put_i(&mut f, "attackIndicator", i32::from(self.attack_indicator));
        put_name(&mut f, "inactivityFpsLimit", &self.inactivity_fps_limit);
        put_i(
            &mut f,
            "prioritizeChunkUpdates",
            i32::from(self.prioritize_chunk_updates),
        );
        put_i(&mut f, "menuBackgroundBlurriness", self.menu_blur);
        put_b(&mut f, "invertXMouse", self.invert_x);
        put_b(&mut f, "invertYMouse", self.invert_y);
        put_f(
            &mut f,
            "mouseWheelSensitivity",
            self.mouse_wheel_sensitivity,
        );
        put_b(&mut f, "discrete_mouse_scroll", self.discrete_scroll);
        put_b(&mut f, "allowCursorChanges", self.allow_cursor_changes);
        put_b(&mut f, "toggleCrouch", self.toggle_crouch);
        put_b(&mut f, "toggleSprint", self.toggle_sprint);
        put_b(&mut f, "toggleAttack", self.toggle_attack);
        put_b(&mut f, "toggleUse", self.toggle_use);
        put_i(&mut f, "sprintWindow", self.sprint_window);
        put_b(&mut f, "autoJump", self.auto_jump);
        put_s(&mut f, "lang", &self.language);
        put_b(&mut f, "forceUnicodeFont", self.force_unicode);
        put_b(&mut f, "japaneseGlyphVariants", self.japanese_glyphs);
        put_i(&mut f, "chatVisibility", i32::from(self.chat_visibility));
        put_b(&mut f, "chatColors", self.chat_colors);
        put_b(&mut f, "chatLinks", self.chat_links);
        put_b(&mut f, "chatLinksPrompt", self.chat_links_prompt);
        put_f(&mut f, "chatOpacity", self.chat_opacity);
        put_f(
            &mut f,
            "textBackgroundOpacity",
            self.text_background_opacity,
        );
        put_f(&mut f, "chatScale", self.chat_scale);
        put_f(&mut f, "chatWidth", self.chat_width);
        put_f(&mut f, "chatHeightFocused", self.chat_height_focused);
        put_f(&mut f, "chatHeightUnfocused", self.chat_height_unfocused);
        put_f(&mut f, "chatLineSpacing", self.chat_line_spacing);
        put_b(&mut f, "autoSuggestions", self.auto_suggestions);
        put_b(&mut f, "reducedDebugInfo", self.reduced_debug_info);
        put_b(&mut f, "highContrast", self.high_contrast);
        put_b(&mut f, "showSubtitles", self.show_subtitles);
        put_f(
            &mut f,
            "notificationDisplayTime",
            self.notification_display_time,
        );
        put_name(
            &mut f,
            "mainHand",
            if self.main_hand_left { "left" } else { "right" },
        );
        if self.resource_packs != f.list("resourcePacks") {
            f.set("resourcePacks", V::List(self.resource_packs.clone()));
        }
        for (name, key) in self.keys.saved() {
            put_s(&mut f, &format!("key_{name}"), &key);
        }
        f
    }
    /// These settings with one `options.txt` value changed (`horizon-ctl
    /// options-set`, as `OptionsFile::set_text` reads it). Horizon's own
    /// files (graphics, controller, extras, the mod list) aren't in
    /// `options.txt`, so they stay as they are.
    pub fn with_option(&self, key: &str, value: &str) -> Result<Self, String> {
        let mut file = self.to_file();
        file.set_text(key, value)?;
        Ok(Self {
            horizon: self.horizon.clone(),
            controller: self.controller.clone(),
            extras: self.extras.clone(),
            mods: self.mods.clone(),
            touch_scheme: self.touch_scheme,
            touch_button_scale: self.touch_button_scale,
            touch_opacity: self.touch_opacity,
            touch_sensitivity: self.touch_sensitivity,
            touch_haptics: self.touch_haptics,
            touch_left_handed: self.touch_left_handed,
            touch_swap_jump_sneak: self.touch_swap_jump_sneak,
            ui_profile: self.ui_profile,
            accent_mode: self.accent_mode,
            accent_monet: self.accent_monet,
            accent_hue: self.accent_hue,
            touch_custom_offsets: self.touch_custom_offsets.clone(),
            touch_custom_scales: self.touch_custom_scales.clone(),
            ..Self::from_file(file)
        })
    }
    /// The `options.txt` text (Options.save).
    pub fn serialize(&self) -> String {
        self.to_file().serialize()
    }
    pub fn save(&self, path: &Path) {
        crate::ore_ui::set_ui_profile(self.ui_profile);
        crate::ore_ui::set_accent_mode(self.accent_mode);
        crate::ore_ui::set_accent_monet(self.accent_monet);
        crate::ore_ui::set_accent_hue(self.accent_hue);
        crate::ore_ui::set_mod_auto_convert(self.mod_auto_convert);
        self.describe_for_crashes();
        let _ = fs::write(path, self.serialize());
        if let Some(dir) = path.parent() {
            self.horizon.save(dir);
            self.controller.save(dir);
            self.extras.save(dir);
            self.mods.save(dir);
            let touch_path = dir.join(TOUCH_FILE);
            if !self.touch_is_default() || touch_path.exists() {
                let _ = fs::write(touch_path, self.serialize_touch());
            }
        }
    }
    /// Volume of a sound source (master excluded).
    pub fn volume(&self, source: &str) -> f32 {
        SOUND_SOURCES
            .iter()
            .position(|n| *n == source)
            .map_or(1.0, |i| {
                if i == 0 {
                    self.master_volume
                } else {
                    self.volumes[i]
                }
            })
    }
    /// `Options.getBackgroundColor(float)`: the text backdrop colour, `default`
    /// opacity unless `backgroundForChatOnly` is off.
    pub fn text_background(&self, default: f32) -> u32 {
        crate::hud_layout::background_color(
            self.file.bool("backgroundForChatOnly"),
            f64::from(self.text_background_opacity),
            default,
        )
    }
    pub fn chat_options(&self) -> crate::chat::ChatOptions {
        crate::chat::ChatOptions {
            opacity: f64::from(self.chat_opacity),
            background_opacity: f64::from(self.text_background_opacity),
            scale: f64::from(self.chat_scale),
            width: f64::from(self.chat_width),
            height_focused: f64::from(self.chat_height_focused),
            height_unfocused: f64::from(self.chat_height_unfocused),
            line_spacing: f64::from(self.chat_line_spacing),
            colors: self.chat_colors,
        }
    }
}

/// One option instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opt {
    Fov,
    RenderDistance,
    SimulationDistance,
    Sensitivity,
    WheelSensitivity,
    DiscreteScroll,
    InvertX,
    InvertY,
    AllowCursorChanges,
    Volume(usize),
    GuiScale,
    ViewBobbing,
    Gamma,
    MaxFps,
    Vsync,
    Fullscreen,
    SmoothLighting,
    Clouds,
    CloudRange,
    Particles,
    EntityDistance,
    EntityShadows,
    BiomeBlend,
    Preset,
    Mipmaps,
    WeatherRadius,
    ChunkFade,
    Vignette,
    Autosave,
    CutoutLeaves,
    ImprovedTransparency,
    AttackIndicator,
    InactivityFps,
    ChunkBuilder,
    MenuBlur,
    ToggleCrouch,
    ToggleSprint,
    AutoJump,
    ChatVisibility,
    ChatColors,
    ChatLinks,
    ChatLinksPrompt,
    ChatOpacity,
    TextBackgroundOpacity,
    ChatScale,
    ChatWidth,
    ChatHeightFocused,
    ChatHeightUnfocused,
    ChatLineSpacing,
    AutoSuggestions,
    HideMatchedNames,
    ReducedDebugInfo,
    OnlySecureChat,
    SaveChatDrafts,
    HighContrast,
    ShowSubtitles,
    MusicFrequency,
    NotificationDisplayTime,
    Narrator,
    TextBackground,
    ChatDelay,
    DistortionEffects,
    FovEffects,
    DarknessPulsing,
    DamageTilt,
    GlintSpeed,
    GlintStrength,
    HideLightningFlashes,
    MonochromeLogo,
    PanoramaSpeed,
    HideSplashTexts,
    NarratorHotkey,
    RotateWithMinecarts,
    HighContrastBlockOutlines,
    ForceUnicode,
    JapaneseGlyphs,
    /// Horizon's controller settings (`horizon-controller.txt`).
    PadEnabled,
    PadVibration,
    PadAdaptiveTriggers,
    PadLightbar,
    PadLookSensitivity,
    PadInvertX,
    PadInvertY,
    PadToggleSneak,
    PadMoveDeadzone,
    PadLookDeadzone,
    PadGlyphs,
    PadMenuNav,
    PadKeyboard,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_option_set_keeps_horizon_files() {
        let mut s = Settings::parse("fov:70\n");
        s.mods.enabled.insert("zoom".into());
        s.extras.minimap = true;
        s.horizon.fog = !s.horizon.fog;
        s.controller.vibration = !s.controller.vibration;
        let set = s.with_option("fov", "90").unwrap();
        assert_eq!(set.fov, 90.0);
        assert_eq!(set.mods, s.mods);
        assert_eq!(set.extras, s.extras);
        assert_eq!(set.horizon, s.horizon);
        assert_eq!(set.controller, s.controller);
        assert!(s.with_option("fov", "200").is_err());
    }
    #[test]
    fn gui_scale_survives_temporary_small_framebuffer() {
        for requested in [0, 1, 2, 6] {
            let settings = Settings::parse(&format!("guiScale:{requested}\n"));
            // Hyprland's initial surface can be smaller than the fullscreen one.
            for (framebuffer, maximum) in [([715, 860], 2), ([3400, 1913], 7)] {
                let effective = crate::window::calculate_scale(
                    framebuffer,
                    settings.gui_scale as i32,
                    settings.force_unicode,
                );
                assert_eq!(
                    effective,
                    if requested == 0 {
                        maximum
                    } else {
                        (requested as i32).min(maximum)
                    }
                );
                let saved = Settings::parse(&settings.serialize());
                assert_eq!(saved.gui_scale, requested);
            }
        }
    }

    #[test]
    fn round_trips_vanilla_options_txt() {
        let text = "version:4000\nfov:0.5\nrenderDistance:16\nmaxFps:260\nrenderClouds:\"fast\"\nkey_key.jump:key.keyboard.j\nsoundCategory_music:0.25\nresourcePacks:[\"vanilla\",\"file/x.zip\"]\nlang:fr_fr\nsomeFutureOption:42\n";
        let s = Settings::parse(text);
        assert_eq!(s.fov, 90.0);
        assert_eq!(s.render_distance, 16);
        assert_eq!(s.max_fps, 260);
        assert_eq!(s.clouds, "fast");
        assert_eq!(s.keys.get("key.jump"), "key.keyboard.j");
        assert_eq!(s.volume("music"), 0.25);
        assert_eq!(s.resource_packs, ["vanilla", "file/x.zip"]);
        assert_eq!(s.language, "fr_fr");
        let out = s.serialize();
        assert!(out.starts_with("version:"));
        assert!(out.contains("\nkey_key.jump:key.keyboard.j\n"));
        // Options.save writes only the options it knows.
        assert!(!out.contains("someFutureOption"));
        assert!(out.contains("\nrenderClouds:\"fast\"\n"));
        let again = Settings::parse(&out);
        assert_eq!(again.fov, 90.0);
        assert_eq!(again.keys.get("key.jump"), "key.keyboard.j");
    }
    #[test]
    fn no_options_txt_paces_frames_like_an_empty_one() {
        let (fresh, empty) = (Settings::default(), Settings::parse(""));
        assert_eq!(fresh.max_fps, 120);
        assert_eq!(fresh.max_fps, empty.max_fps);
        assert_eq!(fresh.vsync, empty.vsync);
        assert_eq!(fresh.inactivity_fps_limit, empty.inactivity_fps_limit);
        assert_eq!(fresh.render_distance, empty.render_distance);
        assert_eq!(fresh.simulation_distance, empty.simulation_distance);
    }
    #[test]
    fn subtitle_options() {
        let s = Settings::parse("showSubtitles:true\nnotificationDisplayTime:2.5\n");
        assert!(s.show_subtitles);
        assert_eq!(s.notification_display_time, 2.5);
        let again = Settings::parse(&s.serialize());
        assert!(again.show_subtitles);
        assert_eq!(again.notification_display_time, 2.5);
        let d = Settings::parse("");
        assert!(!d.show_subtitles);
        assert_eq!(d.notification_display_time, 1.0);
        // Codec.doubleRange(0.5, 10.0) rejects other values; the default stays.
        assert_eq!(
            Settings::parse("notificationDisplayTime:50\n").notification_display_time,
            1.0
        );
    }

    #[test]
    fn touch_and_ui_profile_settings_round_trip_and_clamp() {
        let mut s = Settings::default();
        assert_eq!(s.touch_scheme, 0);
        assert_eq!(s.touch_button_scale, 1.0);
        assert_eq!(s.touch_opacity, 0.75);
        assert_eq!(s.touch_sensitivity, 1.0);
        assert!(s.touch_haptics);
        assert!(!s.touch_left_handed);
        assert!(!s.touch_swap_jump_sneak);
        assert_eq!(s.ui_profile, if cfg!(target_os = "android") { 0 } else { 1 });
        assert!(!s.accent_monet);
        assert_eq!(s.accent_hue, 106.0_f32);
        let default_txt = s.serialize_touch();
        assert!(default_txt.contains("accentMonet:false\n"));
        assert!(default_txt.contains("accentHue:106.0\n"));

        s.touch_scheme = 2;
        s.touch_button_scale = 1.35;
        s.touch_opacity = 0.5;
        s.touch_sensitivity = 1.8;
        s.touch_haptics = false;
        s.touch_left_handed = true;
        s.touch_swap_jump_sneak = true;
        s.ui_profile = 0;
        s.accent_monet = true;
        s.accent_hue = 215.5_f32;

        let mut loaded = Settings::default();
        loaded.apply_touch_lines(&s.serialize_touch());
        assert_eq!(loaded.touch_scheme, 2);
        assert_eq!(loaded.touch_button_scale, 1.35);
        assert_eq!(loaded.touch_opacity, 0.5);
        assert_eq!(loaded.touch_sensitivity, 1.8);
        assert!(!loaded.touch_haptics);
        assert!(loaded.touch_left_handed);
        assert!(loaded.touch_swap_jump_sneak);
        assert_eq!(loaded.ui_profile, 0);
        assert!(loaded.accent_monet);
        assert_eq!(loaded.accent_hue, 215.5_f32);

        // Legacy backwards compatibility: old `accentMode` without new keys.
        let mut legacy_monet = Settings::default();
        legacy_monet.apply_touch_lines("accentMode:1\n");
        assert!(legacy_monet.accent_monet);
        let mut legacy_preset = Settings::default();
        legacy_preset.apply_touch_lines("accentMode:3\n");
        assert!(!legacy_preset.accent_monet);
        assert_eq!(legacy_preset.accent_hue, crate::ore_ui::accent_preset_hue(3));

        // Out-of-range values clamp cleanly.
        let mut clamped = Settings::default();
        clamped.apply_touch_lines(
            "touchScheme:99\ntouchButtonScale:5.0\ntouchOpacity:0.01\ntouchSensitivity:9.0\nuiProfile:9\naccentMode:99\naccentMonet:false\naccentHue:999.0\ntouchOffset_stick:12.5,-8.0\ntouchScale_jump:1.25\ntouchScale_bad:9.0\n",
        );
        assert_eq!(clamped.touch_scheme, 2);
        assert_eq!(clamped.touch_button_scale, 1.5);
        assert_eq!(clamped.touch_opacity, 0.2);
        assert_eq!(clamped.touch_sensitivity, 2.5);
        assert_eq!(clamped.ui_profile, 1);
        assert_eq!(clamped.accent_mode, crate::ore_ui::ACCENT_PRESET_COUNT - 1);
        assert!(!clamped.accent_monet);
        assert_eq!(clamped.accent_hue, 360.0_f32);
        assert_eq!(clamped.touch_offset("stick"), (12.5, -8.0));
        assert_eq!(clamped.touch_offset("missing"), (0.0, 0.0));
        assert_eq!(clamped.touch_scale_for("jump"), 1.25);
        assert_eq!(clamped.touch_scale_for("bad"), 1.6);
        assert_eq!(clamped.touch_scale_for("missing"), 1.0);

        let mut rt = Settings::default();
        rt.apply_touch_lines(&clamped.serialize_touch());
        assert_eq!(rt.accent_mode, clamped.accent_mode);
        assert_eq!(rt.touch_offset("stick"), (12.5, -8.0));
        assert_eq!(rt.touch_scale_for("jump"), 1.25);
        rt.reset_touch_layout();
        assert_eq!(rt.touch_offset("stick"), (0.0, 0.0));
        assert_eq!(rt.touch_scale_for("jump"), 1.0);
    }
}
