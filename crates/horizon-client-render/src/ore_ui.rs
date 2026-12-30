//! Unified Bedrock Ore UI style contract, safe-area/IME inset state, and
//! reusable 2D drawing primitives over [`HudBatch`].
//!
//! All colour constants in this module are exact ARGB hex values (`0xAARRGGBB`)
//! matching the Android native overlay (`OreUiStyle.java`). Pass them through
//! [`argb_to_abgr`] (or [`color`]) before feeding `HudBatch`, which stores
//! little-endian RGBA (`0xAABBGGRR`).

use crate::{
    hud::{HudAtlas, HudBatch},
    text::Text,
};
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU32, Ordering},
};

// ---------------------------------------------------------------------------
// Mandatory Unified Bedrock Ore UI Palette (exact ARGB 0xAARRGGBB constants)
// ---------------------------------------------------------------------------

pub const BG_SCREEN_DIM: u32 = 0xCC14_1417;
pub const BG_SCREEN_SOLID: u32 = 0xFF1E_1E22;
pub const BG_PANEL: u32 = 0xFF31_3233;
pub const BG_PANEL_ELEVATED: u32 = 0xFF48_494A;
pub const BG_PANEL_DARK: u32 = 0xFF21_2224;
pub const BG_HEADER: u32 = 0xFF3C_3D3F;
pub const BG_HEADER_SHADOW: u32 = 0xFF1E_1E1F;
pub const BG_HEADER_HIGHLIGHT: u32 = 0xFF5A_5B5E;

pub const BORDER_OUTER: u32 = 0xFF1E_1E1F;
pub const BORDER_BEVEL_LIGHT: u32 = 0xFF6B_6D70;
pub const BORDER_BEVEL_DARK: u32 = 0xFF26_2729;

/// Primary button (Creeper Green) — reserved strictly for primary confirmation
/// actions, active underlines, active toggles, progress/split-stack fills, and
/// selected slider tracks.
pub const BTN_PRIMARY: u32 = 0xFF3C_8527;
pub const BTN_PRIMARY_ACTIVE: u32 = 0xFF49_A030;
pub const BTN_PRIMARY_BEVEL: u32 = 0xFF63_B947;
pub const BTN_PRIMARY_LIP: u32 = 0xFF2A_641C;

/// Secondary button (Stone Neutral).
pub const BTN_SECONDARY: u32 = 0xFF48_494A;
pub const BTN_SECONDARY_ACTIVE: u32 = 0xFF5A_5B5E;
pub const BTN_SECONDARY_BEVEL: u32 = 0xFF6B_6D70;
pub const BTN_SECONDARY_LIP: u32 = 0xFF2E_2F31;

/// Light Stone button (dark text).
pub const BTN_LIGHT: u32 = 0xFFD0_D1D4;
pub const BTN_LIGHT_ACTIVE: u32 = 0xFFE4_E5E8;
pub const BTN_LIGHT_BEVEL: u32 = 0xFFFF_FFFF;
pub const BTN_LIGHT_LIP: u32 = 0xFF8C_8D90;
pub const BTN_LIGHT_TEXT: u32 = 0xFF1E_1E1F;

/// Danger button (Red).
pub const BTN_DANGER: u32 = 0xFFCA_3636;
pub const BTN_DANGER_ACTIVE: u32 = 0xFFDE_4B4B;
pub const BTN_DANGER_BEVEL: u32 = 0xFFE5_6B6B;
pub const BTN_DANGER_LIP: u32 = 0xFF8F_1F1F;

/// Disabled button surface.
pub const BTN_DISABLED: u32 = 0xFF2A_2B2D;
pub const BTN_DISABLED_BEVEL: u32 = 0xFF3B_3C3F;
pub const BTN_DISABLED_LIP: u32 = 0xFF1E_1E1F;

pub const ACCENT_GREEN: u32 = 0xFF3C_8527;
pub const ACCENT_GREEN_BRIGHT: u32 = 0xFF52_A535;

/// Number of built-in accent color presets (including `1 = System (Monet)`).
pub const ACCENT_PRESET_COUNT: u8 = 9;
/// Default accent hue in degrees (`106.0°` = Creeper Green `#3C8527`).
pub const DEFAULT_ACCENT_HUE: f32 = 106.0_f32;

const ACCENT_DIAMOND: u32 = 0xFF2A_A7B8;
const ACCENT_AMETHYST: u32 = 0xFF8B_4FD9;
const ACCENT_CRIMSON: u32 = 0xFFCA_3636;
const ACCENT_GOLD: u32 = 0xFFD4_9B27;
const ACCENT_COBALT: u32 = 0xFF2F_6FD6;
const ACCENT_SAKURA: u32 = 0xFFD6_5E9B;
const ACCENT_COPPER: u32 = 0xFFD4_6A34;

pub const TEXT_PRIMARY: u32 = 0xFFFF_FFFF;
pub const TEXT_SECONDARY: u32 = 0xFFB4_B6BA;
pub const TEXT_MUTED: u32 = 0xFF83_858A;
pub const TEXT_WARNING: u32 = 0xFFFF_D54F;
pub const TEXT_DANGER: u32 = 0xFFFF_6B6B;
pub const TEXT_DARK: u32 = 0xFF1E_1E1F;

/// Default bottom padding (in GUI units) between a focused text field and the
/// top edge of the soft keyboard.
pub const IME_LIFT_PADDING: f32 = 12.0;

// ---------------------------------------------------------------------------
// Colour conversion helpers
// ---------------------------------------------------------------------------

/// Convert an ARGB (`0xAARRGGBB`) constant into `HudBatch`'s packed little-endian
/// RGBA (`0xAABBGGRR`, i.e. `hud::rgba(r, g, b, a)`).
pub const fn argb_to_abgr(argb: u32) -> u32 {
    let a = (argb >> 24) & 0xFF;
    let r = (argb >> 16) & 0xFF;
    let g = (argb >> 8) & 0xFF;
    let b = argb & 0xFF;
    (a << 24) | (b << 16) | (g << 8) | r
}

/// Ergonomic alias for [`argb_to_abgr`].
pub const fn color(argb: u32) -> u32 {
    argb_to_abgr(argb)
}

/// Return `argb` with its alpha channel replaced by `alpha`.
pub const fn with_alpha(argb: u32, alpha: u8) -> u32 {
    (argb & 0x00FF_FFFF) | ((alpha as u32) << 24)
}

/// Scale `argb`'s existing alpha channel by `factor` (`0.0..=1.0`).
pub fn scale_alpha(argb: u32, factor: f32) -> u32 {
    let a = ((argb >> 24) & 0xFF) as f32;
    let scaled = (a * factor.clamp(0.0, 1.0)).round() as u8;
    with_alpha(argb, scaled)
}

// ---------------------------------------------------------------------------
// Safe-area insets, display density & mobile UI mode (atomic, zero unsafe)
// ---------------------------------------------------------------------------

/// Display cutout, system-bar, and IME insets in GUI pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SafeInsets {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub ime_bottom: f32,
}

impl SafeInsets {
    /// Usable screen rectangle `[x, y, w, h]` inside the display cutouts and
    /// system bars (excluding transient IME height).
    pub fn content_rect(&self, screen_w: f32, screen_h: f32) -> [f32; 4] {
        [
            self.left,
            self.top,
            (screen_w - self.left - self.right).max(0.0),
            (screen_h - self.top - self.bottom).max(0.0),
        ]
    }

    /// Effective bottom inset taking the active soft keyboard into account.
    pub fn bottom_with_ime(&self) -> f32 {
        self.bottom.max(self.ime_bottom)
    }
}

static SAFE_LEFT: AtomicI32 = AtomicI32::new(0);
static SAFE_TOP: AtomicI32 = AtomicI32::new(0);
static SAFE_RIGHT: AtomicI32 = AtomicI32::new(0);
static SAFE_BOTTOM: AtomicI32 = AtomicI32::new(0);
static SAFE_IME_BOTTOM: AtomicI32 = AtomicI32::new(0);
static SCREEN_DPI_BITS: AtomicU32 = AtomicU32::new(0);

/// `0` = automatic, `1` = force off, `2` = force on.
static MOBILE_UI_OVERRIDE: AtomicU8 = AtomicU8::new(0);
/// `0` = Pocket (mobile default), `1` = Classic (desktop default).
static UI_PROFILE: AtomicU8 = AtomicU8::new(if cfg!(target_os = "android") { 0 } else { 1 });
/// Set when touch input has been observed at run time.
static TOUCH_ACTIVE: AtomicBool = AtomicBool::new(false);
/// Active accent preset index (`0..ACCENT_PRESET_COUNT`).
static ACCENT_MODE: AtomicU8 = AtomicU8::new(0);
/// Whether dynamic Android Monet / wallpaper accent is enabled.
static ACCENT_MONET: AtomicBool = AtomicBool::new(false);
/// Custom accent hue angle in degrees (`0.0..=360.0`), stored as `f32::to_bits()`.
static ACCENT_HUE_BITS: AtomicU32 = AtomicU32::new(0x42D4_0000); // 106.0_f32
/// System Monet / wallpaper accent in opaque ARGB (`0xFFRRGGBB`), or `0` when unset.
static SYSTEM_ACCENT_ARGB: AtomicU32 = AtomicU32::new(0);
/// One-shot flag requesting the in-game touch layout editor overlay.
static TOUCH_EDITOR_REQUESTED: AtomicBool = AtomicBool::new(false);
/// Pending quick-navigation Add-ons tab (`0 = Mods, 1 = Shaders, 2 = ResourcePacks`),
/// or `u8::MAX` when no request is pending.
static ADDONS_PAGE_REQUEST: AtomicU8 = AtomicU8::new(u8::MAX);
/// Global pointer-down state (GUI coordinates) for visual button depression.
static POINTER_DOWN: AtomicBool = AtomicBool::new(false);
static POINTER_X_BITS: AtomicU32 = AtomicU32::new(0);
static POINTER_Y_BITS: AtomicU32 = AtomicU32::new(0);
/// Optional automatic Java `.jar` / Bedrock `.mcpack`/`.mcaddon` -> `.hmod` conversion on import.
static MOD_AUTO_CONVERT: AtomicBool = AtomicBool::new(false);

// ---------------------------------------------------------------------------
// Dynamic accent palette & Monet support (atomic, zero unsafe)
// ---------------------------------------------------------------------------

/// Human-readable display name for an accent preset index (`0..ACCENT_PRESET_COUNT`).
pub fn accent_preset_name(mode: u8) -> &'static str {
    match mode {
        0 => "Creeper Green",
        1 => "System (Monet)",
        2 => "Diamond Cyan",
        3 => "Amethyst Purple",
        4 => "Crimson Red",
        5 => "Gold Amber",
        6 => "Cobalt Blue",
        7 => "Sakura Pink",
        8 => "Copper Orange",
        _ => "Creeper Green",
    }
}

/// Base opaque ARGB colour (`0xFFRRGGBB`) for preset `mode`.
/// Mode `1` returns the Android Monet system accent if available, else Creeper Green.
pub fn accent_preset_argb(mode: u8) -> u32 {
    match mode {
        0 => ACCENT_GREEN,
        1 => system_accent_argb().unwrap_or(ACCENT_GREEN),
        2 => ACCENT_DIAMOND,
        3 => ACCENT_AMETHYST,
        4 => ACCENT_CRIMSON,
        5 => ACCENT_GOLD,
        6 => ACCENT_COBALT,
        7 => ACCENT_SAKURA,
        8 => ACCENT_COPPER,
        _ => ACCENT_GREEN,
    }
}

/// Approximate hue angle in degrees (`0.0..=360.0`) for legacy accent preset `mode`.
pub fn accent_preset_hue(mode: u8) -> f32 {
    match mode {
        0 => DEFAULT_ACCENT_HUE, // Creeper Green
        1 => DEFAULT_ACCENT_HUE, // System (Monet) fallback hue
        2 => 187.0_f32,          // Diamond Cyan
        3 => 266.0_f32,          // Amethyst Purple
        4 => 0.0_f32,            // Crimson Red
        5 => 40.0_f32,           // Gold Amber
        6 => 217.0_f32,          // Cobalt Blue
        7 => 330.0_f32,          // Sakura Pink
        8 => 20.0_f32,           // Copper Orange
        _ => DEFAULT_ACCENT_HUE,
    }
}

/// Enable or disable optional automatic conversion of Java `.jar` and Bedrock
/// `.mcpack`/`.mcaddon` files into `.hmod` packages on import.
pub fn set_mod_auto_convert(enabled: bool) {
    MOD_AUTO_CONVERT.store(enabled, Ordering::Relaxed);
}

/// Whether optional automatic Java/Bedrock -> `.hmod` conversion is enabled.
pub fn mod_auto_convert() -> bool {
    MOD_AUTO_CONVERT.load(Ordering::Relaxed)
}

/// Enable or disable dynamic Android Monet / system wallpaper accent colouring.
pub fn set_accent_monet(enabled: bool) {
    ACCENT_MONET.store(enabled, Ordering::Relaxed);
}

/// Whether dynamic Android Monet / system wallpaper accent colouring is enabled.
pub fn accent_monet() -> bool {
    ACCENT_MONET.load(Ordering::Relaxed)
}

/// Set the custom Ore UI accent hue angle in degrees (clamped to `0.0..=360.0`).
/// Values near `106.0°` select exact classic Creeper Green (`BTN_PRIMARY`).
pub fn set_accent_hue(hue: f32) {
    let clamped = if hue.is_finite() {
        hue.clamp(0.0_f32, 360.0_f32)
    } else {
        DEFAULT_ACCENT_HUE
    };
    ACCENT_HUE_BITS.store(clamped.to_bits(), Ordering::Relaxed);
}

/// Active custom Ore UI accent hue angle in degrees (`0.0..=360.0`, default `106.0`).
pub fn accent_hue() -> f32 {
    let v = f32::from_bits(ACCENT_HUE_BITS.load(Ordering::Relaxed));
    if v.is_finite() {
        v.clamp(0.0_f32, 360.0_f32)
    } else {
        DEFAULT_ACCENT_HUE
    }
}

/// Convert HSV (`h` in degrees `0.0..=360.0`, `s` and `v` in `0.0..=1.0`) to an
/// opaque ARGB colour (`0xFF_RR_GG_BB`).
pub fn hsv_to_argb(h: f32, s: f32, v: f32) -> u32 {
    let hue = if h.is_finite() {
        h.rem_euclid(360.0_f32)
    } else {
        0.0_f32
    };
    let sat = if s.is_finite() {
        s.clamp(0.0_f32, 1.0_f32)
    } else {
        0.0_f32
    };
    let val = if v.is_finite() {
        v.clamp(0.0_f32, 1.0_f32)
    } else {
        0.0_f32
    };
    let c = val * sat;
    let sector = hue / 60.0_f32;
    let x = c * (1.0_f32 - ((sector % 2.0_f32) - 1.0_f32).abs());
    let m = val - c;
    let (r1, g1, b1) = if sector < 1.0_f32 {
        (c, x, 0.0_f32)
    } else if sector < 2.0_f32 {
        (x, c, 0.0_f32)
    } else if sector < 3.0_f32 {
        (0.0_f32, c, x)
    } else if sector < 4.0_f32 {
        (0.0_f32, x, c)
    } else if sector < 5.0_f32 {
        (x, 0.0_f32, c)
    } else {
        (c, 0.0_f32, x)
    };
    let r = ((r1 + m) * 255.0_f32).round().clamp(0.0_f32, 255.0_f32) as u32;
    let g = ((g1 + m) * 255.0_f32).round().clamp(0.0_f32, 255.0_f32) as u32;
    let b = ((b1 + m) * 255.0_f32).round().clamp(0.0_f32, 255.0_f32) as u32;
    0xFF00_0000_u32 | (r << 16) | (g << 8) | b
}

/// Set the active accent colour preset (`0..ACCENT_PRESET_COUNT`).
/// Kept for backwards compatibility; also synchronizes Monet and hue state.
pub fn set_accent_mode(mode: u8) {
    let clamped = mode.min(ACCENT_PRESET_COUNT.saturating_sub(1));
    ACCENT_MODE.store(clamped, Ordering::Relaxed);
    if clamped == 1 {
        set_accent_monet(true);
    } else {
        set_accent_monet(false);
        set_accent_hue(accent_preset_hue(clamped));
    }
}

/// Active accent colour preset (`0..ACCENT_PRESET_COUNT`).
pub fn accent_mode() -> u8 {
    ACCENT_MODE.load(Ordering::Relaxed)
}

/// Store the Android Monet / wallpaper system accent ARGB (`0` clears it).
pub fn set_system_accent_argb(argb: u32) {
    let stored = if argb == 0 {
        0
    } else {
        0xFF00_0000 | (argb & 0x00FF_FFFF)
    };
    SYSTEM_ACCENT_ARGB.store(stored, Ordering::Relaxed);
}

/// Last reported Android Monet / wallpaper system accent ARGB, if available.
pub fn system_accent_argb() -> Option<u32> {
    let v = SYSTEM_ACCENT_ARGB.load(Ordering::Relaxed);
    (v != 0).then_some(v)
}

fn mix_rgb(argb: u32, target_r: f32, target_g: f32, target_b: f32, amount: f32) -> u32 {
    let r = ((argb >> 16) & 0xFF) as f32;
    let g = ((argb >> 8) & 0xFF) as f32;
    let b = (argb & 0xFF) as f32;
    let t = amount.clamp(0.0_f32, 1.0_f32);
    let nr = (r + (target_r - r) * t).round().clamp(0.0_f32, 255.0_f32) as u32;
    let ng = (g + (target_g - g) * t).round().clamp(0.0_f32, 255.0_f32) as u32;
    let nb = (b + (target_b - b) * t).round().clamp(0.0_f32, 255.0_f32) as u32;
    0xFF00_0000 | (nr << 16) | (ng << 8) | nb
}

fn scale_rgb(argb: u32, factor: f32) -> u32 {
    let r = ((argb >> 16) & 0xFF) as f32;
    let g = ((argb >> 8) & 0xFF) as f32;
    let b = (argb & 0xFF) as f32;
    let nr = (r * factor).round().clamp(0.0_f32, 255.0_f32) as u32;
    let ng = (g * factor).round().clamp(0.0_f32, 255.0_f32) as u32;
    let nb = (b * factor).round().clamp(0.0_f32, 255.0_f32) as u32;
    0xFF00_0000 | (nr << 16) | (ng << 8) | nb
}

fn argb_luma(argb: u32) -> f32 {
    let r = ((argb >> 16) & 0xFF) as f32;
    let g = ((argb >> 8) & 0xFF) as f32;
    let b = (argb & 0xFF) as f32;
    (0.2126_f32 * r + 0.7152_f32 * g + 0.0722_f32 * b) / 255.0_f32
}

/// Derive `(face, active, bevel, lip, bright, text)` ARGB colours from the active accent.
pub fn accent_palette() -> (u32, u32, u32, u32, u32, u32) {
    let base = if accent_monet() {
        system_accent_argb().unwrap_or(BTN_PRIMARY)
    } else {
        let hue = accent_hue();
        if (hue - DEFAULT_ACCENT_HUE).abs() < 1.0_f32 {
            BTN_PRIMARY
        } else {
            hsv_to_argb(hue, 0.72_f32, 0.62_f32)
        }
    };
    let base = 0xFF00_0000_u32 | (base & 0x00FF_FFFF_u32);
    if base == BTN_PRIMARY {
        return (
            BTN_PRIMARY,
            BTN_PRIMARY_ACTIVE,
            BTN_PRIMARY_BEVEL,
            BTN_PRIMARY_LIP,
            ACCENT_GREEN_BRIGHT,
            TEXT_PRIMARY,
        );
    }
    let active = mix_rgb(base, 255.0_f32, 255.0_f32, 255.0_f32, 0.14_f32);
    let bevel = mix_rgb(base, 255.0_f32, 255.0_f32, 255.0_f32, 0.30_f32);
    let lip = scale_rgb(base, 0.68_f32);
    let bright = mix_rgb(base, 255.0_f32, 255.0_f32, 255.0_f32, 0.18_f32);
    let text = if argb_luma(base) > 0.62_f32 {
        TEXT_DARK
    } else {
        TEXT_PRIMARY
    };
    (base, active, bevel, lip, bright, text)
}

/// Active accent primary face ARGB.
pub fn accent_face() -> u32 {
    accent_palette().0
}

/// Active accent hover/pressed face ARGB.
pub fn accent_active() -> u32 {
    accent_palette().1
}

/// Active accent top/left bevel highlight ARGB.
pub fn accent_bevel() -> u32 {
    accent_palette().2
}

/// Active accent darkened bottom lip ARGB.
pub fn accent_lip() -> u32 {
    accent_palette().3
}

/// Active accent bright highlight ARGB (tabs, borders, sliders, progress bars).
pub fn accent_bright() -> u32 {
    accent_palette().4
}

/// High-contrast foreground text ARGB for surfaces filled with [`accent_face`].
pub fn accent_text() -> u32 {
    accent_palette().5
}

// ---------------------------------------------------------------------------
// Touch layout editor request flag & global pointer-hold state
// ---------------------------------------------------------------------------

/// Request opening the touch controls layout editor.
pub fn request_touch_editor() {
    TOUCH_EDITOR_REQUESTED.store(true, Ordering::Relaxed);
}

/// Consume any pending request to open the touch controls layout editor.
pub fn take_touch_editor_request() -> bool {
    TOUCH_EDITOR_REQUESTED.swap(false, Ordering::Relaxed)
}

/// Request quick navigation to the Add-ons settings page on `tab`
/// (`0 = Mods, 1 = Shaders, 2 = ResourcePacks`).
pub fn request_addons_page(tab: u8) {
    ADDONS_PAGE_REQUEST.store(tab.min(2), Ordering::Relaxed);
}

/// Consume any pending quick-navigation request for the Add-ons settings page
/// (`0 = Mods, 1 = Shaders, 2 = ResourcePacks`).
pub fn take_addons_page_request() -> Option<u8> {
    let v = ADDONS_PAGE_REQUEST.swap(u8::MAX, Ordering::Relaxed);
    (v != u8::MAX).then_some(v)
}

/// Record primary touch/mouse pointer down state and GUI `(x, y)` coordinates.
pub fn set_pointer_down(down: bool, x: f32, y: f32) {
    if x.is_finite() && y.is_finite() {
        POINTER_X_BITS.store(x.to_bits(), Ordering::Relaxed);
        POINTER_Y_BITS.store(y.to_bits(), Ordering::Relaxed);
        POINTER_DOWN.store(down, Ordering::Relaxed);
    } else {
        POINTER_DOWN.store(false, Ordering::Relaxed);
    }
}

/// Update the pointer's current GUI `(x, y)` position while moving/dragging.
pub fn update_pointer_pos(x: f32, y: f32) {
    if x.is_finite() && y.is_finite() {
        POINTER_X_BITS.store(x.to_bits(), Ordering::Relaxed);
        POINTER_Y_BITS.store(y.to_bits(), Ordering::Relaxed);
    }
}

/// Whether the primary touch/mouse pointer is currently held down.
pub fn pointer_down() -> bool {
    POINTER_DOWN.load(Ordering::Relaxed)
}

/// Last recorded GUI `(x, y)` pointer coordinates.
pub fn pointer_pos() -> (f32, f32) {
    (
        f32::from_bits(POINTER_X_BITS.load(Ordering::Relaxed)),
        f32::from_bits(POINTER_Y_BITS.load(Ordering::Relaxed)),
    )
}

/// Whether `(x, y, w, h)` is currently pressed by the held primary pointer.
pub fn is_rect_pressed(x: f32, y: f32, w: f32, h: f32) -> bool {
    if !pointer_down() {
        return false;
    }
    let (px, py) = pointer_pos();
    rect_contains_touch(x, y, w, h, px, py)
}

fn env_mobile_override() -> Option<bool> {
    static CACHED: OnceLock<Option<bool>> = OnceLock::new();
    *CACHED.get_or_init(|| {
        let raw = std::env::var("HORIZON_MOBILE_UI").ok()?;
        match raw.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Some(true),
            "0" | "false" | "no" | "off" => Some(false),
            _ => None,
        }
    })
}

/// Store display cutout / system bar / IME insets in physical pixels.
/// Called from Android's `WindowInsets` JNI bridge (`android.rs`).
pub fn set_safe_insets_px(left: i32, top: i32, right: i32, bottom: i32, ime_bottom: i32) {
    SAFE_LEFT.store(left.max(0), Ordering::Relaxed);
    SAFE_TOP.store(top.max(0), Ordering::Relaxed);
    SAFE_RIGHT.store(right.max(0), Ordering::Relaxed);
    SAFE_BOTTOM.store(bottom.max(0), Ordering::Relaxed);
    SAFE_IME_BOTTOM.store(ime_bottom.max(0), Ordering::Relaxed);
}

/// Last reported `[left, top, right, bottom, ime_bottom]` insets in physical pixels.
pub fn safe_insets_px() -> [i32; 5] {
    [
        SAFE_LEFT.load(Ordering::Relaxed),
        SAFE_TOP.load(Ordering::Relaxed),
        SAFE_RIGHT.load(Ordering::Relaxed),
        SAFE_BOTTOM.load(Ordering::Relaxed),
        SAFE_IME_BOTTOM.load(Ordering::Relaxed),
    ]
}

/// Safe insets converted from physical pixels into GUI pixels at `gui_scale`.
pub fn safe_insets_gui(gui_scale: f32) -> SafeInsets {
    let s = gui_scale.max(1.0);
    let [l, t, r, b, ime] = safe_insets_px();
    SafeInsets {
        left: l as f32 / s,
        top: t as f32 / s,
        right: r as f32 / s,
        bottom: b as f32 / s,
        ime_bottom: ime as f32 / s,
    }
}

/// Store the display's logical density in DPI (e.g. `420.0`).
/// Non-finite or non-positive values clear the density back to `0.0` (unset).
pub fn set_screen_density(dpi: f32) {
    let bits = if dpi.is_finite() && dpi > 0.0 {
        dpi.to_bits()
    } else {
        0
    };
    SCREEN_DPI_BITS.store(bits, Ordering::Relaxed);
}

/// Last reported display density in DPI, or `0.0` when unknown/desktop.
pub fn screen_density() -> f32 {
    f32::from_bits(SCREEN_DPI_BITS.load(Ordering::Relaxed))
}

/// Override [`mobile_ui_active`] (`None` restores automatic detection).
pub fn set_mobile_ui_override(override_state: Option<bool>) {
    let v = match override_state {
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    };
    MOBILE_UI_OVERRIDE.store(v, Ordering::Relaxed);
}

/// Record whether touch input is currently active.
pub fn set_touch_active(active: bool) {
    TOUCH_ACTIVE.store(active, Ordering::Relaxed);
}

/// Update the active UI profile (`0 = Pocket`, `1 = Classic`).
pub fn set_ui_profile(profile: u8) {
    UI_PROFILE.store(profile.min(1), Ordering::Relaxed);
}

/// Current UI profile (`0 = Pocket`, `1 = Classic`).
pub fn ui_profile() -> u8 {
    UI_PROFILE.load(Ordering::Relaxed)
}

/// Whether the Bedrock Ore UI / mobile layout mode is active.
///
/// True on Android, when `HORIZON_MOBILE_UI=1` is set, when the Pocket UI
/// profile (`0`) is selected, or when touch input is active.
pub fn mobile_ui_active() -> bool {
    match MOBILE_UI_OVERRIDE.load(Ordering::Relaxed) {
        1 => return false,
        2 => return true,
        _ => {}
    }
    if let Some(env) = env_mobile_override() {
        return env;
    }
    cfg!(target_os = "android")
        || TOUCH_ACTIVE.load(Ordering::Relaxed)
        || UI_PROFILE.load(Ordering::Relaxed) == 0
}

/// How many GUI units to shift a screen or field upward so `field_bottom`
/// remains clearly visible above the active soft keyboard with padding.
/// Returns `0.0` when no IME is visible or `field_bottom` is already clear.
pub fn ime_lift_y(field_bottom: f32, screen_h: f32, gui_scale: f32) -> f32 {
    let insets = safe_insets_gui(gui_scale);
    if insets.ime_bottom <= 0.0 || screen_h <= 0.0 {
        return 0.0;
    }
    let visible_bottom = (screen_h - insets.ime_bottom - IME_LIFT_PADDING).max(insets.top);
    let lift = (field_bottom - visible_bottom).max(0.0);
    lift.min((screen_h - insets.top).max(0.0))
}

// ---------------------------------------------------------------------------
// Hit-testing helpers
// ---------------------------------------------------------------------------

/// Extra touch hit-slop (in GUI units) around interactive controls on mobile.
pub fn touch_hit_slop() -> f32 {
    if mobile_ui_active() { 2.0 } else { 0.0 }
}

/// Exact point-in-rectangle test (`[x, x+w) x [y, y+h)`).
pub fn rect_contains(x: f32, y: f32, w: f32, h: f32, px: f32, py: f32) -> bool {
    px >= x && px < x + w && py >= y && py < y + h
}

/// Point-in-rectangle test expanded on all four sides by `slop`.
pub fn rect_contains_slop(x: f32, y: f32, w: f32, h: f32, px: f32, py: f32, slop: f32) -> bool {
    let s = slop.max(0.0);
    px >= x - s && px < x + w + s && py >= y - s && py < y + h + s
}

/// Point-in-rectangle test using [`touch_hit_slop`] when mobile UI is active.
pub fn rect_contains_touch(x: f32, y: f32, w: f32, h: f32, px: f32, py: f32) -> bool {
    rect_contains_slop(x, y, w, h, px, py, touch_hit_slop())
}

// ---------------------------------------------------------------------------
// Core Ore UI drawing primitives (0px corners, crisp 2px borders, 3px lips)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    /// Creeper Green — primary confirmation actions only.
    Primary,
    /// Stone Neutral — default interactive action button.
    #[default]
    Secondary,
    /// Light Stone — light raised button with dark text.
    Light,
    /// Red — destructive / cancel / danger actions.
    Danger,
}

impl ButtonVariant {
    /// `(face, active, top_bevel, bottom_lip, text_argb, text_shadow)` in ARGB.
    pub fn palette(self) -> (u32, u32, u32, u32, u32, bool) {
        match self {
            ButtonVariant::Primary => {
                let (face, active, bevel, lip, _bright, text) = accent_palette();
                (face, active, bevel, lip, text, text != TEXT_DARK)
            }
            ButtonVariant::Secondary => (
                BTN_SECONDARY,
                BTN_SECONDARY_ACTIVE,
                BTN_SECONDARY_BEVEL,
                BTN_SECONDARY_LIP,
                TEXT_PRIMARY,
                true,
            ),
            ButtonVariant::Light => (
                BTN_LIGHT,
                BTN_LIGHT_ACTIVE,
                BTN_LIGHT_BEVEL,
                BTN_LIGHT_LIP,
                BTN_LIGHT_TEXT,
                false,
            ),
            ButtonVariant::Danger => (
                BTN_DANGER,
                BTN_DANGER_ACTIVE,
                BTN_DANGER_BEVEL,
                BTN_DANGER_LIP,
                TEXT_PRIMARY,
                true,
            ),
        }
    }
}

/// Fill a rectangle with an ARGB (`0xAARRGGBB`) colour.
pub fn fill_argb(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    argb: u32,
) {
    if w > 0.0 && h > 0.0 && (argb >> 24) != 0 {
        batch.fill(atlas, x, y, w, h, argb_to_abgr(argb));
    }
}

/// Crisp 0px-corner 1px border frame around `(x, y, w, h)`.
pub fn border_1px(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    argb: u32,
) {
    if w <= 0.0 || h <= 0.0 || (argb >> 24) == 0 {
        return;
    }
    let c = argb_to_abgr(argb);
    let t = 1.0f32.min(w).min(h);
    batch.fill(atlas, x, y, w, t, c);
    if h > t {
        batch.fill(atlas, x, y + h - t, w, t, c);
    }
    if h > 2.0 * t {
        batch.fill(atlas, x, y + t, t, h - 2.0 * t, c);
        if w > t {
            batch.fill(atlas, x + w - t, y + t, t, h - 2.0 * t, c);
        }
    }
}

/// Crisp 0px-corner 2px outer border frame around `(x, y, w, h)`.
pub fn border_2px(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    argb: u32,
) {
    if w <= 0.0 || h <= 0.0 || (argb >> 24) == 0 {
        return;
    }
    let c = argb_to_abgr(argb);
    let t = 2.0f32.min(w).min(h);
    batch.fill(atlas, x, y, w, t, c);
    if h > t {
        batch.fill(atlas, x, y + h - t, w, t, c);
    }
    if h > 2.0 * t {
        batch.fill(atlas, x, y + t, t, h - 2.0 * t, c);
        if w > t {
            batch.fill(atlas, x + w - t, y + t, t, h - 2.0 * t, c);
        }
    }
}

/// Full-screen Ore UI backdrop (`BG_SCREEN_DIM` in world, `BG_SCREEN_SOLID` out of world).
pub fn screen_backdrop(batch: &mut HudBatch, atlas: &HudAtlas, in_world: bool) {
    let bg = if in_world {
        BG_SCREEN_DIM
    } else {
        BG_SCREEN_SOLID
    };
    let (w, h) = (batch.width, batch.height);
    fill_argb(batch, atlas, 0.0, 0.0, w, h, bg);
}

/// Flat charcoal Ore UI panel (`BG_PANEL`) with 2px `BORDER_OUTER` and optional
/// 1px inner top/left light + bottom/right dark bevel.
pub fn panel(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    beveled: bool,
) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    fill_argb(batch, atlas, x, y, w, h, BG_PANEL);
    border_2px(batch, atlas, x, y, w, h, BORDER_OUTER);
    if beveled && w > 6.0 && h > 6.0 {
        let (ix, iy, iw, ih) = (x + 2.0, y + 2.0, w - 4.0, h - 4.0);
        fill_argb(batch, atlas, ix, iy, iw, 1.0, BORDER_BEVEL_LIGHT);
        fill_argb(batch, atlas, ix, iy + 1.0, 1.0, ih - 1.0, BORDER_BEVEL_LIGHT);
        fill_argb(batch, atlas, ix + 1.0, iy + ih - 1.0, iw - 1.0, 1.0, BORDER_BEVEL_DARK);
        fill_argb(batch, atlas, ix + iw - 1.0, iy + 1.0, 1.0, ih - 2.0, BORDER_BEVEL_DARK);
    }
}

/// Elevated Ore UI list/option card (`BG_PANEL_ELEVATED`) with crisp 2px outer
/// border and green left/outer accent when `selected`.
pub fn card(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    selected: bool,
    hovered: bool,
) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let fill = if hovered {
        BTN_SECONDARY_ACTIVE
    } else {
        BG_PANEL_ELEVATED
    };
    let border = if selected {
        accent_bright()
    } else {
        BORDER_OUTER
    };
    fill_argb(batch, atlas, x, y, w, h, fill);
    border_2px(batch, atlas, x, y, w, h, border);
    if w > 6.0 && h > 6.0 {
        fill_argb(batch, atlas, x + 2.0, y + 2.0, w - 4.0, 1.0, BORDER_BEVEL_LIGHT);
        if selected {
            fill_argb(
                batch,
                atlas,
                x + 2.0,
                y + 2.0,
                3.0f32.min(w - 4.0),
                h - 4.0,
                accent_bright(),
            );
        }
    }
}

/// Recessed dark well (`BG_PANEL_DARK`) with 2px `BORDER_OUTER` and inverted
/// 1px inner bevel (dark top/left, light bottom/right).
pub fn inset_well(batch: &mut HudBatch, atlas: &HudAtlas, x: f32, y: f32, w: f32, h: f32) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    fill_argb(batch, atlas, x, y, w, h, BG_PANEL_DARK);
    border_2px(batch, atlas, x, y, w, h, BORDER_OUTER);
    if w > 6.0 && h > 6.0 {
        let (ix, iy, iw, ih) = (x + 2.0, y + 2.0, w - 4.0, h - 4.0);
        fill_argb(batch, atlas, ix, iy, iw, 1.0, BORDER_BEVEL_DARK);
        fill_argb(batch, atlas, ix, iy + 1.0, 1.0, ih - 1.0, BORDER_BEVEL_DARK);
        fill_argb(batch, atlas, ix + 1.0, iy + ih - 1.0, iw - 1.0, 1.0, BORDER_BEVEL_LIGHT);
        fill_argb(batch, atlas, ix + iw - 1.0, iy + 1.0, 1.0, ih - 2.0, BORDER_BEVEL_LIGHT);
    }
}

/// Ore UI screen/panel header bar (`BG_HEADER`, 1px top highlight, 2px bottom shadow)
/// with a plain-string title.
pub fn header_bar(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title: &str,
    centered: bool,
) {
    header_bar_text(batch, atlas, x, y, w, h, &Text::literal(title), centered);
}

/// Ore UI header bar with a styled [`Text`] title.
pub fn header_bar_text(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title: &Text,
    centered: bool,
) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    fill_argb(batch, atlas, x, y, w, h, BG_HEADER);
    fill_argb(batch, atlas, x, y, w, 1.0f32.min(h), BG_HEADER_HIGHLIGHT);
    let shadow_h = 2.0f32.min(h);
    fill_argb(batch, atlas, x, y + h - shadow_h, w, shadow_h, BG_HEADER_SHADOW);

    let ty = y + ((h - shadow_h - 8.0) / 2.0).floor();
    let fg = argb_to_abgr(TEXT_PRIMARY);
    if centered {
        draw_clipped_text(batch, atlas, title, x + 6.0, ty, (w - 12.0).max(0.0), fg, true, true);
    } else {
        draw_clipped_text(batch, atlas, title, x + 10.0, ty, (w - 20.0).max(0.0), fg, true, false);
    }
}

/// Draw the Bedrock Ore UI button chrome only (no text or widget recording).
///
/// Returns `(content_y_offset, text_argb, text_shadow)`:
/// - Normal / hovered: 2px black outer frame, 1px top/left bevel, 3px bottom lip.
/// - Pressed (`active && pressed`): face shifts down 2px and lip compresses to 1px.
/// - Disabled (`!active`): flat muted charcoal surface with muted text.
pub fn button_frame(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    variant: ButtonVariant,
    active: bool,
    hovered: bool,
    pressed: bool,
) -> (f32, u32, bool) {
    let pressed = pressed || (active && is_rect_pressed(x, y, w, h));
    let (face_base, face_active, bevel_base, lip_base, text_base, shadow_base) = variant.palette();
    if w <= 0.0 || h <= 0.0 {
        return (0.0, if active { text_base } else { TEXT_MUTED }, active && shadow_base);
    }

    if !active {
        border_2px(batch, atlas, x, y, w, h, BORDER_OUTER);
        let iw = (w - 4.0).max(0.0);
        let ih = (h - 4.0).max(0.0);
        if iw > 0.0 && ih > 0.0 {
            let lip = 2.0f32.min(ih);
            let face_h = (ih - lip).max(0.0);
            fill_argb(batch, atlas, x + 2.0, y + 2.0, iw, face_h, BTN_DISABLED);
            if face_h >= 1.0 {
                fill_argb(batch, atlas, x + 2.0, y + 2.0, iw, 1.0, BTN_DISABLED_BEVEL);
            }
            fill_argb(batch, atlas, x + 2.0, y + 2.0 + face_h, iw, lip, BTN_DISABLED_LIP);
        }
        return (0.0, TEXT_MUTED, false);
    }

    let face = if hovered || pressed { face_active } else { face_base };

    if pressed {
        // Compress button downward by 2px into its shadow lip.
        let shift = 2.0f32.min((h - 6.0).max(0.0));
        let bh = (h - shift).max(2.0);
        border_2px(batch, atlas, x, y + shift, w, bh, BORDER_OUTER);
        let iw = (w - 4.0).max(0.0);
        let ih = (bh - 4.0).max(0.0);
        if iw > 0.0 && ih > 0.0 {
            let lip = 1.0f32.min(ih);
            let face_h = (ih - lip).max(0.0);
            fill_argb(batch, atlas, x + 2.0, y + shift + 2.0, iw, face_h, face);
            if face_h >= 1.0 {
                fill_argb(batch, atlas, x + 2.0, y + shift + 2.0, iw, 1.0, bevel_base);
            }
            fill_argb(batch, atlas, x + 2.0, y + shift + 2.0 + face_h, iw, lip, lip_base);
        }
        return (shift * 0.5, text_base, shadow_base);
    }

    // Raised Ore UI button: 2px outer border, 3px bottom lip, 1px top & left bevel.
    border_2px(batch, atlas, x, y, w, h, BORDER_OUTER);
    let iw = (w - 4.0).max(0.0);
    let ih = (h - 4.0).max(0.0);
    if iw > 0.0 && ih > 0.0 {
        let lip = 3.0f32.min(ih);
        let face_h = (ih - lip).max(0.0);
        fill_argb(batch, atlas, x + 2.0, y + 2.0, iw, face_h, face);
        if face_h >= 1.0 {
            fill_argb(batch, atlas, x + 2.0, y + 2.0, iw, 1.0, bevel_base);
            if face_h > 1.0 && iw >= 1.0 {
                fill_argb(batch, atlas, x + 2.0, y + 3.0, 1.0, face_h - 1.0, bevel_base);
            }
        }
        fill_argb(batch, atlas, x + 2.0, y + 2.0 + face_h, iw, lip, lip_base);
    }
    (-1.0, text_base, shadow_base)
}

/// Raised Bedrock Ore UI button with plain-text label (records widget & cursor).
pub fn button(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    variant: ButtonVariant,
    active: bool,
    hovered: bool,
    pressed: bool,
) {
    let pressed = pressed || (active && is_rect_pressed(x, y, w, h));
    button_text(
        batch,
        atlas,
        x,
        y,
        w,
        h,
        &Text::literal(label),
        variant,
        active,
        hovered,
        pressed,
    );
}

/// Raised Bedrock Ore UI button with styled [`Text`] label (records widget & cursor).
pub fn button_text(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &Text,
    variant: ButtonVariant,
    active: bool,
    hovered: bool,
    pressed: bool,
) {
    let pressed = pressed || (active && is_rect_pressed(x, y, w, h));
    crate::widgets::record(&label.plain(), [x, y, w, h], active);
    crate::widgets::widget_cursor(hovered, active);
    let (y_off, text_argb, shadow) =
        button_frame(batch, atlas, x, y, w, h, variant, active, hovered, pressed);
    let ty = y + ((h - 8.0) / 2.0).floor() + y_off;
    draw_clipped_text(
        batch,
        atlas,
        label,
        x + 4.0,
        ty,
        (w - 8.0).max(0.0),
        argb_to_abgr(text_argb),
        shadow,
        true,
    );
}

/// Raised Bedrock Ore UI icon button displaying an atlas `sprite` centred inside.
pub fn icon_button(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    sprite: &str,
    icon_size: f32,
    variant: ButtonVariant,
    active: bool,
    hovered: bool,
    pressed: bool,
) {
    let pressed = pressed || (active && is_rect_pressed(x, y, w, h));
    crate::widgets::target([x, y, w, h]);
    crate::widgets::widget_cursor(hovered, active);
    let (y_off, _, _) = button_frame(batch, atlas, x, y, w, h, variant, active, hovered, pressed);
    let size = icon_size.min((w - 6.0).max(0.0)).min((h - 6.0).max(0.0));
    if size > 0.0 {
        let ix = x + ((w - size) / 2.0).floor();
        let iy = y + ((h - size) / 2.0).floor() + y_off;
        let tint = if active {
            argb_to_abgr(TEXT_PRIMARY)
        } else {
            argb_to_abgr(TEXT_MUTED)
        };
        batch.sprite_scaled(atlas, sprite, ix, iy, size, size, tint);
    }
}

/// Raised Bedrock Ore UI icon button displaying a short text/symbol glyph (`"X"`, `"+"`, `"<"`).
pub fn icon_button_glyph(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    glyph: &str,
    accessibility_label: &str,
    variant: ButtonVariant,
    active: bool,
    hovered: bool,
    pressed: bool,
) {
    let pressed = pressed || (active && is_rect_pressed(x, y, w, h));
    if !accessibility_label.is_empty() {
        crate::widgets::record(accessibility_label, [x, y, w, h], active);
    } else {
        crate::widgets::target([x, y, w, h]);
    }
    crate::widgets::widget_cursor(hovered, active);
    let (y_off, text_argb, shadow) =
        button_frame(batch, atlas, x, y, w, h, variant, active, hovered, pressed);
    let tw = HudBatch::text_width(atlas, glyph);
    let tx = x + ((w - tw) / 2.0).floor();
    let ty = y + ((h - 8.0) / 2.0).floor() + y_off;
    batch.text(atlas, glyph, tx, ty, argb_to_abgr(text_argb), shadow);
}

/// Top-right Ore UI square `X` close button with generous touch target.
pub fn close_button(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    size: f32,
    hovered: bool,
    pressed: bool,
) {
    let pressed = pressed || is_rect_pressed(x, y, size, size);
    crate::widgets::record("Close", [x, y, size, size], true);
    crate::widgets::widget_cursor(hovered, true);
    let variant = if pressed {
        ButtonVariant::Danger
    } else {
        ButtonVariant::Secondary
    };
    let (y_off, text_argb, _) =
        button_frame(batch, atlas, x, y, size, size, variant, true, hovered, pressed);
    // Draw a crisp pixel-aligned X centred in the button face.
    let cx = (x + size / 2.0).floor();
    let cy = (y + size / 2.0 + y_off).floor();
    let arm = ((size - 10.0) * 0.5).clamp(3.0, 5.0).floor() as i32;
    let c = argb_to_abgr(text_argb);
    for d in -arm..=arm {
        let df = d as f32;
        batch.fill(atlas, cx + df - 0.5, cy + df - 0.5, 2.0, 2.0, c);
        batch.fill(atlas, cx + df - 0.5, cy - df - 0.5, 2.0, 2.0, c);
    }
}

/// Flat charcoal tab strip with a crisp Creeper-green bottom underline on the
/// active tab. Records each tab as `widgets::Kind::Tab`.
pub fn tab_strip(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    labels: &[&str],
    active_index: usize,
    hovered_index: Option<usize>,
) {
    if labels.is_empty() || w <= 0.0 || h <= 0.0 {
        return;
    }
    fill_argb(batch, atlas, x, y, w, h, BG_PANEL_DARK);
    let count = labels.len();
    let tab_w = w / count as f32;

    for (i, label) in labels.iter().enumerate() {
        let tx = (x + i as f32 * tab_w).floor();
        let next_x = if i + 1 == count {
            x + w
        } else {
            (x + (i + 1) as f32 * tab_w).floor()
        };
        let tw = (next_x - tx).max(0.0);
        let is_active = i == active_index;
        let is_hovered = hovered_index == Some(i);

        crate::widgets::record_as(label, [tx, y, tw, h], true, crate::widgets::Kind::Tab(is_active));
        crate::widgets::target_as([tx, y, tw, h], crate::widgets::Kind::Tab(is_active));
        if is_hovered {
            crate::widgets::widget_cursor(true, true);
        }

        if is_active {
            fill_argb(batch, atlas, tx, y, tw, h, BG_PANEL);
            fill_argb(batch, atlas, tx, y, tw, 1.0, BORDER_BEVEL_LIGHT);
            let bar_h = 3.0f32.min(h);
            fill_argb(batch, atlas, tx, y + h - bar_h, tw, bar_h, accent_bright());
        } else {
            if is_hovered {
                fill_argb(batch, atlas, tx, y, tw, h, BG_PANEL_ELEVATED);
            }
            fill_argb(batch, atlas, tx, y + h - 2.0f32.min(h), tw, 2.0f32.min(h), BORDER_OUTER);
        }
        if i + 1 < count {
            fill_argb(batch, atlas, next_x - 1.0, y + 2.0, 1.0, (h - 4.0).max(0.0), BORDER_OUTER);
        }

        let text_argb = if is_active || is_hovered {
            TEXT_PRIMARY
        } else {
            TEXT_SECONDARY
        };
        let ty = y + ((h - 2.0 - 8.0) / 2.0).floor();
        draw_clipped_text(
            batch,
            atlas,
            &Text::literal(*label),
            tx + 4.0,
            ty,
            (tw - 8.0).max(0.0),
            argb_to_abgr(text_argb),
            true,
            true,
        );
    }
}

/// Hit-test a [`tab_strip`] and return the clicked tab index.
pub fn tab_strip_hit(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    count: usize,
    px: f32,
    py: f32,
) -> Option<usize> {
    if count == 0 || w <= 0.0 || h <= 0.0 || !rect_contains_touch(x, y, w, h, px, py) {
        return None;
    }
    let idx = (((px - x) / w) * count as f32).floor() as isize;
    Some(idx.clamp(0, count as isize - 1) as usize)
}

/// Bedrock Ore UI flat square toggle switch: dark track when off, Creeper-green
/// track when on, crisp raised light-stone square thumb.
pub fn toggle(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    on: bool,
    active: bool,
    hovered: bool,
) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    crate::widgets::widget_cursor(hovered, active);
    let track_bg = if !active {
        BTN_DISABLED
    } else if on {
        if hovered { accent_bright() } else { accent_face() }
    } else if hovered {
        BG_PANEL_ELEVATED
    } else {
        BG_PANEL_DARK
    };

    fill_argb(batch, atlas, x, y, w, h, track_bg);
    border_2px(batch, atlas, x, y, w, h, BORDER_OUTER);
    if w > 4.0 && h > 4.0 {
        let top_shade = if on && active {
            accent_lip()
        } else {
            BORDER_BEVEL_DARK
        };
        fill_argb(batch, atlas, x + 2.0, y + 2.0, w - 4.0, 1.0, top_shade);
    }

    // Subtle Bedrock I / O track glyph when wide enough.
    let thumb_w = (h - 2.0).max(8.0).min(w * 0.52).floor();
    if w >= 28.0 && h >= 12.0 {
        let glyph_y = y + ((h - 6.0) / 2.0).floor();
        if on {
            let gx = x + ((w - thumb_w) * 0.5).floor();
            fill_argb(batch, atlas, gx, glyph_y, 1.0, 6.0, accent_text());
        } else {
            let gx = x + thumb_w + ((w - thumb_w) * 0.5).floor() - 2.0;
            border_1px(batch, atlas, gx, glyph_y, 5.0, 6.0, TEXT_MUTED);
        }
    }

    let thumb_x = if on { x + w - thumb_w } else { x };
    let thumb_variant = if active {
        ButtonVariant::Light
    } else {
        ButtonVariant::Secondary
    };
    button_frame(
        batch,
        atlas,
        thumb_x,
        y,
        thumb_w,
        h,
        thumb_variant,
        active,
        hovered,
        false,
    );
}

/// Bedrock Ore UI slider: flat recessed track, Creeper-green filled left segment,
/// and crisp raised square stone thumb.
pub fn slider(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    value: f32,
    active: bool,
    hovered: bool,
) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    crate::widgets::widget_cursor(hovered, active);
    let v = value.clamp(0.0, 1.0);
    let thumb_w = 10.0f32.min(w);
    let thumb_h = h.clamp(12.0, 20.0).min(h);
    let track_h = (h * 0.35).clamp(4.0, 8.0).floor();
    let track_y = y + ((h - track_h) / 2.0).floor();

    // Recessed track.
    fill_argb(batch, atlas, x, track_y, w, track_h, BG_PANEL_DARK);
    let fill_w = ((w - 2.0).max(0.0) * v).round();
    let fill_color = if active {
        accent_bright()
    } else {
        TEXT_MUTED
    };
    if fill_w > 0.0 && track_h > 2.0 {
        fill_argb(batch, atlas, x + 1.0, track_y + 1.0, fill_w, track_h - 2.0, fill_color);
    }
    border_1px(batch, atlas, x, track_y, w, track_h, BORDER_OUTER);

    // Raised square thumb.
    let thumb_x = x + (v * (w - thumb_w).max(0.0)).floor();
    let thumb_y = y + ((h - thumb_h) / 2.0).floor();
    button_frame(
        batch,
        atlas,
        thumb_x,
        thumb_y,
        thumb_w,
        thumb_h,
        ButtonVariant::Light,
        active,
        hovered,
        false,
    );
}

/// Slider value (`0.0..=1.0`) for a pointer X coordinate over [`slider`].
pub fn slider_value(x: f32, w: f32, px: f32) -> f32 {
    ((px - (x + 5.0)) / (w - 10.0).max(1.0)).clamp(0.0, 1.0)
}

/// Bedrock Ore UI 0px rainbow hue slider: 42 vertical HSV slices across `0..360°`
/// inside a 2px `BORDER_OUTER` frame (dimmed when `!active`), with a raised square
/// stone thumb centered on `hue` displaying an inner live colour swatch.
pub fn hue_slider(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    hue: f32,
    active: bool,
    hovered: bool,
) {
    if w <= 0.0_f32 || h <= 0.0_f32 {
        return;
    }
    crate::widgets::widget_cursor(hovered, active);
    let hue = if hue.is_finite() {
        hue.clamp(0.0_f32, 360.0_f32)
    } else {
        DEFAULT_ACCENT_HUE
    };
    let frac = hue / 360.0_f32;
    let bar_h = (h * 0.6_f32).clamp(8.0_f32, 14.0_f32).min(h).floor();
    let bar_y = y + ((h - bar_h) * 0.5_f32).floor();

    border_2px(batch, atlas, x, bar_y, w, bar_h, BORDER_OUTER);
    let ix = x + 2.0_f32;
    let iy = bar_y + 2.0_f32;
    let iw = (w - 4.0_f32).max(0.0_f32);
    let ih = (bar_h - 4.0_f32).max(0.0_f32);
    if iw > 0.0_f32 && ih > 0.0_f32 {
        const SLICES: usize = 42;
        let (sat, val) = if active {
            (0.82_f32, 0.88_f32)
        } else {
            (0.22_f32, 0.42_f32)
        };
        for i in 0..SLICES {
            let x0 = ix + (iw * i as f32 / SLICES as f32).floor();
            let x1 = if i + 1 == SLICES {
                ix + iw
            } else {
                ix + (iw * (i + 1) as f32 / SLICES as f32).floor()
            };
            let sw = (x1 - x0).max(0.0_f32);
            if sw <= 0.0_f32 {
                continue;
            }
            let slice_hue = ((i as f32 + 0.5_f32) / SLICES as f32) * 360.0_f32;
            fill_argb(batch, atlas, x0, iy, sw, ih, hsv_to_argb(slice_hue, sat, val));
        }
        if !active {
            fill_argb(batch, atlas, ix, iy, iw, ih, 0x7014_1417_u32);
        }
    }

    let thumb_w = 12.0_f32.min(w);
    let thumb_h = h.clamp(12.0_f32, 20.0_f32).min(h);
    let thumb_x = (x + frac * (w - thumb_w).max(0.0_f32)).floor();
    let thumb_y = y + ((h - thumb_h) * 0.5_f32).floor();
    button_frame(
        batch,
        atlas,
        thumb_x,
        thumb_y,
        thumb_w,
        thumb_h,
        ButtonVariant::Light,
        active,
        hovered,
        false,
    );

    let sw_w = (thumb_w - 6.0_f32).max(0.0_f32);
    let sw_h = (thumb_h - 8.0_f32).max(0.0_f32);
    if sw_w >= 2.0_f32 && sw_h >= 2.0_f32 {
        let sw_x = thumb_x + ((thumb_w - sw_w) * 0.5_f32).floor();
        let sw_y = thumb_y + 3.0_f32;
        let swatch = if active {
            hsv_to_argb(hue, 0.78_f32, 0.85_f32)
        } else {
            hsv_to_argb(hue, 0.20_f32, 0.45_f32)
        };
        fill_argb(batch, atlas, sw_x, sw_y, sw_w, sw_h, swatch);
        if sw_w >= 4.0_f32 && sw_h >= 4.0_f32 {
            border_1px(batch, atlas, sw_x, sw_y, sw_w, sw_h, BORDER_OUTER);
        }
    }
}

/// Hue angle (`0.0..=360.0`) for a pointer X coordinate over [`hue_slider`].
pub fn hue_slider_value(x: f32, w: f32, px: f32) -> f32 {
    let half = 12.0_f32.min(w) * 0.5_f32;
    let travel = (w - half * 2.0_f32).max(1.0_f32);
    (((px - (x + half)) / travel).clamp(0.0_f32, 1.0_f32)) * 360.0_f32
}

/// Draw the recessed Ore UI text-field box only (used by [`text_field`],
/// `ui::EditBox`, and `screen_draw::paint`).
pub fn text_field_frame(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    focused: bool,
) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    fill_argb(batch, atlas, x, y, w, h, BG_PANEL_DARK);
    let border = if focused {
        accent_bright()
    } else {
        BORDER_OUTER
    };
    border_2px(batch, atlas, x, y, w, h, border);
    if w > 6.0 && h > 6.0 {
        fill_argb(batch, atlas, x + 2.0, y + 2.0, w - 4.0, 1.0, BORDER_BEVEL_DARK);
        if !focused {
            fill_argb(
                batch,
                atlas,
                x + 2.0,
                y + h - 3.0,
                w - 4.0,
                1.0,
                BORDER_BEVEL_LIGHT,
            );
        }
    }
}

/// Recessed Ore UI text input box displaying `value` (or muted `placeholder`
/// when empty) with green focus highlight.
pub fn text_field(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    value: &str,
    placeholder: &str,
    focused: bool,
    active: bool,
) {
    crate::widgets::target_as([x, y, w, h], crate::widgets::Kind::Field);
    text_field_frame(batch, atlas, x, y, w, h, focused && active);
    let ty = y + ((h - 8.0) / 2.0).floor();
    let max_w = (w - 10.0).max(0.0);
    if value.is_empty() {
        if !placeholder.is_empty() {
            draw_clipped_text(
                batch,
                atlas,
                &Text::literal(placeholder),
                x + 5.0,
                ty,
                max_w,
                argb_to_abgr(TEXT_MUTED),
                false,
                false,
            );
        }
    } else {
        let fg = if active { TEXT_PRIMARY } else { TEXT_MUTED };
        draw_clipped_text(
            batch,
            atlas,
            &Text::literal(value),
            x + 5.0,
            ty,
            max_w,
            argb_to_abgr(fg),
            true,
            false,
        );
    }
}

/// Centered square rect for the inline `X` clear/dismiss button inside the
/// right edge of an Ore UI search or text-input box.
pub fn search_clear_rect(x: f32, y: f32, w: f32, h: f32) -> [f32; 4] {
    let pad = 2.0_f32;
    let avail_h = (h - pad * 2.0).max(0.0);
    let size = avail_h.clamp(0.0, 14.0).min((w * 0.30).max(0.0)).floor();
    let cy = (y + (h - size) * 0.5).floor();
    let cx = (x + w - pad - size).floor();
    [cx, cy, size, size]
}

/// Touch-friendly hit test for a search/input box's inline `X` clear/dismiss button.
pub fn search_clear_hit(x: f32, y: f32, w: f32, h: f32, mx: f32, my: f32) -> bool {
    let [cx, cy, cw, ch] = search_clear_rect(x, y, w, h);
    if cw <= 0.0 || ch <= 0.0 {
        return false;
    }
    mx >= cx - 3.0 && mx <= cx + cw + 3.0 && my >= cy - 4.0 && my <= cy + ch + 4.0
}

/// Draws a clean, square, pixel-centered inline `X` clear/dismiss button inside
/// the right edge of a search or text-input box matching `ore_ui::close_button`.
pub fn draw_search_clear(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    hovered: bool,
) {
    let [cx, cy, cw, ch] = search_clear_rect(x, y, w, h);
    if cw < 6.0 || ch < 6.0 {
        return;
    }
    let pressed = is_rect_pressed(cx, cy, cw, ch);
    let bg = if pressed || hovered {
        BTN_DANGER
    } else {
        BG_PANEL_ELEVATED
    };
    fill_argb(batch, atlas, cx, cy, cw, ch, bg);
    border_1px(batch, atlas, cx, cy, cw, ch, BORDER_OUTER);
    // Crisp symmetric pixel X centred inside the square button.
    let s = cw.min(ch);
    let px = 1.0_f32;
    let arm = ((s - 6.0) * 0.5).clamp(2.0, 3.0).floor() as i32;
    let mid_x = (cx + (cw - px) * 0.5).round();
    let mid_y = (cy + (ch - px) * 0.5).round();
    let fg = if pressed || hovered {
        TEXT_PRIMARY
    } else {
        TEXT_SECONDARY
    };
    let c = argb_to_abgr(fg);
    for d in -arm..=arm {
        let df = d as f32;
        batch.fill(atlas, mid_x + df, mid_y + df, px, px, c);
        batch.fill(atlas, mid_x + df, mid_y - df, px, px, c);
    }
}

/// Ore UI progress bar: 2px outer border, recessed dark track, bright Creeper
/// green fill with 1px top highlight.
pub fn progress_bar(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    progress: f32,
) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    fill_argb(batch, atlas, x, y, w, h, BG_PANEL_DARK);
    border_2px(batch, atlas, x, y, w, h, BORDER_OUTER);
    let iw = (w - 4.0).max(0.0);
    let ih = (h - 4.0).max(0.0);
    let fill_w = (iw * progress.clamp(0.0, 1.0)).floor();
    if fill_w > 0.0 && ih > 0.0 {
        fill_argb(batch, atlas, x + 2.0, y + 2.0, fill_w, ih, accent_bright());
        if ih >= 2.0 {
            fill_argb(batch, atlas, x + 2.0, y + 2.0, fill_w, 1.0, accent_bevel());
        }
        if ih >= 3.0 {
            fill_argb(batch, atlas, x + 2.0, y + 2.0 + ih - 1.0, fill_w, 1.0, accent_lip());
        }
    }
}

/// Compact Ore UI green split-stack bar for mobile long-press stack splitting
/// directly on an inventory slot.
pub fn split_stack_bar(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    fraction: f32,
) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    fill_argb(batch, atlas, x, y, w, h, BG_PANEL_DARK);
    border_1px(batch, atlas, x, y, w, h, BORDER_OUTER);
    let iw = (w - 2.0).max(0.0);
    let ih = (h - 2.0).max(0.0);
    let fill_w = (iw * fraction.clamp(0.0, 1.0)).round();
    if fill_w > 0.0 && ih > 0.0 {
        fill_argb(batch, atlas, x + 1.0, y + 1.0, fill_w, ih, accent_bright());
    }
}

/// Solid Ore UI tooltip card (`BG_PANEL_DARK`, 2px `BORDER_OUTER`, 1px top green
/// accent line), clamped inside the safe-area viewport.
pub fn tooltip_card(batch: &mut HudBatch, atlas: &HudAtlas, lines: &[Text], cursor: (f32, f32)) {
    if lines.is_empty() {
        return;
    }
    let text_w = lines
        .iter()
        .map(|l| atlas.font.width_text(l))
        .fold(0.0f32, f32::max);
    let text_h = if lines.len() == 1 {
        8.0
    } else {
        12.0 + 10.0 * (lines.len() - 1) as f32
    };
    let pad_x = 6.0;
    let pad_y = 5.0;
    let card_w = (text_w + pad_x * 2.0).ceil();
    let card_h = (text_h + pad_y * 2.0).ceil();

    let insets = safe_insets_gui(batch.scale);
    let min_x = insets.left + 4.0;
    let min_y = insets.top + 4.0;
    let max_x = (batch.width - insets.right - 4.0 - card_w).max(min_x);
    let max_y = (batch.height - insets.bottom_with_ime() - 4.0 - card_h).max(min_y);

    let mut x = cursor.0 + 10.0;
    if x + card_w > batch.width - insets.right - 4.0 {
        x = cursor.0 - 10.0 - card_w;
    }
    let x = x.clamp(min_x, max_x).floor();
    let y = (cursor.1 - 10.0).clamp(min_y, max_y).floor();

    fill_argb(batch, atlas, x, y, card_w, card_h, BG_PANEL_DARK);
    border_2px(batch, atlas, x, y, card_w, card_h, BORDER_OUTER);
    if card_w > 4.0 {
        fill_argb(batch, atlas, x + 2.0, y + 2.0, card_w - 4.0, 1.0, accent_bright());
    }

    let mut ly = y + pad_y;
    let fg = argb_to_abgr(TEXT_PRIMARY);
    for (i, line) in lines.iter().enumerate() {
        batch.text_styled(atlas, line, x + pad_x, ly, fg, true);
        ly += if i == 0 { 12.0 } else { 10.0 };
    }
}

/// Convenience overload of [`tooltip_card`] for plain `&str` lines.
pub fn tooltip_card_str(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    lines: &[&str],
    cursor: (f32, f32),
) {
    let owned: Vec<Text> = lines.iter().map(|s| Text::literal(*s)).collect();
    tooltip_card(batch, atlas, &owned, cursor);
}

/// Flat charcoal Ore UI vertical scrollbar with raised stone thumb.
pub fn scrollbar(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    top: f32,
    bottom: f32,
    content: f32,
    scroll: f32,
    width: f32,
) {
    let Some((thumb_y, thumb_h)) = crate::ui::scrollbar_thumb(top, bottom, content, scroll) else {
        return;
    };
    let track_h = (bottom - top).max(0.0);
    if track_h <= 0.0 || width <= 0.0 {
        return;
    }
    fill_argb(batch, atlas, x, top, width, track_h, BG_PANEL_DARK);
    border_1px(batch, atlas, x, top, width, track_h, BORDER_OUTER);

    fill_argb(batch, atlas, x, thumb_y, width, thumb_h, BG_PANEL_ELEVATED);
    border_1px(batch, atlas, x, thumb_y, width, thumb_h, BORDER_OUTER);
    if width > 2.0 && thumb_h > 2.0 {
        fill_argb(
            batch,
            atlas,
            x + 1.0,
            thumb_y + 1.0,
            width - 2.0,
            1.0,
            BORDER_BEVEL_LIGHT,
        );
    }
}

// ---------------------------------------------------------------------------
// Internal text helper
// ---------------------------------------------------------------------------

fn draw_clipped_text(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    text: &Text,
    x: f32,
    y: f32,
    max_w: f32,
    abgr_color: u32,
    shadow: bool,
    centered: bool,
) {
    if max_w <= 0.0 {
        return;
    }
    let resolved = text.resolved();
    let width = atlas.font.width_text(&resolved);
    if width <= max_w {
        let tx = if centered {
            x + ((max_w - width) / 2.0).floor()
        } else {
            x
        };
        batch.text_styled(atlas, &resolved, tx, y, abgr_color, shadow);
    } else {
        let mut shown = Text::empty();
        let mut used = 0.0;
        for (i, (c, s)) in resolved.chars().enumerate() {
            used += atlas.font.advance(c, s);
            if used > max_w - 2.0 {
                break;
            }
            shown.push(resolved.slice(i, i + 1));
        }
        batch.text_styled(atlas, &shown, x, y, abgr_color, shadow);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argb_to_abgr_swaps_red_and_blue_channels() {
        assert_eq!(argb_to_abgr(0xCC14_1417), 0xCC17_1414);
        assert_eq!(argb_to_abgr(BTN_PRIMARY), crate::hud::rgba(0x3C, 0x85, 0x27, 0xFF));
        assert_eq!(argb_to_abgr(BTN_DANGER), crate::hud::rgba(0xCA, 0x36, 0x36, 0xFF));
        assert_eq!(argb_to_abgr(TEXT_WARNING), crate::hud::rgba(0xFF, 0xD5, 0x4F, 0xFF));
        assert_eq!(with_alpha(BG_PANEL, 0x80), 0x8031_3233);
    }

    #[test]
    fn safe_insets_and_ime_lift_convert_to_gui_units() {
        set_safe_insets_px(48, 24, 48, 36, 400);
        assert_eq!(safe_insets_px(), [48, 24, 48, 36, 400]);
        let gui = safe_insets_gui(4.0);
        assert_eq!(
            gui,
            SafeInsets {
                left: 12.0,
                top: 6.0,
                right: 12.0,
                bottom: 9.0,
                ime_bottom: 100.0,
            }
        );
        // Field bottom at 220 on a 270px tall screen with 100px IME + 12px padding ->
        // visible_bottom = 158, lift = 62.
        assert_eq!(ime_lift_y(220.0, 270.0, 4.0), 62.0);
        // Field already above IME stays put.
        assert_eq!(ime_lift_y(120.0, 270.0, 4.0), 0.0);
        // Reset global state for other tests.
        set_safe_insets_px(0, 0, 0, 0, 0);
    }

    #[test]
    fn screen_density_filters_invalid_values() {
        set_screen_density(420.0);
        assert_eq!(screen_density(), 420.0);
        set_screen_density(-10.0);
        assert_eq!(screen_density(), 0.0);
        set_screen_density(f32::NAN);
        assert_eq!(screen_density(), 0.0);
    }

    #[test]
    fn tab_strip_hit_finds_expected_tab() {
        assert_eq!(tab_strip_hit(0.0, 0.0, 300.0, 24.0, 3, 10.0, 10.0), Some(0));
        assert_eq!(tab_strip_hit(0.0, 0.0, 300.0, 24.0, 3, 150.0, 10.0), Some(1));
        assert_eq!(tab_strip_hit(0.0, 0.0, 300.0, 24.0, 3, 290.0, 10.0), Some(2));
        assert_eq!(tab_strip_hit(0.0, 0.0, 300.0, 24.0, 3, 150.0, 40.0), None);
    }

    #[test]
    fn hsv_to_argb_and_hue_slider_value_cover_spectrum() {
        assert_eq!(hsv_to_argb(0.0_f32, 1.0_f32, 1.0_f32), 0xFFFF_0000_u32);
        assert_eq!(hsv_to_argb(120.0_f32, 1.0_f32, 1.0_f32), 0xFF00_FF00_u32);
        assert_eq!(hsv_to_argb(240.0_f32, 1.0_f32, 1.0_f32), 0xFF00_00FF_u32);
        assert_eq!(hsv_to_argb(360.0_f32, 1.0_f32, 1.0_f32), 0xFFFF_0000_u32);
        assert_eq!(hsv_to_argb(60.0_f32, 0.0_f32, 0.5_f32), 0xFF80_8080_u32);

        assert_eq!(hue_slider_value(10.0_f32, 112.0_f32, 0.0_f32), 0.0_f32);
        assert_eq!(hue_slider_value(10.0_f32, 112.0_f32, 16.0_f32), 0.0_f32);
        assert!((hue_slider_value(10.0_f32, 112.0_f32, 66.0_f32) - 180.0_f32).abs() < 1e-3_f32);
        assert_eq!(hue_slider_value(10.0_f32, 112.0_f32, 116.0_f32), 360.0_f32);
        assert_eq!(hue_slider_value(10.0_f32, 112.0_f32, 200.0_f32), 360.0_f32);
    }

    #[test]
    fn accent_presets_monet_and_pointer_press_work() {
        set_system_accent_argb(0);
        set_accent_monet(false);
        set_accent_hue(DEFAULT_ACCENT_HUE);
        set_accent_mode(0);
        assert_eq!(accent_preset_name(0), "Creeper Green");
        assert_eq!(accent_preset_name(1), "System (Monet)");
        assert_eq!(accent_preset_argb(1), ACCENT_GREEN);
        assert_eq!(accent_face(), BTN_PRIMARY);
        assert_eq!(accent_bright(), ACCENT_GREEN_BRIGHT);

        // Hue near 106.0 keeps exact Creeper Green palette; other hues use HSV.
        set_accent_hue(106.5_f32);
        assert_eq!(accent_face(), BTN_PRIMARY);
        set_accent_hue(210.0_f32);
        assert_eq!(accent_face(), hsv_to_argb(210.0_f32, 0.72_f32, 0.62_f32));
        set_accent_hue(999.0_f32);
        assert_eq!(accent_hue(), 360.0_f32);
        set_accent_hue(-5.0_f32);
        assert_eq!(accent_hue(), 0.0_f32);

        // Monet toggle overrides hue with system accent (or Creeper Green fallback).
        set_accent_monet(true);
        assert_eq!(accent_face(), BTN_PRIMARY);
        set_system_accent_argb(0x0012_3456);
        assert_eq!(system_accent_argb(), Some(0xFF12_3456));
        assert_eq!(accent_face(), 0xFF12_3456);
        set_system_accent_argb(0x00FF_EE88); // Bright Monet accent -> dark text
        assert_eq!(accent_text(), TEXT_DARK);

        set_accent_monet(false);
        set_accent_hue(DEFAULT_ACCENT_HUE);
        set_accent_mode(0);
        set_system_accent_argb(0);

        request_touch_editor();
        assert!(take_touch_editor_request());
        assert!(!take_touch_editor_request());

        request_addons_page(1);
        assert_eq!(take_addons_page_request(), Some(1));
        assert_eq!(take_addons_page_request(), None);
        request_addons_page(99);
        assert_eq!(take_addons_page_request(), Some(2));

        set_pointer_down(true, 20.0, 30.0);
        assert!(pointer_down());
        assert_eq!(pointer_pos(), (20.0, 30.0));
        assert!(is_rect_pressed(10.0, 20.0, 40.0, 20.0));
        assert!(!is_rect_pressed(80.0, 20.0, 40.0, 20.0));
        update_pointer_pos(90.0, 25.0);
        assert!(is_rect_pressed(80.0, 20.0, 40.0, 20.0));
        set_pointer_down(false, 90.0, 25.0);
        assert!(!is_rect_pressed(80.0, 20.0, 40.0, 20.0));
    }
}
