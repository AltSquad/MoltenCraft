//! LevelLoadingScreen: "Loading terrain..." over the chunk status map and
//! the server's load progress while a world opens or a portal is crossed.
//! Rendered with Bedrock Ore UI charcoal panels, inset wells, and green bars.
use crate::{
    hud::{HudAtlas, HudBatch},
    ore_ui,
    text::Text,
};

/// `Minecraft.doWorldLoad`: `max(5, 3) + ChunkLevel.RADIUS_AROUND_FULL_CHUNK + 1`.
pub const STATUS_RADIUS: i32 = 8;
/// `LevelLoadProgressTracker.EXPECTED_PLAYER_CHUNKS`: the 7x7 chunks
/// `PrepareSpawnTask` waits for around the player.
const PLAYER_CHUNKS: usize = 49;
/// `LevelLoadProgressTracker.PREPARE_SERVER_WEIGHT`.
const PREPARE_WEIGHT: usize = 10;

/// `ChunkStatus`, as far as the chunk status map tells them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Empty,
    StructureStarts,
    StructureReferences,
    Biomes,
    Terrain,
    Features,
    InitializeLight,
    Light,
    Spawn,
    Full,
}
impl Status {
    /// `LevelLoadingScreen.COLORS` (RGB).
    pub fn color(self) -> u32 {
        match self {
            Self::Empty => 0x545454,
            Self::StructureStarts => 0x999999,
            Self::StructureReferences => 0x5F6191,
            Self::Biomes => 0x80B252,
            Self::Terrain => 0x303572,
            Self::Features => 0x21C600,
            Self::InitializeLight => 0xCCCCCC,
            Self::Light => 0xFFE0A0,
            Self::Spawn => 0xF26060,
            Self::Full => 0xFFFFFF,
        }
    }
}

/// `LevelLoadingScreen.Reason`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    NetherPortal,
    EndPortal,
    Other,
}

/// `LevelLoadProgressTracker.get` once the server is prepared, with `ready`
/// of the player's 49 chunks loaded (no forced chunks to load first).
pub fn progress(ready: usize) -> f32 {
    let total = PREPARE_WEIGHT + PLAYER_CHUNKS;
    (PREPARE_WEIGHT + ready.min(PLAYER_CHUNKS)) as f32 / total as f32
}

/// `LevelLoadingScreen.tick`: the bar eases a fifth of the way each tick.
pub fn smooth(smoothed: f32, progress: f32) -> f32 {
    smoothed + (progress - smoothed) * 0.2
}

/// `ARGB.opaque` as the batch's RGBA.
fn opaque(rgb: u32) -> u32 {
    0xFF00_0000 | (rgb & 0xFF) << 16 | (rgb & 0xFF00) | (rgb >> 16 & 0xFF)
}

/// `LevelLoadingScreen.extractRenderState` over its background: the text,
/// the progress bar and the chunk map, `status(x, z)` for x and z in
/// `0..=2 * STATUS_RADIUS` from the map's north-west corner.
pub fn draw(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    status: Option<&dyn Fn(i32, i32) -> Option<Status>>,
    progress: Option<f32>,
) {
    let insets = ore_ui::safe_insets_gui(batch.scale);
    let [sx, sy, sw, sh] = insets.content_rect(batch.width, batch.height);
    let cx = (sx + sw * 0.5).floor();
    let cy = (sy + sh * 0.5).floor();

    ore_ui::screen_backdrop(batch, atlas, true);

    let text = Text::translate("multiplayer.downloadingTerrain", &[]);
    let tw = atlas.font.width_text(&text);
    let bar_w = 200.0f32.min((sw - 40.0).max(80.0));
    let panel_w = bar_w.max(tw + 28.0).max(228.0).min((sw - 12.0).max(120.0));
    let diameter = STATUS_RADIUS * 2 + 1;
    let map_size = (diameter * 2) as f32;
    let well_size = map_size + 8.0;

    let has_status = status.is_some();
    let has_progress = progress.is_some();
    let mut inner_h = 12.0; // title line
    if has_status {
        inner_h += well_size + 10.0;
    }
    if has_progress {
        inner_h += 10.0 + 8.0; // progress bar + spacing
    }
    let pad_y = 14.0;
    let panel_h = inner_h + pad_y * 2.0;
    let px = (cx - panel_w * 0.5).floor();
    let py = (cy - panel_h * 0.5).floor();

    ore_ui::panel(batch, atlas, px, py, panel_w, panel_h, true);
    // Crisp top green accent stripe inside the loading card.
    ore_ui::fill_argb(
        batch,
        atlas,
        px + 2.0,
        py + 2.0,
        (panel_w - 4.0).max(0.0),
        2.0,
        ore_ui::ACCENT_GREEN_BRIGHT,
    );

    let mut cur_y = py + pad_y;
    batch.text_styled(
        atlas,
        &text,
        (cx - tw * 0.5).floor(),
        cur_y,
        ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY),
        true,
    );
    cur_y += 14.0;

    if let Some(status) = status {
        let well_x = (cx - well_size * 0.5).floor();
        ore_ui::inset_well(batch, atlas, well_x, cur_y, well_size, well_size);
        let start_x = well_x + 4.0;
        let start_y = cur_y + 4.0;
        for x in 0..diameter {
            for z in 0..diameter {
                let color = opaque(status(x, z).map_or(0, Status::color));
                batch.fill(
                    atlas,
                    start_x + (x * 2) as f32,
                    start_y + (z * 2) as f32,
                    2.0,
                    2.0,
                    color,
                );
            }
        }
        cur_y += well_size + 10.0;
    }

    if let Some(progress) = progress {
        let bx = (cx - bar_w * 0.5).floor();
        ore_ui::progress_bar(batch, atlas, bx, cur_y, bar_w, 10.0, progress);
    }
}

/// The startup loading screen: the stage's line and an Ore UI green progress
/// bar framed inside a centred charcoal panel.
pub fn draw_progress(batch: &mut HudBatch, atlas: &HudAtlas, line: &str, progress: f32) {
    let insets = ore_ui::safe_insets_gui(batch.scale);
    let [sx, sy, sw, sh] = insets.content_rect(batch.width, batch.height);
    let cx = (sx + sw * 0.5).floor();
    let cy = (sy + sh * 0.5).floor();

    ore_ui::screen_backdrop(batch, atlas, false);

    let bar_w = 216.0f32.min((sw - 40.0).max(80.0));
    let title_text = "MoltenCraft";
    let title_w = HudBatch::text_width(atlas, title_text);
    let text = Text::literal(line);
    let line_w = atlas.font.width_text(&text);
    let panel_w = (bar_w + 28.0)
        .max(title_w + 32.0)
        .max(line_w + 28.0)
        .min((sw - 12.0).max(120.0));
    let panel_h = 74.0;
    let px = (cx - panel_w * 0.5).floor();
    let py = (cy - panel_h * 0.5).floor();

    ore_ui::panel(batch, atlas, px, py, panel_w, panel_h, true);
    ore_ui::fill_argb(
        batch,
        atlas,
        px + 2.0,
        py + 2.0,
        (panel_w - 4.0).max(0.0),
        2.0,
        ore_ui::ACCENT_GREEN_BRIGHT,
    );

    batch.text(
        atlas,
        title_text,
        (cx - title_w * 0.5).floor(),
        py + 12.0,
        ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY),
        true,
    );
    let pct = format!("{}%", (progress.clamp(0.0, 1.0) * 100.0).round() as i32);
    let pct_w = HudBatch::text_width(atlas, &pct);
    batch.text_styled(
        atlas,
        &text,
        (px + 14.0).floor(),
        py + 30.0,
        ore_ui::argb_to_abgr(ore_ui::TEXT_SECONDARY),
        true,
    );
    batch.text(
        atlas,
        &pct,
        (px + panel_w - 14.0 - pct_w).floor(),
        py + 30.0,
        ore_ui::argb_to_abgr(ore_ui::ACCENT_GREEN_BRIGHT),
        true,
    );
    ore_ui::progress_bar(
        batch,
        atlas,
        (cx - bar_w * 0.5).floor(),
        py + 46.0,
        bar_w,
        12.0,
        progress,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_weighs_the_prepared_server_and_the_player_chunks() {
        assert_eq!(progress(0), 10.0 / 59.0);
        assert_eq!(progress(49), 1.0);
        assert_eq!(progress(100), 1.0);
        let eased = smooth(0.0, 1.0);
        assert_eq!(eased, 0.2);
        assert!((smooth(eased, 1.0) - 0.36).abs() < 1e-6);
    }

    #[test]
    fn colours_are_opaque_rgba() {
        assert_eq!(opaque(Status::Full.color()), u32::MAX);
        assert_eq!(opaque(0), 0xFF00_0000);
        assert_eq!(opaque(0x00FF00), crate::hud::rgba(0, 255, 0, 255));
        assert_eq!(
            opaque(Status::Biomes.color()),
            crate::hud::rgba(0x80, 0xB2, 0x52, 255)
        );
    }
}
