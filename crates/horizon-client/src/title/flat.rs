//! CreateFlatWorldScreen and PresetFlatWorldScreen: the Superflat layer list,
//! the preset chooser and the settings they hand back to Create New World.
use super::{Button, Title};
use crate::{
    hud::{HudAtlas, HudBatch, rgba},
    lang,
    ore_ui::{self, ButtonVariant},
    text::{Text, format_translation},
    ui,
};
use horizon_world::nbt::Tag;
use serde_json::Value;
use std::{collections::BTreeSet, path::Path};

/// DimensionType.Y_SIZE: the most blocks a flat generator takes.
const Y_SIZE: i32 = 4064;
/// The list's row width (ObjectSelectionList.getRowWidth).
const ROW_WIDTH: f32 = 220.0;
/// The header row above the layers.
const HEADER: f32 = 14.0;
/// A layer or preset row.
const LAYER_ROW: f32 = 20.0;
const PRESET_ROW: f32 = 24.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlatLayer {
    /// A block id such as `minecraft:dirt`.
    pub block: String,
    /// How many blocks tall this layer is (0..=4064).
    pub height: i32,
}

/// FlatLevelGeneratorSettings: the layers (bottom to top), the biome and the
/// decorations CreateFlatWorldScreen edits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlatSettings {
    pub biome: String,
    pub features: bool,
    pub lakes: bool,
    pub layers: Vec<FlatLayer>,
    pub structure_overrides: Vec<String>,
}
impl Default for FlatSettings {
    fn default() -> Self {
        // worldgen/world_preset/flat.json's overworld.
        Self {
            biome: "minecraft:plains".into(),
            features: false,
            lakes: false,
            layers: vec![
                FlatLayer {
                    block: "minecraft:bedrock".into(),
                    height: 1,
                },
                FlatLayer {
                    block: "minecraft:dirt".into(),
                    height: 2,
                },
                FlatLayer {
                    block: "minecraft:grass_block".into(),
                    height: 1,
                },
            ],
            structure_overrides: vec!["minecraft:strongholds".into(), "minecraft:villages".into()],
        }
    }
}
impl FlatSettings {
    /// A saved world's flat generator settings, for Re-Create.
    pub fn from_world(dir: &Path) -> Option<Self> {
        let settings = crate::save::world_gen_settings(dir)?;
        let generator = settings
            .get("dimensions")?
            .get("minecraft:overworld")?
            .get("generator")?;
        if crate::save::text(generator.get("type"))?.trim_start_matches("minecraft:") != "flat" {
            return None;
        }
        Self::from_tag(generator.get("settings")?)
    }
    pub fn from_tag(tag: &Tag) -> Option<Self> {
        let Some(Tag::List(list)) = tag.get("layers") else {
            return None;
        };
        let layers: Vec<FlatLayer> = list
            .iter()
            .filter_map(|layer| {
                Some(FlatLayer {
                    block: crate::save::text(layer.get("block"))?,
                    height: crate::save::number(layer.get("height"))?.clamp(0, Y_SIZE as i64)
                        as i32,
                })
            })
            .collect();
        // `layers: []` is a valid void flat world; a list whose entries all
        // fail to parse is not.
        if layers.is_empty() && !list.is_empty() {
            return None;
        }
        let flag = |key: &str, default: bool| {
            crate::save::number(tag.get(key)).map_or(default, |value| value != 0)
        };
        let structure_overrides = match tag.get("structure_overrides") {
            Some(Tag::String(text)) => vec![text.to_string_lossy()],
            Some(Tag::List(list)) => list
                .iter()
                .filter_map(|value| crate::save::text(Some(value)))
                .collect(),
            _ => Vec::new(),
        };
        Some(Self {
            biome: crate::save::text(tag.get("biome")).unwrap_or_else(|| "minecraft:plains".into()),
            features: flag("features", false),
            lakes: flag("lakes", false),
            layers,
            structure_overrides,
        })
    }
    /// FlatLevelGeneratorSettings.CODEC, as world_gen_settings stores it.
    pub fn to_tag(&self) -> Tag {
        let string = |text: &str| Tag::String(text.into());
        Tag::compound([
            ("biome", string(&self.biome)),
            ("features", Tag::Byte(i8::from(self.features))),
            ("lakes", Tag::Byte(i8::from(self.lakes))),
            (
                "layers",
                Tag::List(
                    self.layers
                        .iter()
                        .map(|layer| {
                            Tag::compound([
                                ("block", string(&layer.block)),
                                ("height", Tag::Int(layer.height)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "structure_overrides",
                Tag::List(
                    self.structure_overrides
                        .iter()
                        .map(|id| string(id))
                        .collect(),
                ),
            ),
        ])
    }
    /// `CreateFlatWorldScreen.save`: the text the preset screen shows.
    pub fn to_share(&self) -> String {
        let layers = self
            .layers
            .iter()
            .map(|layer| {
                if layer.height == 1 {
                    layer.block.clone()
                } else {
                    format!("{}*{}", layer.height, layer.block)
                }
            })
            .collect::<Vec<_>>()
            .join(",");
        format!("{layers};{}", self.biome)
    }
    /// `PresetFlatWorldScreen.fromString`: `layers;biome`, keeping the
    /// decorations the screen was opened with. `None` for a malformed list,
    /// as vanilla falls back to the preset's own settings.
    pub fn parse(
        text: &str,
        blocks: &BTreeSet<String>,
        biomes: &BTreeSet<String>,
        base: &Self,
    ) -> Option<Self> {
        let (layer_text, biome_text) = text.split_once(';').unwrap_or((text, ""));
        let mut layers = Vec::new();
        let mut total = 0;
        for part in layer_text.split(',') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            let (height, block) = match part.split_once('*') {
                Some((height, block)) => (height.trim().parse::<i32>().ok()?, block.trim()),
                None => (1, part),
            };
            let block = namespaced(block);
            if !blocks.is_empty() && !blocks.contains(&block) {
                return None;
            }
            let height = height.max(0).min(Y_SIZE - total);
            if height == 0 {
                continue;
            }
            total += height;
            layers.push(FlatLayer { block, height });
        }
        if layers.is_empty() {
            return None;
        }
        let mut biome = namespaced(biome_text.trim());
        if biome == "minecraft:" || biome.is_empty() {
            biome = "minecraft:plains".into();
        }
        if !biomes.is_empty() && !biomes.contains(&biome) {
            biome = "minecraft:plains".into();
        }
        Some(Self {
            biome,
            layers,
            ..base.clone()
        })
    }
}
/// `Identifier.parse`: bare names get the default namespace.
fn namespaced(id: &str) -> String {
    if id.is_empty() || id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Page {
    Layers,
    Presets,
}

#[derive(Clone, Debug)]
pub struct State {
    pub(super) page: Page,
    pub(super) settings: FlatSettings,
    /// The preset screen's share box (`createWorld.customize.presets.share`).
    pub(super) share: String,
    pub(super) share_focused: bool,
    /// The selected layer, in the list's top-first order.
    pub(super) selected: Option<usize>,
    pub(super) scroll: ui::Scroll,
    preset_selected: Option<usize>,
    preset_scroll: ui::Scroll,
    presets: Vec<Preset>,
    blocks: BTreeSet<String>,
    biomes: BTreeSet<String>,
}
#[derive(Clone, Debug)]
struct Preset {
    id: String,
    display: String,
    settings: FlatSettings,
}
impl State {
    /// The layers the editor holds, for the control socket's state.
    pub fn settings(&self) -> &FlatSettings {
        &self.settings
    }
    pub(super) fn new(root: &Path, current: Option<FlatSettings>) -> Self {
        let settings = current.unwrap_or_default();
        let (presets, blocks, biomes) = load(root);
        Self {
            page: Page::Layers,
            share: settings.to_share(),
            settings,
            share_focused: false,
            selected: None,
            scroll: ui::Scroll::default(),
            preset_selected: None,
            preset_scroll: ui::Scroll::default(),
            presets,
            blocks,
            biomes,
        }
    }
    pub(super) fn open_presets(&mut self) {
        self.page = Page::Presets;
        self.preset_selected = None;
        self.preset_scroll = ui::Scroll::default();
        self.share = self.settings.to_share();
        self.share_focused = false;
    }
    pub(super) fn back_to_layers(&mut self) {
        self.page = Page::Layers;
        self.share_focused = false;
    }
    pub(super) fn remove_selected(&mut self) {
        let Some(row) = self.selected else {
            return;
        };
        let index = self.settings.layers.len().wrapping_sub(1 + row);
        if index < self.settings.layers.len() {
            self.settings.layers.remove(index);
        }
        self.selected = None;
    }
    /// PresetFlatWorldScreen's Select: parse the share text into the settings
    /// the Create New World screen keeps.
    pub(super) fn apply_share(&mut self) {
        // PresetFlatWorldScreen keeps the selected preset's decorations while
        // the share text supplies its layers and biome.
        let base = self
            .preset_selected
            .and_then(|index| self.presets.get(index))
            .map(|preset| preset.settings.clone())
            .unwrap_or_else(|| self.settings.clone());
        // A malformed list falls back to FlatLevelGeneratorSettings.getDefault.
        let settings =
            FlatSettings::parse(&self.share, &self.blocks, &self.biomes, &base).unwrap_or_default();
        self.settings = settings;
        self.share = self.settings.to_share();
        self.page = Page::Layers;
        self.share_focused = false;
        self.selected = None;
    }
    fn select_preset(&mut self, index: usize) {
        let Some(preset) = self.presets.get(index) else {
            return;
        };
        self.preset_selected = Some(index);
        self.share = preset.settings.to_share();
        self.share_focused = false;
    }
    fn selecting(&self) -> Option<usize> {
        self.preset_selected
    }
}

/// `<root>/data/<namespace>/worldgen/flat_level_generator_preset/<path>.json`,
/// in the order of the `visible` tag, plus the block and biome ids the share
/// text is checked against.
fn load(root: &Path) -> (Vec<Preset>, BTreeSet<String>, BTreeSet<String>) {
    let mut presets = Vec::new();
    let tag_path =
        root.join("data/minecraft/tags/worldgen/flat_level_generator_preset/visible.json");
    if let Ok(text) = std::fs::read_to_string(tag_path)
        && let Ok(Value::Object(tag)) = serde_json::from_str(&text)
        && let Some(Value::Array(ids)) = tag.get("values")
    {
        for id in ids.iter().filter_map(Value::as_str) {
            let Some((namespace, path)) = id.split_once(':') else {
                continue;
            };
            let path = root.join(format!(
                "data/{namespace}/worldgen/flat_level_generator_preset/{path}.json"
            ));
            let Ok(text) = std::fs::read_to_string(path) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            let Some(settings) = preset_settings(&value) else {
                continue;
            };
            presets.push(Preset {
                id: id.to_owned(),
                display: value["display"]
                    .as_str()
                    .unwrap_or("minecraft:grass_block")
                    .to_owned(),
                settings,
            });
        }
    }
    let blocks = registry_ids(root, "minecraft:block");
    let biomes = json_keys(&root.join("worldgen/biomes.json"));
    (presets, blocks, biomes)
}
fn preset_settings(value: &Value) -> Option<FlatSettings> {
    let settings = value.get("settings")?;
    let layers = settings
        .get("layers")?
        .as_array()?
        .iter()
        .filter_map(|layer| {
            Some(FlatLayer {
                block: layer.get("block")?.as_str()?.to_owned(),
                height: layer.get("height")?.as_i64()? as i32,
            })
        })
        .collect::<Vec<_>>();
    if layers.is_empty() {
        return None;
    }
    let structure_overrides = match settings.get("structure_overrides") {
        Some(Value::String(id)) => vec![id.clone()],
        Some(Value::Array(ids)) => ids
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    };
    Some(FlatSettings {
        biome: settings
            .get("biome")
            .and_then(Value::as_str)
            .unwrap_or("minecraft:plains")
            .to_owned(),
        features: settings
            .get("features")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        lakes: settings
            .get("lakes")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        layers,
        structure_overrides,
    })
}
/// The ids of a registry in the prepared `registries.json`.
fn registry_ids(root: &Path, registry: &str) -> BTreeSet<String> {
    let Ok(text) = std::fs::read_to_string(root.join("registries.json")) else {
        return BTreeSet::new();
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return BTreeSet::new();
    };
    value
        .get(registry)
        .and_then(|registry| registry.get("entries"))
        .and_then(Value::as_object)
        .map(|entries| entries.keys().cloned().collect())
        .unwrap_or_default()
}
fn json_keys(path: &Path) -> BTreeSet<String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return BTreeSet::new();
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return BTreeSet::new();
    };
    value
        .as_object()
        .map(|entries| entries.keys().cloned().collect())
        .unwrap_or_default()
}

const ORE_HEADER_H: f32 = 26.0;
const ORE_FOOTER_H: f32 = 60.0;
const ORE_LAYER_ROW: f32 = 26.0;
const ORE_PRESET_ROW: f32 = 28.0;

fn ore_row_width(state: &State, w: f32) -> f32 {
    let insets = ore_ui::safe_insets_gui(super::last_gui_scale());
    let sw = (w - insets.left - insets.right).max(160.0);
    let _ = state;
    (sw - 36.0).min(300.0).max(160.0)
}

fn ore_share_lift(state: &State, h: f32) -> f32 {
    if !ore_ui::mobile_ui_active() || !state.share_focused || state.page != Page::Presets {
        return 0.0;
    }
    let insets = ore_ui::safe_insets_gui(super::last_gui_scale());
    let field_bottom = insets.top + ORE_HEADER_H + 16.0 + 22.0;
    ore_ui::ime_lift_y(field_bottom, h, super::last_gui_scale())
}

/// CreateFlatWorldScreen's list and the preset screen's list.
fn list_area(state: &State, size: (f32, f32)) -> (f32, f32, f32, f32) {
    let (w, h) = (size.0.ceil(), size.1.ceil());
    if ore_ui::mobile_ui_active() {
        let insets = ore_ui::safe_insets_gui(super::last_gui_scale());
        let rw = ore_row_width(state, w);
        let (top, bottom, rows) = match state.page {
            Page::Layers => (
                insets.top + ORE_HEADER_H + 6.0,
                h - insets.bottom - ORE_FOOTER_H - 4.0,
                HEADER + state.settings.layers.len() as f32 * ORE_LAYER_ROW + 8.0,
            ),
            Page::Presets => (
                insets.top + ORE_HEADER_H + 54.0,
                h - insets.bottom - 36.0,
                state.presets.len() as f32 * ORE_PRESET_ROW + 8.0,
            ),
        };
        let left = (insets.left + ((w - insets.left - insets.right - rw) * 0.5)).floor();
        return (top, bottom.max(top + 20.0), left, rows);
    }
    let (top, bottom) = match state.page {
        Page::Layers => (43.0, h - 60.0),
        Page::Presets => (80.0, h - 37.0),
    };
    let left = ((w - ROW_WIDTH) * 0.5).floor();
    let rows = match state.page {
        Page::Layers => HEADER + state.settings.layers.len() as f32 * LAYER_ROW + 4.0,
        Page::Presets => state.presets.len() as f32 * PRESET_ROW + 4.0,
    };
    (top, bottom, left, rows)
}

pub(super) fn buttons(w: f32, h: f32, state: &State) -> Vec<Button> {
    if ore_ui::mobile_ui_active() {
        let insets = ore_ui::safe_insets_gui(super::last_gui_scale());
        let [sx, _sy, sw, _sh] = insets.content_rect(w, h);
        let fw = 308.0f32.min(sw - 16.0);
        let x = (sx + (sw - fw) * 0.5).floor();
        let half = ((fw - 8.0) * 0.5).floor();
        let b_ore = |bx: f32, by: f32, bw: f32, key: &str, fallback: &str, enabled: bool, id: u8, variant: ButtonVariant| Button {
            x: bx,
            y: by,
            w: bw,
            h: 24.0,
            label: lang::get_or(key, fallback),
            enabled,
            id,
            icon: None,
            variant,
            toggle: None,
        };
        return match state.page {
            Page::Layers => {
                let fy = h - insets.bottom - ORE_FOOTER_H;
                vec![
                    b_ore(x, fy + 4.0, half, "createWorld.customize.flat.removeLayer", "Remove Layer", state.selected.is_some(), 70, ButtonVariant::Danger),
                    b_ore(x + half + 8.0, fy + 4.0, fw - half - 8.0, "createWorld.customize.presets", "Presets", true, 71, ButtonVariant::Secondary),
                    b_ore(x, fy + 32.0, half, "gui.done", "Done", true, 72, ButtonVariant::Primary),
                    b_ore(x + half + 8.0, fy + 32.0, fw - half - 8.0, "gui.cancel", "Cancel", true, 73, ButtonVariant::Secondary),
                ]
            }
            Page::Presets => {
                let fy = h - insets.bottom - 29.0;
                vec![
                    b_ore(x, fy, half, "createWorld.customize.presets.select", "Select", state.selecting().is_some() || state.share.len() > 1, 74, ButtonVariant::Primary),
                    b_ore(x + half + 8.0, fy, fw - half - 8.0, "gui.cancel", "Cancel", true, 75, ButtonVariant::Secondary),
                ]
            }
        };
    }
    let b = |x: f32, y: f32, w: f32, key: &str, fallback: &str, enabled: bool, id: u8| Button {
        x,
        y,
        w,
        h: 20.0,
        label: lang::get_or(key, fallback),
        enabled,
        id,
        icon: None,
        variant: ButtonVariant::Secondary,
        toggle: None,
    };
    match state.page {
        Page::Layers => {
            let x = ((w - 308.0) * 0.5).trunc();
            vec![
                b(
                    x,
                    h - 52.0,
                    150.0,
                    "createWorld.customize.flat.removeLayer",
                    "Remove Layer",
                    state.selected.is_some(),
                    70,
                ),
                b(
                    x + 158.0,
                    h - 52.0,
                    150.0,
                    "createWorld.customize.presets",
                    "Presets",
                    true,
                    71,
                ),
                b(x, h - 28.0, 150.0, "gui.done", "Done", true, 72),
                b(x + 158.0, h - 28.0, 150.0, "gui.cancel", "Cancel", true, 73),
            ]
        }
        Page::Presets => vec![
            b(
                w / 2.0 - 155.0,
                h - 28.0,
                150.0,
                "createWorld.customize.presets.select",
                "Select",
                state.selecting().is_some() || state.share.len() > 1,
                74,
            ),
            b(
                w / 2.0 + 5.0,
                h - 28.0,
                150.0,
                "gui.cancel",
                "Cancel",
                true,
                75,
            ),
        ],
    }
}

/// The layer under the pointer (top-first), and whether the pointer is on the
/// list at all.
fn layer_row(state: &State, cursor: (f32, f32), size: (f32, f32)) -> Option<usize> {
    let (top, bottom, left, _) = list_area(state, size);
    let rw = if ore_ui::mobile_ui_active() {
        ore_row_width(state, size.0.ceil())
    } else {
        ROW_WIDTH
    };
    let row_h = if ore_ui::mobile_ui_active() {
        ORE_LAYER_ROW
    } else {
        LAYER_ROW
    };
    if cursor.1 < top || cursor.1 >= bottom || cursor.0 < left || cursor.0 >= left + rw {
        return None;
    }
    let y = cursor.1 - top - 2.0 + state.scroll.amount;
    if y < HEADER {
        return None;
    }
    let row = ((y - HEADER) / row_h).floor() as usize;
    (row < state.settings.layers.len()).then_some(row)
}
fn preset_row(state: &State, cursor: (f32, f32), size: (f32, f32)) -> Option<usize> {
    let (top, bottom, left, _) = list_area(state, size);
    let rw = if ore_ui::mobile_ui_active() {
        ore_row_width(state, size.0.ceil())
    } else {
        ROW_WIDTH
    };
    let row_h = if ore_ui::mobile_ui_active() {
        ORE_PRESET_ROW
    } else {
        PRESET_ROW
    };
    if cursor.1 < top || cursor.1 >= bottom || cursor.0 < left || cursor.0 >= left + rw {
        return None;
    }
    let row = ((cursor.1 - top - 2.0 + state.preset_scroll.amount) / row_h).floor() as usize;
    (row < state.presets.len()).then_some(row)
}

/// A press on the list, the share box or its scrollbar.
pub(super) fn click(state: &mut State, cursor: (f32, f32), size: (f32, f32)) {
    let (top, bottom, left, content) = list_area(state, size);
    let rw = if ore_ui::mobile_ui_active() {
        ore_row_width(state, size.0.ceil())
    } else {
        ROW_WIDTH
    };
    let bar = left + rw + 6.0;
    match state.page {
        Page::Layers => {
            if state.scroll.press(cursor, bar, top, bottom, content) {
                return;
            }
            state.selected = layer_row(state, cursor, size);
        }
        Page::Presets => {
            let field = share_field(state, size);
            state.share_focused = ui::hovered(cursor, field[0], field[1], field[2], field[3]);
            if state.preset_scroll.press(cursor, bar, top, bottom, content) {
                return;
            }
            if let Some(row) = preset_row(state, cursor, size) {
                state.select_preset(row);
            }
        }
    }
}
fn share_field(state: &State, size: (f32, f32)) -> [f32; 4] {
    if ore_ui::mobile_ui_active() {
        let insets = ore_ui::safe_insets_gui(super::last_gui_scale());
        let rw = ore_row_width(state, size.0.ceil());
        let x = (insets.left + ((size.0.ceil() - insets.left - insets.right - rw) * 0.5)).floor();
        let lift = ore_share_lift(state, size.1.ceil());
        let y = (insets.top + ORE_HEADER_H + 16.0 - lift).max(insets.top + 4.0);
        return [x, y, rw, 22.0];
    }
    [50.0, 40.0, (size.0.ceil() - 100.0).max(1.0), 20.0]
}

pub(super) fn wheel(state: &mut State, delta: f32, cursor: (f32, f32), size: (f32, f32)) {
    let (top, bottom, _, content) = list_area(state, size);
    if cursor.1 < top || cursor.1 >= bottom {
        return;
    }
    match state.page {
        Page::Layers => state.scroll.wheel(delta, LAYER_ROW, top, bottom, content),
        Page::Presets => state
            .preset_scroll
            .wheel(delta, PRESET_ROW, top, bottom, content),
    }
}
pub(super) fn drag(state: &mut State, cursor: (f32, f32), size: (f32, f32)) {
    let (top, bottom, _, content) = list_area(state, size);
    match state.page {
        Page::Layers => state.scroll.drag(cursor.1, top, bottom, content),
        Page::Presets => state.preset_scroll.drag(cursor.1, top, bottom, content),
    }
}
pub(super) fn release(state: &mut State) {
    state.scroll.release();
    state.preset_scroll.release();
}

pub(super) fn draw(
    title: &Title,
    atlas: &HudAtlas,
    batch: &mut HudBatch,
    cursor: (f32, f32),
    state: &State,
) {
    let (w, h) = (batch.width.ceil(), batch.height.ceil());
    if ore_ui::mobile_ui_active() {
        ore_ui::screen_backdrop(batch, atlas, false);
    } else {
        ui::menu_background(batch, atlas, 0.0, 0.0, w, h, false);
    }
    match state.page {
        Page::Layers => draw_layers(title, atlas, batch, cursor, state, (w, h)),
        Page::Presets => draw_presets(title, atlas, batch, cursor, state, (w, h)),
    }
}

fn draw_layers(
    _title: &Title,
    atlas: &HudAtlas,
    batch: &mut HudBatch,
    cursor: (f32, f32),
    state: &State,
    (w, h): (f32, f32),
) {
    let mobile = ore_ui::mobile_ui_active();
    let (top, bottom, left, content) = list_area(state, (w, h));
    let rw = if mobile { ore_row_width(state, w) } else { ROW_WIDTH };
    let row_h = if mobile { ORE_LAYER_ROW } else { LAYER_ROW };
    if mobile {
        let insets = ore_ui::safe_insets_gui(batch.scale);
        ore_ui::header_bar(
            batch,
            atlas,
            insets.left,
            insets.top,
            (w - insets.left - insets.right).max(120.0),
            ORE_HEADER_H,
            &lang::get_or("createWorld.customize.flat.title", "Superflat Customization"),
            true,
        );
        ore_ui::inset_well(batch, atlas, left - 4.0, top - 2.0, rw + 16.0, (bottom - top + 4.0).max(20.0));
        let fy = h - insets.bottom - ORE_FOOTER_H;
        ore_ui::fill_argb(batch, atlas, 0.0, fy, w, ORE_FOOTER_H + insets.bottom, ore_ui::BG_HEADER);
        ore_ui::fill_argb(batch, atlas, 0.0, fy, w, 2.0, ore_ui::BORDER_OUTER);
    } else {
        super::centered(
            atlas,
            batch,
            &lang::get_or(
                "createWorld.customize.flat.title",
                "Superflat Customization",
            ),
            8.0,
            u32::MAX,
        );
        ui::list_background(batch, atlas, top, bottom, false);
        crate::ui::separators(batch, atlas, top, bottom, false);
    }
    let first = batch.vertices.len();
    let right = left + rw;
    batch.text_styled(
        atlas,
        &Text::translate("createWorld.customize.flat.tile", &[]).underlined(),
        left + 2.0,
        top + 3.0,
        u32::MAX,
        true,
    );
    let height_header = Text::translate("createWorld.customize.flat.height", &[]).underlined();
    let hw = HudBatch::text_width(atlas, &height_header.plain());
    batch.text_styled(
        atlas,
        &height_header,
        right - hw - 2.0,
        top + 3.0,
        u32::MAX,
        true,
    );
    let offset = state.scroll.amount.trunc();
    let selected = state.selected;
    for (row, layer) in state.settings.layers.iter().rev().enumerate() {
        let y = top + 2.0 + HEADER + row as f32 * row_h - offset;
        let target = [left, y, rw, row_h - if mobile { 2.0 } else { 0.0 }];
        let hovered = ui::hovered(cursor, target[0], target[1], target[2], target[3]);
        if mobile {
            ore_ui::card(batch, atlas, target[0], target[1], target[2], target[3], selected == Some(row), hovered);
        } else if selected == Some(row) {
            batch.fill(
                atlas,
                left - 2.0,
                y - 1.0,
                ROW_WIDTH + 4.0,
                LAYER_ROW,
                rgba(255, 255, 255, 70),
            );
        } else if hovered {
            batch.fill(
                atlas,
                left - 2.0,
                y - 1.0,
                ROW_WIDTH + 4.0,
                LAYER_ROW,
                rgba(255, 255, 255, 25),
            );
        }
        let icon_y = y + ((target[3] - 18.0) * 0.5).floor();
        let text_y = y + ((target[3] - 8.0) * 0.5).floor();
        slot(
            atlas,
            batch,
            layer_icon(atlas, &layer.block),
            left + 4.0,
            icon_y,
        );
        batch.text(
            atlas,
            &item_name(&layer.block),
            left + 4.0 + 18.0 + 5.0,
            text_y,
            u32::MAX,
            true,
        );
        let (key, fallback) = if row == 0 {
            ("createWorld.customize.flat.layer.top", "Top - %s")
        } else if row + 1 == state.settings.layers.len() {
            ("createWorld.customize.flat.layer.bottom", "Bottom - %s")
        } else {
            ("createWorld.customize.flat.layer", "%s")
        };
        let label = format_translation(
            &lang::get_or(key, fallback),
            &[Text::literal(layer.height.to_string())],
        )
        .plain();
        let text_width = HudBatch::text_width(atlas, &label);
        batch.text(
            atlas,
            &label,
            right - text_width - 5.0,
            text_y,
            u32::MAX,
            true,
        );
    }
    batch.clip_since(first, 0.0, top, w, bottom);
    if mobile {
        ore_ui::scrollbar(batch, atlas, left + rw + 4.0, top, bottom, content, state.scroll.amount, 5.0);
    } else {
        ui::scrollbar(
            batch,
            atlas,
            left + ROW_WIDTH + 6.0,
            top,
            bottom,
            content,
            state.scroll.amount,
        );
    }
}

fn draw_presets(
    title: &Title,
    atlas: &HudAtlas,
    batch: &mut HudBatch,
    cursor: (f32, f32),
    state: &State,
    (w, h): (f32, f32),
) {
    let mobile = ore_ui::mobile_ui_active();
    let (top, bottom, left, content) = list_area(state, (w, h));
    let rw = if mobile { ore_row_width(state, w) } else { ROW_WIDTH };
    let row_h = if mobile { ORE_PRESET_ROW } else { PRESET_ROW };
    let field = share_field(state, (w, h));
    if mobile {
        let insets = ore_ui::safe_insets_gui(batch.scale);
        ore_ui::header_bar(
            batch,
            atlas,
            insets.left,
            insets.top,
            (w - insets.left - insets.right).max(120.0),
            ORE_HEADER_H,
            &lang::get_or("createWorld.customize.presets.title", "Select a Preset"),
            true,
        );
        batch.text(
            atlas,
            &lang::get_or("createWorld.customize.presets.share", "Preset code:"),
            field[0],
            (field[1] - 10.0).max(insets.top + 2.0),
            ore_ui::argb_to_abgr(ore_ui::TEXT_SECONDARY),
            true,
        );
        title.caret.borrow_mut().draw(
            batch,
            atlas,
            (super::FLAT_SHARE, &state.share, 1230),
            field,
            state.share_focused,
            title.started,
        );
        batch.text(
            atlas,
            &lang::get_or("createWorld.customize.presets.list", "Presets:"),
            left,
            top - 11.0,
            ore_ui::argb_to_abgr(ore_ui::TEXT_SECONDARY),
            true,
        );
        ore_ui::inset_well(batch, atlas, left - 4.0, top - 2.0, rw + 16.0, (bottom - top + 4.0).max(20.0));
        let fy = h - insets.bottom - 34.0;
        ore_ui::fill_argb(batch, atlas, 0.0, fy, w, 34.0 + insets.bottom, ore_ui::BG_HEADER);
        ore_ui::fill_argb(batch, atlas, 0.0, fy, w, 2.0, ore_ui::BORDER_OUTER);
    } else {
        super::centered(
            atlas,
            batch,
            &lang::get_or("createWorld.customize.presets.title", "Select a Preset"),
            8.0,
            u32::MAX,
        );
        batch.text(
            atlas,
            &lang::get_or(
                "createWorld.customize.presets.share",
                "Want to share your preset with someone? Use the box below!",
            ),
            51.0,
            30.0,
            rgba(160, 160, 160, 255),
            true,
        );
        title.caret.borrow_mut().draw(
            batch,
            atlas,
            (super::FLAT_SHARE, &state.share, 1230),
            field,
            state.share_focused,
            title.started,
        );
        batch.text(
            atlas,
            &lang::get_or(
                "createWorld.customize.presets.list",
                "Alternatively, here are some we made earlier!",
            ),
            51.0,
            68.0,
            rgba(160, 160, 160, 255),
            true,
        );
        ui::list_background(batch, atlas, top, bottom, false);
        crate::ui::separators(batch, atlas, top, bottom, false);
    }
    let first = batch.vertices.len();
    let offset = state.preset_scroll.amount.trunc();
    for (row, preset) in state.presets.iter().enumerate() {
        let y = top + 2.0 + row as f32 * row_h - offset;
        let target = [left, y, rw, row_h - if mobile { 2.0 } else { 0.0 }];
        let hovered = ui::hovered(cursor, target[0], target[1], target[2], target[3]);
        if mobile {
            ore_ui::card(batch, atlas, target[0], target[1], target[2], target[3], state.preset_selected == Some(row), hovered);
        } else if state.preset_selected == Some(row) {
            batch.fill(
                atlas,
                left - 2.0,
                y - 1.0,
                ROW_WIDTH + 4.0,
                PRESET_ROW,
                rgba(255, 255, 255, 70),
            );
        } else if hovered {
            batch.fill(
                atlas,
                left - 2.0,
                y - 1.0,
                ROW_WIDTH + 4.0,
                PRESET_ROW,
                rgba(255, 255, 255, 25),
            );
        }
        let icon_y = y + ((target[3] - 18.0) * 0.5).floor();
        let text_y = y + ((target[3] - 8.0) * 0.5).floor();
        slot(
            atlas,
            batch,
            layer_icon(atlas, &preset.display),
            left + 4.0,
            icon_y,
        );
        batch.text(
            atlas,
            &preset_name(&preset.id),
            left + 4.0 + 18.0 + 5.0,
            text_y,
            u32::MAX,
            true,
        );
    }
    batch.clip_since(first, 0.0, top, w, bottom);
    if mobile {
        ore_ui::scrollbar(batch, atlas, left + rw + 4.0, top, bottom, content, state.preset_scroll.amount, 5.0);
    } else {
        ui::scrollbar(
            batch,
            atlas,
            left + ROW_WIDTH + 6.0,
            top,
            bottom,
            content,
            state.preset_scroll.amount,
        );
    }
}

/// The 18x18 slot behind a layer's item icon (`container/slot`).
fn slot(atlas: &HudAtlas, batch: &mut HudBatch, icon: Option<String>, x: f32, y: f32) {
    if let Some(rect) = atlas.sprites.get("gui/sprites/container/slot").copied() {
        batch.rect_uv(x, y, 18.0, 18.0, rect, u32::MAX);
    } else {
        batch.fill(atlas, x, y, 18.0, 18.0, rgba(139, 139, 139, 255));
        batch.fill(atlas, x + 1.0, y + 1.0, 16.0, 16.0, rgba(55, 55, 55, 255));
    }
    if let Some(icon) = icon {
        batch.sprite_scaled(atlas, &icon, x + 1.0, y + 1.0, 16.0, 16.0, u32::MAX);
    }
}
fn layer_icon(atlas: &HudAtlas, id: &str) -> Option<String> {
    let name = id.strip_prefix("minecraft:").unwrap_or(id);
    let candidates: Vec<String> = if name == "water" {
        vec!["item/water_bucket".into()]
    } else if name == "lava" {
        vec!["item/lava_bucket".into()]
    } else {
        vec![
            format!("item/{name}"),
            format!("block/{name}"),
            format!("block/{name}_side"),
            format!("block/{name}_top"),
        ]
    };
    candidates
        .into_iter()
        .find(|sprite| atlas.sprites.contains_key(sprite))
}
fn item_name(id: &str) -> String {
    let name = id.strip_prefix("minecraft:").unwrap_or(id);
    if name == "water" {
        return lang::get_or("item.minecraft.water_bucket", "Water Bucket");
    }
    if name == "lava" {
        return lang::get_or("item.minecraft.lava_bucket", "Lava Bucket");
    }
    for key in [
        format!("block.minecraft.{name}"),
        format!("item.minecraft.{name}"),
    ] {
        if lang::has(&key) {
            return lang::get(&key);
        }
    }
    pretty(name)
}
fn preset_name(id: &str) -> String {
    let key = format!("flat_world_preset.{}", id.replace(':', "."));
    lang::get_or(&key, &pretty(id.strip_prefix("minecraft:").unwrap_or(id)))
}
fn pretty(name: &str) -> String {
    name.split('_')
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect::<String>(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
