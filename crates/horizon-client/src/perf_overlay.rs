//! The performance overlay (Horizon's Overlay setting): frames per second,
//! frame, CPU and GPU times, and a graph of recent frame times.
use crate::{
    graphics::Overlay,
    hud::{HudAtlas, HudBatch, rgba},
    text::Text,
};
use std::collections::VecDeque;

const HISTORY: usize = 160;

#[derive(Default)]
pub struct FrameGraph {
    /// Frame, CPU and GPU milliseconds of recent frames, oldest first.
    frames: VecDeque<(f32, f32, f32)>,
}
impl FrameGraph {
    pub fn record(&mut self, frame_ms: f32, cpu_ms: f32, gpu_ms: Option<f32>) {
        let gpu = gpu_ms.unwrap_or_else(|| self.frames.back().map_or(0.0, |f| f.2));
        if self.frames.len() == HISTORY {
            self.frames.pop_front();
        }
        self.frames.push_back((frame_ms, cpu_ms, gpu));
    }
    pub fn draw(&self, mode: Overlay, batch: &mut HudBatch, atlas: &HudAtlas) {
        if mode == Overlay::Off || self.frames.is_empty() {
            return;
        }
        crate::hud_layout::sync_gui_scale(batch.scale);
        let insets = crate::ore_ui::safe_insets_gui(batch.scale);
        let n = self.frames.len() as f32;
        let avg = |f: fn(&(f32, f32, f32)) -> f32| self.frames.iter().map(f).sum::<f32>() / n;
        let (frame, cpu, gpu) = (avg(|f| f.0), avg(|f| f.1), avg(|f| f.2));
        let worst = self.frames.iter().map(|f| f.0).fold(0.0f32, f32::max);
        let lines = [
            format!("{:.0} fps", 1000.0 / frame.max(0.001)),
            format!("frame {frame:.1} ms  max {worst:.1}"),
            format!("cpu {cpu:.1}  gpu {gpu:.1} ms"),
        ];
        let width = 124.0f32.max(
            lines
                .iter()
                .map(|l| atlas.font.width(l))
                .fold(0.0, f32::max)
                + 12.0,
        );
        let x = batch.width - insets.right - width - 4.0;
        let y = insets.top + 4.0;
        let graph = if mode == Overlay::Graph { 44.0 } else { 0.0 };
        let height = 8.0 + lines.len() as f32 * 10.0 + graph;
        crate::ore_ui::fill_argb(
            batch,
            atlas,
            x,
            y,
            width,
            height,
            crate::ore_ui::BG_SCREEN_DIM,
        );
        crate::ore_ui::border_2px(
            batch,
            atlas,
            x,
            y,
            width,
            height,
            crate::ore_ui::BORDER_OUTER,
        );
        crate::ore_ui::fill_argb(
            batch,
            atlas,
            x + 2.0,
            y + 2.0,
            (width - 4.0).max(0.0),
            1.0,
            crate::ore_ui::ACCENT_GREEN_BRIGHT,
        );
        for (i, line) in lines.iter().enumerate() {
            let color = if i == 0 {
                crate::ore_ui::argb_to_abgr(crate::ore_ui::TEXT_PRIMARY)
            } else {
                crate::ore_ui::argb_to_abgr(crate::ore_ui::TEXT_SECONDARY)
            };
            batch.text_styled(
                atlas,
                &Text::literal(line.clone()),
                x + 6.0,
                y + 5.0 + i as f32 * 10.0,
                color,
                true,
            );
        }
        if mode != Overlay::Graph {
            return;
        }
        // Bars of frame time on a 0..33 ms scale; lines at 60 and 30 fps.
        let (gx, gw) = (x + 5.0, width - 10.0);
        let (gy, gh) = (y + 5.0 + lines.len() as f32 * 10.0 + 3.0, 36.0);
        crate::ore_ui::fill_argb(
            batch,
            atlas,
            gx - 1.0,
            gy - 1.0,
            gw + 2.0,
            gh + 2.0,
            crate::ore_ui::BG_PANEL_DARK,
        );
        crate::ore_ui::border_1px(
            batch,
            atlas,
            gx - 1.0,
            gy - 1.0,
            gw + 2.0,
            gh + 2.0,
            crate::ore_ui::BORDER_OUTER,
        );
        let scale = gh / 33.3;
        let bar = gw / HISTORY as f32;
        for (i, &(ms, cpu, _)) in self.frames.iter().enumerate() {
            let bar_h = (ms * scale).min(gh);
            let bx = gx + i as f32 * bar;
            let color = if ms > 33.3 {
                crate::ore_ui::argb_to_abgr(crate::ore_ui::TEXT_DANGER)
            } else if ms > 16.7 {
                crate::ore_ui::argb_to_abgr(crate::ore_ui::TEXT_WARNING)
            } else {
                crate::ore_ui::argb_to_abgr(crate::ore_ui::ACCENT_GREEN_BRIGHT)
            };
            batch.fill(atlas, bx, gy + gh - bar_h, bar.max(1.0), bar_h, color);
            let cpu_height = (cpu * scale).min(bar_h);
            batch.fill(
                atlas,
                bx,
                gy + gh - cpu_height,
                bar.max(1.0),
                cpu_height,
                rgba(80, 140, 230, 200),
            );
        }
        for target in [16.7, 33.3] {
            let ly = gy + gh - target * scale;
            batch.fill(
                atlas,
                gx,
                ly,
                gw,
                1.0,
                rgba(255, 255, 255, 90),
            );
        }
    }
}
