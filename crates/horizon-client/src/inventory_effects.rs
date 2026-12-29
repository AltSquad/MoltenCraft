//! `EffectsInInventory`: active effect panels beside survival and creative
//! inventories, with compact icons when there is little room on the right.
use crate::{
    effects::EffectInstance,
    hud::{HudAtlas, HudBatch},
    hud_overlays::{EffectIcon, compare_effects, java_sort},
};

#[derive(Debug, PartialEq)]
pub struct EffectPanel {
    pub icon: EffectIcon,
    pub name: String,
    pub duration: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub spacing: i32,
}

/// Lay out panels using the container's actual origin (including recipe book
/// shifts). Vanilla hides them when fewer than 32 GUI pixels remain.
pub fn panels(
    screen_width: i32,
    origin: [i32; 2],
    image_width: i32,
    effects: &[EffectInstance],
    tick_rate: f32,
    translate: &dyn Fn(&str) -> Option<String>,
    text_width: &dyn Fn(&str) -> i32,
) -> Vec<EffectPanel> {
    let (safe_right, safe_top) = if crate::ore_ui::mobile_ui_active() {
        let scale = crate::hud::GUI_SCALE
            .load(std::sync::atomic::Ordering::Relaxed)
            .max(1) as f32;
        let insets = crate::ore_ui::safe_insets_gui(scale);
        (insets.right.ceil() as i32, insets.top.ceil() as i32)
    } else {
        (0, 0)
    };
    let x = origin[0] + image_width + if crate::ore_ui::mobile_ui_active() { 6 } else { 2 };
    let available = (screen_width - safe_right) - x;
    if effects.is_empty() || available < 32 {
        return Vec::new();
    }
    let max_width = if available >= 120 { available - 7 } else { 32 };
    let spacing = if effects.len() > 5 {
        132 / (effects.len() as i32 - 1)
    } else {
        33
    };
    let mut sorted: Vec<_> = effects.iter().map(|e| (e, EffectIcon::from(e))).collect();
    java_sort(&mut sorted, |a, b| compare_effects(&a.1, &b.1));
    let base_y = origin[1].max(safe_top + 2);
    sorted
        .into_iter()
        .enumerate()
        .map(|(i, (effect, icon))| {
            let mut name = translate(&format!("effect.minecraft.{}", effect.id))
                .unwrap_or_else(|| effect.id.to_owned());
            if (1..=9).contains(&effect.amplifier) {
                let level = effect.amplifier + 1;
                let suffix = translate(&format!("enchantment.level.{level}"))
                    .unwrap_or_else(|| crate::enchant::level_name(level as u32));
                name = format!("{name} {suffix}");
            }
            let duration = if effect.duration == -1 {
                translate("effect.duration.infinite").unwrap_or_else(|| "∞".to_owned())
            } else {
                // StringUtil.formatTickDuration uses the level's current rate.
                let seconds = (effect.duration as f32 / tick_rate) as i32;
                let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
                if hours > 0 {
                    format!("{hours:02}:{minutes:02}:{seconds:02}")
                } else {
                    format!("{minutes:02}:{seconds:02}")
                }
            };
            let width = max_width.min(39 + text_width(&name).max(text_width(&duration)));
            EffectPanel {
                icon,
                name,
                duration,
                x,
                y: base_y + i as i32 * spacing,
                width,
                spacing,
            }
        })
        .collect()
}

/// The inventory effect background has a four-pixel nine-slice border. Since
/// its height stays 32, only horizontal slicing/tiling is needed.
fn background(batch: &mut HudBatch, atlas: &HudAtlas, panel: &EffectPanel) {
    let name = if panel.icon.ambient {
        "gui/sprites/container/inventory/effect_background_ambient"
    } else {
        "gui/sprites/container/inventory/effect_background"
    };
    let Some(rect) = atlas.sprites.get(name).copied() else {
        return;
    };
    let mut strip = |dx: i32, sx: i32, width: i32| {
        let mut r = rect;
        let du = rect.u1 - rect.u0;
        r.u0 = rect.u0 + du * sx as f32 / 32.0;
        r.u1 = r.u0 + du * width as f32 / 32.0;
        batch.rect_uv(
            (panel.x + dx) as f32,
            panel.y as f32,
            width as f32,
            32.0,
            r,
            u32::MAX,
        );
    };
    strip(0, 0, 4);
    let mut dx = 4;
    while dx < panel.width - 4 {
        let width = 24.min(panel.width - 4 - dx);
        strip(dx, 4, width);
        dx += width;
    }
    strip(panel.width - 4, 28, 4);
}

/// Crisp 0px Bedrock Ore UI charcoal effect badge with 2px `BORDER_OUTER` and
/// accent strip, rendered inside `SafeInsets` on mobile.
fn background_ore_ui(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    ambient: bool,
) {
    use crate::ore_ui;
    let fill = if ambient {
        ore_ui::BG_PANEL_ELEVATED
    } else {
        ore_ui::BG_PANEL
    };
    ore_ui::fill_argb(batch, atlas, x, y, w, h, fill);
    ore_ui::border_2px(batch, atlas, x, y, w, h, ore_ui::BORDER_OUTER);
    if w > 6.0 && h > 6.0 {
        ore_ui::fill_argb(
            batch,
            atlas,
            x + 2.0,
            y + 2.0,
            w - 4.0,
            1.0,
            ore_ui::BORDER_BEVEL_LIGHT,
        );
        let accent = if ambient {
            ore_ui::TEXT_WARNING
        } else {
            ore_ui::ACCENT_GREEN_BRIGHT
        };
        ore_ui::fill_argb(batch, atlas, x + 2.0, y + 2.0, 2.0, h - 4.0, accent);
    }
}

/// Paint panels and return the full name/duration tooltip for a hovered compact
/// or clipped panel. Its hover height follows the spacing of overlapping rows.
pub fn paint(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    panels: &[EffectPanel],
    cursor: [i32; 2],
) -> Option<[(String, u32); 2]> {
    let mobile = crate::ore_ui::mobile_ui_active();
    let insets = if mobile {
        crate::ore_ui::safe_insets_gui(batch.scale)
    } else {
        crate::ore_ui::SafeInsets::default()
    };
    let mut tooltip = None;
    for panel in panels {
        let (px, py, pw) = if mobile {
            let max_right = (batch.width - insets.right - 2.0).max(insets.left + 32.0);
            let px = (panel.x as f32).max(insets.left + 2.0);
            let avail_w = (max_right - px).floor();
            if avail_w < 30.0 {
                continue;
            }
            let py = (panel.y as f32).max(insets.top + 2.0);
            if py + 32.0 > batch.height - insets.bottom - 2.0 {
                continue;
            }
            (px, py, (panel.width as f32).min(avail_w))
        } else {
            (panel.x as f32, panel.y as f32, panel.width as f32)
        };

        if mobile {
            background_ore_ui(batch, atlas, px, py, pw, 32.0, panel.icon.ambient);
        } else {
            background(batch, atlas, panel);
        }
        let text_width = pw as i32 - 39;
        let clipped = atlas.font.width(&panel.name).ceil() as i32 > text_width;
        if text_width > 0 {
            let shown = if clipped {
                let available = text_width as f32 - atlas.font.width("...");
                let count = atlas.font.fit(&panel.name, available);
                format!("{}...", panel.name.chars().take(count).collect::<String>())
            } else {
                panel.name.clone()
            };
            let (name_color, dur_color) = if mobile {
                (
                    crate::ore_ui::argb_to_abgr(crate::ore_ui::TEXT_PRIMARY),
                    crate::ore_ui::argb_to_abgr(crate::ore_ui::TEXT_SECONDARY),
                )
            } else {
                (u32::MAX, 0xff808080)
            };
            batch.text(atlas, &shown, px + 32.0, py + 7.0, name_color, true);
            batch.text(atlas, &panel.duration, px + 32.0, py + 16.0, dur_color, true);
        }
        batch.sprite_scaled(
            atlas,
            &format!("mob_effect/{}", panel.icon.id),
            px + 7.0,
            py + 7.0,
            18.0,
            18.0,
            u32::MAX,
        );
        let hit = if mobile {
            crate::ore_ui::rect_contains_touch(
                px,
                py,
                pw,
                panel.spacing as f32,
                cursor[0] as f32,
                cursor[1] as f32,
            )
        } else {
            cursor[0] >= panel.x
                && cursor[0] <= panel.x + panel.width
                && cursor[1] >= panel.y
                && cursor[1] <= panel.y + panel.spacing
        };
        if (text_width <= 0 || clipped) && hit {
            tooltip = Some([
                (panel.name.clone(), u32::MAX),
                (panel.duration.clone(), u32::MAX),
            ]);
        }
    }
    tooltip
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(width: i32, effects: &[EffectInstance]) -> Vec<EffectPanel> {
        panels(
            width,
            [72, 37],
            176,
            effects,
            20.0,
            &|key| match key {
                "effect.minecraft.levitation" => Some("Levitation".into()),
                "effect.minecraft.speed" => Some("Speed".into()),
                _ => None,
            },
            &|text| text.chars().count() as i32 * 6,
        )
    }

    #[test]
    fn inventory_labels_levels_and_durations() {
        let effects = [
            EffectInstance::new("levitation", -1, 0),
            EffectInstance::new("speed", 450, 1),
        ];
        let p = layout(480, &effects);
        assert_eq!(p.len(), 2);
        // Natural order puts shorter durations before infinite effects.
        assert_eq!(
            (&p[0].name, &p[0].duration),
            (&"Speed II".into(), &"00:22".into())
        );
        assert_eq!(
            (&p[1].name, &p[1].duration),
            (&"Levitation".into(), &"∞".into())
        );
        assert_eq!((p[0].x, p[0].y, p[0].width), (250, 37, 87));
        assert_eq!((p[1].x, p[1].y, p[1].width), (250, 70, 99));
    }

    #[test]
    fn narrow_windows_hide_or_compact_the_panels() {
        let effects = [EffectInstance::new("levitation", -1, 0)];
        assert!(layout(281, &effects).is_empty());
        assert_eq!(layout(282, &effects)[0].width, 32);
        assert_eq!(layout(369, &effects)[0].width, 32);
        assert_eq!(layout(370, &effects)[0].width, 99);
        assert!(layout(480, &[]).is_empty());
    }

    #[test]
    fn crowded_effects_overlap_and_preserve_ambient_order() {
        let mut effects: Vec<_> = (0..7)
            .map(|i| EffectInstance::new("speed", (i + 1) * 100, 0))
            .collect();
        effects[0].ambient = true;
        let p = layout(480, &effects);
        assert_eq!(p[0].icon.duration, 200);
        assert!(p.last().unwrap().icon.ambient);
        assert_eq!(
            p.iter().map(|p| p.y).collect::<Vec<_>>(),
            [37, 59, 81, 103, 125, 147, 169]
        );
    }

    #[test]
    fn creative_origin_recipe_book_shift_and_tick_rate() {
        let effects = [EffectInstance::new("speed", 72000, 10)];
        let p = panels(640, [222, 43], 195, &effects, 10.0, &|_| None, &|_| 60);
        assert_eq!((p[0].x, p[0].y), (419, 43));
        assert_eq!(p[0].name, "speed");
        assert_eq!(p[0].duration, "02:00:00");
        let p = panels(480, [149, 37], 176, &effects, 20.0, &|_| None, &|_| 150);
        assert_eq!((p[0].x, p[0].width), (327, 146));
    }
}
