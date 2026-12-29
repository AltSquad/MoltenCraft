//! The loom and crafter screens' own drawing as `GuiGraphicsExtractor` calls:
//! `LoomScreen.extractBackground` (slot icons, the scroller, the pattern
//! buttons with their banner swatches and tooltip, the result banner or the
//! six-layer error) and `CrafterScreen`'s background, disabled slots and
//! redstone arrow. Computed without drawing so `tools/test_screen_layout_parity.py`
//! can compare them with the vanilla client; the game paints the same calls.
use crate::{
    banner::{self, BannerLayer, Banners},
    hud::{HudAtlas, HudBatch},
    ore_ui::{self, SafeInsets},
    text::Text,
};
use std::sync::Arc;

/// One call a screen makes.
#[derive(Clone, Debug, PartialEq)]
pub enum ScreenDraw {
    /// `fillGradient(0, 0, width, height, ..)`: the dimmed world behind a menu.
    Gradient { x1: i32, y1: i32 },
    /// `blit(texture, x, y, 0, 0, w, h, tw, th)`: a container background.
    Blit {
        texture: &'static str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        tw: i32,
        th: i32,
    },
    /// `blitSprite(sprite, x, y, w, h)` of a GUI sprite.
    Sprite {
        id: String,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    },
    /// `bannerPattern(flag, base, layers, x0, y0, x1, y1)`: the result preview.
    Banner {
        base: String,
        layers: Vec<BannerLayer>,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
    },
    /// `setTooltipForNextFrame` with a translation key.
    Tooltip { key: String },
    /// `getSprite(id)`: the atlas sprite the following `Atlas` blit uses.
    SpriteOf { id: String },
    /// `fill(x0, y0, x1, y1, argb)`.
    Fill {
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        color: i32,
    },
    /// `blit(atlas, x0, y0, x1, y1, u0, u1, v0, v1)` with the UVs as fractions
    /// of the sprite named by the last `SpriteOf`.
    Atlas {
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        uv: [f32; 4],
    },
}

/// What `LoomScreen.extractBackground` reads.
pub struct LoomView<'a> {
    pub width: i32,
    pub height: i32,
    pub left: i32,
    pub top: i32,
    pub has_banner: bool,
    pub has_dye: bool,
    pub has_pattern: bool,
    /// `menu.getSelectablePatterns()`.
    pub patterns: &'a [Arc<str>],
    /// `menu.getSelectedBannerPatternIndex()`.
    pub selected: i32,
    pub display: bool,
    pub has_max: bool,
    pub scroll: f32,
    pub start_row: usize,
    /// The result banner's colour and layers (`resultBannerPatterns`).
    pub result: Option<(&'a str, &'a [BannerLayer])>,
    /// The dye stack's colour (`DataComponents.DYE`, white without one).
    pub dye: &'a str,
    pub mouse: (f32, f32),
}

/// `DyeColor.getTextureDiffuseColor` as an opaque ARGB int.
fn diffuse(dye: &str) -> i32 {
    (banner::dye_rgb(dye) | 0xFF00_0000) as i32
}

fn sprite(id: &str, x: i32, y: i32, w: i32, h: i32) -> ScreenDraw {
    ScreenDraw::Sprite {
        id: id.to_owned(),
        x,
        y,
        w,
        h,
    }
}

/// `LoomScreen.extractBackground`.
pub fn loom(v: &LoomView, banners: &Banners) -> Vec<ScreenDraw> {
    let (xo, yo) = (v.left, v.top);
    let mut out = vec![
        ScreenDraw::Gradient {
            x1: v.width,
            y1: v.height,
        },
        ScreenDraw::Blit {
            texture: "textures/gui/container/loom.png",
            x: xo,
            y: yo,
            w: 176,
            h: 166,
            tw: 256,
            th: 256,
        },
    ];
    for (has, icon, x, y) in [
        (v.has_banner, "banner", 13, 26),
        (v.has_dye, "dye", 33, 26),
        (v.has_pattern, "banner_pattern", 23, 45),
    ] {
        if !has {
            out.push(sprite(
                &format!("container/slot/{icon}"),
                xo + x,
                yo + y,
                16,
                16,
            ));
        }
    }
    let sy = (41.0 * v.scroll) as i32;
    let active = v.display && v.patterns.len() > 16;
    out.push(sprite(
        if active {
            "container/loom/scroller"
        } else {
            "container/loom/scroller_disabled"
        },
        xo + 119,
        yo + 13 + sy,
        12,
        15,
    ));
    match v.result {
        Some((base, layers)) if !v.has_max => out.push(ScreenDraw::Banner {
            base: base.to_owned(),
            layers: layers.to_vec(),
            x0: xo + 141,
            y0: yo + 8,
            x1: xo + 161,
            y1: yo + 48,
        }),
        _ if v.has_max => out.push(sprite("container/loom/error", xo + 138, yo + 52, 26, 26)),
        _ => {}
    }
    if v.display {
        let (x, y) = (xo + 60, yo + 13);
        'rows: for row in 0..4 {
            for column in 0..4 {
                let index = (row + v.start_row) * 4 + column;
                let Some(pattern) = v.patterns.get(index) else {
                    break 'rows;
                };
                let (px, py) = (x + column as i32 * 14, y + row as i32 * 14);
                let (mx, my) = v.mouse;
                let highlighted = mx >= px as f32
                    && my >= py as f32
                    && mx < (px + 14) as f32
                    && my < (py + 14) as f32;
                let button = if index as i32 == v.selected {
                    "container/loom/pattern_selected"
                } else if highlighted {
                    out.push(ScreenDraw::Tooltip {
                        key: banners.layer_key(&BannerLayer::new(pattern, v.dye)),
                    });
                    "container/loom/pattern_highlighted"
                } else {
                    "container/loom/pattern"
                };
                out.push(sprite(button, px, py, 14, 14));
                // extractBannerOnButton: a grey 5x10 swatch with the pattern's front.
                out.push(ScreenDraw::SpriteOf {
                    id: banners.banner_texture(pattern),
                });
                let (bx, by) = (px + 4, py + 2);
                out.push(ScreenDraw::Fill {
                    x0: bx,
                    y0: by,
                    x1: bx + 5,
                    y1: by + 10,
                    color: diffuse("gray"),
                });
                let v0 = 1.0 / 64.0;
                out.push(ScreenDraw::Atlas {
                    x0: bx,
                    y0: by,
                    x1: bx + 5,
                    y1: by + 10,
                    uv: [0.0, 21.0 / 64.0, v0, v0 + 40.0 / 64.0],
                });
            }
        }
    }
    out
}

/// What `CrafterScreen` draws besides the generic container parts.
pub struct CrafterView {
    pub width: i32,
    pub height: i32,
    pub left: i32,
    pub top: i32,
    pub disabled: [bool; 9],
    pub powered: bool,
}

/// `CrafterScreen.extractBackground`, the disabled slots of `extractSlot`
/// and `extractRedstone`.
pub fn crafter(v: &CrafterView) -> Vec<ScreenDraw> {
    let mut out = vec![
        ScreenDraw::Gradient {
            x1: v.width,
            y1: v.height,
        },
        ScreenDraw::Blit {
            texture: "textures/gui/container/crafter.png",
            x: (v.width - 176) / 2,
            y: (v.height - 166) / 2,
            w: 176,
            h: 166,
            tw: 256,
            th: 256,
        },
    ];
    for (i, disabled) in v.disabled.iter().enumerate() {
        if *disabled {
            let (x, y) = (26 + (i % 3) as i32 * 18, 17 + (i / 3) as i32 * 18);
            out.push(sprite(
                "container/crafter/disabled_slot",
                v.left + x - 1,
                v.top + y - 1,
                18,
                18,
            ));
        }
    }
    out.push(sprite(
        if v.powered {
            "container/crafter/powered_redstone"
        } else {
            "container/crafter/unpowered_redstone"
        },
        v.width / 2 + 9,
        v.height / 2 - 48,
        16,
        16,
    ));
    out
}

// ---------------------------------------------------------------------------
// Shared Bedrock Ore UI mobile container scaling & chrome helpers
// ---------------------------------------------------------------------------

/// Compute a safe-area-aware centered container origin `(x, y)` in GUI pixels.
/// Keeps tall screens (double chests, beacons) and wide screens (villager trading)
/// inside [`ore_ui::safe_insets_gui`] whenever the usable viewport permits.
pub fn safe_centered_origin(
    screen_w: f32,
    screen_h: f32,
    scale: f32,
    content_w: f32,
    content_h: f32,
) -> (f32, f32) {
    let insets = ore_ui::safe_insets_gui(scale);
    let [sx, sy, sw, sh] = insets.content_rect(screen_w, screen_h);
    let x = if sw >= content_w {
        sx + ((sw - content_w) * 0.5).trunc()
    } else {
        sx.max(((screen_w - content_w) * 0.5).trunc())
    };
    let y = if sh >= content_h {
        sy + ((sh - content_h) * 0.5).trunc()
    } else {
        sy.max(((screen_h - content_h) * 0.5).trunc())
    };
    (x, y)
}

/// Reusable Bedrock Ore UI mobile container frame, header bar, and `X` close
/// button geometry clamped cleanly inside [`SafeInsets`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContainerChrome {
    /// Outer Ore UI charcoal panel `[x, y, w, h]`.
    pub panel: [f32; 4],
    /// Top Ore UI header strip `[x, y, w, h]`.
    pub header: [f32; 4],
    /// Top-right square `X` close button `[x, y, size, size]`.
    pub close: [f32; 4],
    /// Active safe-area insets in GUI pixels.
    pub insets: SafeInsets,
}

/// Compute [`ContainerChrome`] wrapping a container content rectangle
/// `(content_x, content_y, content_w, content_h)` while respecting `SafeInsets`
/// and keeping the `X` close button inside the container bounds so clicks never
/// count as outside-window drops.
pub fn container_chrome(
    batch: &HudBatch,
    content_x: f32,
    content_y: f32,
    content_w: f32,
    content_h: f32,
    header_h: f32,
) -> ContainerChrome {
    container_chrome_in(
        batch.width,
        batch.height,
        batch.scale,
        content_x,
        content_y,
        content_w,
        content_h,
        header_h,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn container_chrome_in(
    screen_w: f32,
    screen_h: f32,
    scale: f32,
    content_x: f32,
    content_y: f32,
    content_w: f32,
    content_h: f32,
    header_h: f32,
) -> ContainerChrome {
    let insets = ore_ui::safe_insets_gui(scale);
    let pad = 3.0;
    let safe_left = insets.left;
    let safe_top = insets.top;
    let safe_right = (screen_w - insets.right).max(safe_left);
    let safe_bottom = (screen_h - insets.bottom).max(safe_top);

    let px0 = (content_x - pad).max(safe_left).floor();
    let py0 = (content_y - pad).max(safe_top).floor();
    let px1 = (content_x + content_w + pad).min(safe_right).ceil();
    let py1 = (content_y + content_h + pad).min(safe_bottom).ceil();
    let panel = [px0, py0, (px1 - px0).max(0.0), (py1 - py0).max(0.0)];

    let hh = header_h.clamp(12.0, 20.0).floor();
    let hx0 = (px0 + 2.0).max(content_x).floor();
    let hy0 = (py0 + 2.0).max(content_y).floor();
    let hx1 = (px1 - 2.0).min(content_x + content_w).ceil();
    let header = [hx0, hy0, (hx1 - hx0).max(0.0), hh];

    let close_size = (hh - 2.0).clamp(11.0, 16.0).floor();
    let close_max_x = (content_x + content_w - close_size - 1.0)
        .min(safe_right - close_size - 1.0);
    let close_x = close_max_x.max(content_x + 1.0).floor();
    let close_y = (hy0 + ((hh - close_size) * 0.5).floor().max(0.0))
        .max(safe_top + 1.0)
        .min((content_y + content_h - close_size - 1.0).max(content_y))
        .floor();
    let close = [close_x, close_y, close_size, close_size];

    ContainerChrome {
        panel,
        header,
        close,
        insets,
    }
}

impl ContainerChrome {
    /// Draw the standard dimmed Ore UI world backdrop behind the container.
    pub fn draw_backdrop(&self, batch: &mut HudBatch, atlas: &HudAtlas) {
        ore_ui::screen_backdrop(batch, atlas, true);
    }

    /// Draw the crisp 0px-corner charcoal Ore UI container panel frame.
    pub fn draw_panel(&self, batch: &mut HudBatch, atlas: &HudAtlas) {
        ore_ui::panel(
            batch,
            atlas,
            self.panel[0],
            self.panel[1],
            self.panel[2],
            self.panel[3],
            true,
        );
    }

    /// Draw the Ore UI header bar with a styled [`Text`] title and top-right `X` close button.
    pub fn draw_header_text(
        &self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        title: &Text,
        centered: bool,
        cursor: (f32, f32),
    ) {
        let [hx, hy, hw, hh] = self.header;
        if hw > 0.0 && hh > 0.0 {
            ore_ui::fill_argb(batch, atlas, hx, hy, hw, hh, ore_ui::BG_HEADER);
            ore_ui::fill_argb(
                batch,
                atlas,
                hx,
                hy,
                hw,
                1.0f32.min(hh),
                ore_ui::BG_HEADER_HIGHLIGHT,
            );
            let sh = 2.0f32.min(hh);
            ore_ui::fill_argb(batch, atlas, hx, hy + hh - sh, hw, sh, ore_ui::BG_HEADER_SHADOW);
            let title_w = (self.close[0] - hx - 2.0).max(0.0);
            if title_w > 4.0 {
                ore_ui::header_bar_text(batch, atlas, hx, hy, title_w, hh, title, centered);
            }
        }
        self.draw_close(batch, atlas, cursor);
    }

    /// Draw the Ore UI header bar with a plain string title and top-right `X` close button.
    pub fn draw_header(
        &self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        title: &str,
        centered: bool,
        cursor: (f32, f32),
    ) {
        self.draw_header_text(batch, atlas, &Text::literal(title), centered, cursor);
    }

    /// Draw only the top-right `X` close button (for screens with custom header layouts).
    pub fn draw_close(&self, batch: &mut HudBatch, atlas: &HudAtlas, cursor: (f32, f32)) {
        let [cx, cy, cs, _] = self.close;
        let hovered = self.close_hit(cursor);
        ore_ui::close_button(batch, atlas, cx, cy, cs, hovered, false);
    }

    /// Touch-forgiving hit test for the top-right `X` close button.
    pub fn close_hit(&self, cursor: (f32, f32)) -> bool {
        ore_ui::rect_contains_touch(
            self.close[0],
            self.close[1],
            self.close[2],
            self.close[3],
            cursor.0,
            cursor.1,
        )
    }
}

/// Draw a single 18x18 recessed Ore UI item slot well centered on an item at `(slot_x, slot_y)`.
pub fn draw_slot_frame(batch: &mut HudBatch, atlas: &HudAtlas, slot_x: f32, slot_y: f32) {
    let (x, y) = (slot_x - 1.0, slot_y - 1.0);
    ore_ui::fill_argb(batch, atlas, x, y, 18.0, 18.0, ore_ui::BG_PANEL_DARK);
    ore_ui::fill_argb(batch, atlas, x, y, 18.0, 1.0, ore_ui::BORDER_OUTER);
    ore_ui::fill_argb(batch, atlas, x, y + 1.0, 1.0, 17.0, ore_ui::BORDER_OUTER);
    ore_ui::fill_argb(batch, atlas, x + 1.0, y + 17.0, 17.0, 1.0, ore_ui::BORDER_BEVEL_LIGHT);
    ore_ui::fill_argb(batch, atlas, x + 17.0, y + 1.0, 1.0, 16.0, ore_ui::BORDER_BEVEL_LIGHT);
}

/// Draw a `cols x rows` Ore UI recessed item slot grid starting at item origin `(x, y)` (18px pitch).
pub fn draw_slot_grid(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    cols: usize,
    rows: usize,
) {
    if cols == 0 || rows == 0 {
        return;
    }
    let (gx, gy) = (x - 2.0, y - 2.0);
    let (gw, gh) = (cols as f32 * 18.0 + 2.0, rows as f32 * 18.0 + 2.0);
    ore_ui::fill_argb(batch, atlas, gx, gy, gw, gh, ore_ui::BORDER_OUTER);
    for r in 0..rows {
        for c in 0..cols {
            draw_slot_frame(batch, atlas, x + c as f32 * 18.0, y + r as f32 * 18.0);
        }
    }
}

/// Draw the standard 9x3 player inventory + 9x1 hotbar in crisp Ore UI style.
pub fn draw_player_inventory_grid(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    inv_x: f32,
    inv_y: f32,
    label: &str,
) {
    if !label.is_empty() {
        batch.text(
            atlas,
            label,
            inv_x,
            inv_y - 11.0,
            ore_ui::color(ore_ui::TEXT_SECONDARY),
            true,
        );
    }
    draw_slot_grid(batch, atlas, inv_x, inv_y, 9, 3);
    draw_slot_grid(batch, atlas, inv_x, inv_y + 58.0, 9, 1);
}

/// Draw a crisp Ore UI horizontal progress indicator (Creeper green when active).
pub fn draw_progress_arrow(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    progress: f32,
) {
    ore_ui::progress_bar(batch, atlas, x, y, w, h, progress);
}

/// Draw a crisp mobile tap-clue banner below (or above, if tight) `panel`,
/// clamped cleanly inside `SafeInsets`, so Enchanting / Beacon / Trading never
/// rely on mouse-only hover tooltips.
pub fn draw_clue_banner(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    panel: [f32; 4],
    title: &str,
    detail: &str,
    accent_ok: bool,
) {
    if title.is_empty() && detail.is_empty() {
        return;
    }
    let insets = ore_ui::safe_insets_gui(batch.scale);
    let safe_left = insets.left + 4.0;
    let safe_right = (batch.width - insets.right - 4.0).max(safe_left);
    let safe_top = insets.top + 2.0;
    let safe_bottom = (batch.height - insets.bottom_with_ime() - 2.0).max(safe_top);

    let has_detail = !detail.is_empty();
    let bh = if has_detail { 26.0 } else { 16.0 };
    let text_w = HudBatch::text_width(atlas, title).max(HudBatch::text_width(atlas, detail));
    let bw = (text_w + 14.0)
        .max(panel[2].min(safe_right - safe_left))
        .min((safe_right - safe_left).max(0.0))
        .ceil();
    if bw <= 8.0 {
        return;
    }
    let bx = (panel[0] + (panel[2] - bw) * 0.5)
        .clamp(safe_left, (safe_right - bw).max(safe_left))
        .floor();
    let below_y = panel[1] + panel[3] + 3.0;
    let above_y = panel[1] - bh - 3.0;
    let by = if below_y + bh <= safe_bottom {
        below_y
    } else if above_y >= safe_top {
        above_y
    } else {
        (safe_bottom - bh).max(safe_top)
    }
    .floor();

    ore_ui::fill_argb(batch, atlas, bx, by, bw, bh, ore_ui::BG_PANEL_DARK);
    ore_ui::border_2px(batch, atlas, bx, by, bw, bh, ore_ui::BORDER_OUTER);
    let accent = if accent_ok {
        ore_ui::ACCENT_GREEN_BRIGHT
    } else {
        ore_ui::TEXT_WARNING
    };
    ore_ui::fill_argb(batch, atlas, bx + 2.0, by + 2.0, (bw - 4.0).max(0.0), 2.0, accent);

    let max_text_w = (bw - 12.0).max(0.0);
    let clip = |s: &str| -> String {
        if HudBatch::text_width(atlas, s) <= max_text_w {
            return s.to_owned();
        }
        let mut out = String::new();
        for ch in s.chars() {
            out.push(ch);
            if HudBatch::text_width(atlas, &out) > max_text_w - 6.0 {
                out.pop();
                out.push_str("..");
                break;
            }
        }
        out
    };

    let t = clip(title);
    batch.text(
        atlas,
        &t,
        bx + 6.0,
        by + 5.0,
        ore_ui::color(ore_ui::TEXT_PRIMARY),
        true,
    );
    if has_detail {
        let d = clip(detail);
        let d_col = if accent_ok {
            ore_ui::TEXT_SECONDARY
        } else {
            ore_ui::TEXT_WARNING
        };
        batch.text(atlas, &d, bx + 6.0, by + 15.0, ore_ui::color(d_col), true);
    }
}

#[cfg(test)]
mod ore_ui_container_tests {
    use super::*;

    #[test]
    fn safe_centered_origin_respects_notches_and_tall_chests() {
        ore_ui::set_safe_insets_px(40, 20, 40, 20, 0);
        // Scale 2 -> insets: left 20, top 10, right 20, bottom 10.
        // Double chest is 176x222 on a 400x260 screen -> usable [20, 10, 360, 240].
        let (x, y) = safe_centered_origin(400.0, 260.0, 2.0, 176.0, 222.0);
        assert_eq!(x, 112.0);
        assert_eq!(y, 19.0);
        assert!(y >= 10.0);
        assert!(y + 222.0 <= 250.0);

        // Tall screen where content_h exceeds usable height still clamps to safe top.
        let (_, tight_y) = safe_centered_origin(400.0, 230.0, 2.0, 176.0, 222.0);
        assert!(tight_y >= 10.0);

        ore_ui::set_safe_insets_px(0, 0, 0, 0, 0);
    }

    #[test]
    fn container_chrome_keeps_close_button_inside_bounds_and_safe_insets() {
        ore_ui::set_safe_insets_px(24, 16, 24, 16, 0);
        let chrome = container_chrome_in(360.0, 240.0, 2.0, 92.0, 9.0, 176.0, 222.0, 16.0);
        // Safe insets at scale 2: left 12, top 8, right 12, bottom 8.
        assert!(chrome.panel[0] >= 12.0);
        assert!(chrome.panel[1] >= 8.0);
        assert!(chrome.panel[0] + chrome.panel[2] <= 348.0);
        assert!(chrome.panel[1] + chrome.panel[3] <= 232.0);
        // Close button stays inside both container bounds and safe insets.
        assert!(chrome.close[0] >= 92.0);
        assert!(chrome.close[0] + chrome.close[2] <= 92.0 + 176.0);
        assert!(chrome.close[1] >= 9.0);
        assert!(chrome.close[1] + chrome.close[3] <= 9.0 + 222.0);
        assert!(chrome.close_hit((chrome.close[0] + 4.0, chrome.close[1] + 4.0)));
        ore_ui::set_safe_insets_px(0, 0, 0, 0, 0);
    }
}
