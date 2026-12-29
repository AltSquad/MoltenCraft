//! CreateWorldScreen: the Game, World and More tabs under a MenuTabBar, with
//! Create New World and Cancel in a 33-pixel footer.
use super::{Button, Title};
use crate::{
    hud::{HudAtlas, HudBatch},
    ore_ui::{self, ButtonVariant},
    text::Text,
    ui,
};

/// MenuTabBar.HEIGHT: the header above the tab area.
const TAB_BAR: f32 = 24.0;
/// HeaderAndFooterLayout's default footer height.
const FOOTER: f32 = 33.0;
/// Ore UI mobile header/tab/footer heights.
const ORE_HEADER: f32 = 26.0;
const ORE_TAB_BAR: f32 = 24.0;
const ORE_FOOTER: f32 = 34.0;
const ORE_BTN_H: f32 = 24.0;
const TABS: [&str; 3] = [
    "createWorld.tab.game.title",
    "createWorld.tab.world.title",
    "createWorld.tab.more.title",
];
/// Difficulty ids, in the cycle button's order.
pub const DIFFICULTIES: [&str; 4] = ["peaceful", "easy", "normal", "hard"];

/// WorldCreationUiState beyond the name and seed.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldOptions {
    /// The open tab: Game, World or More.
    pub tab: usize,
    /// Survival locked to Hard, one life (`SelectedGameMode.HARDCORE`).
    pub hardcore: bool,
    /// Index in `DIFFICULTIES`.
    pub difficulty: usize,
    /// Allow Cheats as toggled; unset follows the game mode.
    pub commands: Option<bool>,
    /// The Superflat world preset instead of Default.
    pub flat: bool,
    /// CreateFlatWorldScreen's layers and biome, kept with the world type.
    pub flat_settings: Option<super::flat::FlatSettings>,
    pub structures: bool,
    pub bonus_chest: bool,
    /// `getGameRules`: the Game Rules screen's values, saved with the world.
    pub rules: crate::gamerules::GameRules,
}
impl Default for WorldOptions {
    fn default() -> Self {
        Self {
            tab: 0,
            hardcore: false,
            difficulty: 2,
            commands: None,
            flat: false,
            flat_settings: None,
            structures: true,
            bonus_chest: false,
            rules: crate::gamerules::GameRules::default(),
        }
    }
}
impl WorldOptions {
    /// Re-Create: the saved world's choices.
    pub(super) fn of_world(
        level: &crate::save::Level,
        commands: bool,
        dir: &std::path::Path,
    ) -> Self {
        let generation = crate::save::WorldGen::read(dir).unwrap_or_default();
        Self {
            hardcore: level.hardcore,
            difficulty: DIFFICULTIES
                .iter()
                .position(|d| *d == level.difficulty)
                .unwrap_or(2),
            commands: Some(commands),
            flat: generation.flat,
            flat_settings: generation
                .flat
                .then(|| super::flat::FlatSettings::from_world(dir))
                .flatten(),
            structures: generation.structures,
            bonus_chest: generation.bonus_chest,
            rules: crate::gamerules::GameRules::load(dir),
            ..Self::default()
        }
    }
    /// `getDifficulty`: Hardcore is always Hard.
    pub fn difficulty(&self) -> usize {
        if self.hardcore { 3 } else { self.difficulty }
    }
    /// `isAllowCommands`: never in Hardcore, else on for Creative until toggled.
    pub fn commands(&self, creative: bool) -> bool {
        !self.hardcore && self.commands.unwrap_or(creative)
    }
    /// `isBonusChest`: never in Hardcore.
    pub fn bonus_chest(&self) -> bool {
        !self.hardcore && self.bonus_chest
    }
    pub fn world_gen(&self) -> crate::save::WorldGen {
        crate::save::WorldGen {
            flat: self.flat,
            structures: self.structures,
            bonus_chest: self.bonus_chest(),
        }
    }
    /// The custom layers, as `write_world_gen_settings_with` takes them.
    pub fn flat_settings(&self) -> Option<horizon_world::nbt::Tag> {
        self.flat_settings
            .as_ref()
            .map(super::flat::FlatSettings::to_tag)
    }
    /// A press on one of the open tab's cycle buttons or switches.
    pub(super) fn press(&mut self, id: u8, creative: &mut bool) {
        match id {
            // Survival, Hardcore, Creative.
            20 => {
                (*creative, self.hardcore) = match (*creative, self.hardcore) {
                    (false, false) => (false, true),
                    (false, true) => (true, false),
                    _ => (false, false),
                }
            }
            23 => self.difficulty = (self.difficulty + 1) % DIFFICULTIES.len(),
            24 => self.commands = Some(!self.commands(*creative)),
            25 => {
                self.flat = !self.flat;
                if self.flat {
                    // setWorldType starts the generator from the flat preset.
                    self.flat_settings = Some(super::flat::FlatSettings::default());
                }
            }
            27 => self.structures = !self.structures,
            28 => self.bonus_chest = !self.bonus_chest,
            _ => {}
        }
    }
}

/// `Mth.roundToward`: up to a multiple of `step`.
fn round_toward(value: f32, step: f32) -> f32 {
    (value / step).ceil() * step
}
/// MenuTabBar.arrangeElements: the first tab's x and every tab's width.
fn tabs(w: f32) -> (f32, f32) {
    let width = w.min(400.0) - 28.0;
    (
        round_toward(((w - width) / 2.0).trunc(), 2.0),
        round_toward((width / TABS.len() as f32).trunc(), 2.0),
    )
}
/// The tab under the pointer.
pub(super) fn tab_at(w: f32, (x, y): (f32, f32)) -> Option<usize> {
    if ore_ui::mobile_ui_active() {
        let insets = ore_ui::safe_insets_gui(super::last_gui_scale());
        let tx = insets.left;
        let tw = (w - insets.left - insets.right).max(120.0);
        let ty = insets.top + ORE_HEADER;
        return ore_ui::tab_strip_hit(tx, ty, tw, ORE_TAB_BAR, TABS.len(), x, y);
    }
    let (x0, width) = tabs(w);
    ((0.0..TAB_BAR).contains(&y) && x >= x0)
        .then(|| ((x - x0) / width) as usize)
        .filter(|i| *i < TABS.len())
}
/// GridLayoutTab.doLayout: the open tab's grid, aligned at (0.5, 1/6) in the
/// area between the tab bar and the footer.
fn grid(w: f32, h: f32, tab: usize) -> (f32, f32) {
    if ore_ui::mobile_ui_active() {
        let insets = ore_ui::safe_insets_gui(super::last_gui_scale());
        let [sx, sy, sw, sh] = insets.content_rect(w, h);
        let top = sy + ORE_HEADER + ORE_TAB_BAR;
        let area = (sh - ORE_HEADER - ORE_TAB_BAR - ORE_FOOTER).max(60.0);
        let (gw, gh) = match tab {
            0 => (260.0f32.min(sw - 16.0), 124.0),
            1 => (310.0f32.min(sw - 16.0), 124.0),
            _ => (260.0f32.min(sw - 16.0), 86.0),
        };
        let gx = (sx + (sw - gw) * 0.5).floor();
        let gy = (top + ((area - gh) * 0.25).max(8.0)).floor();
        return (gx, gy);
    }
    // Game: the labelled name box (9 + 4 + 20) and three buttons, 8 apart.
    // World: a button row, the labelled seed box and the SwitchGrid
    // (4 + 20 + 4 + 20 under its empty spacer row). More: three buttons.
    let (gw, gh) = match tab {
        0 => (210.0, 117.0),
        1 => (310.0, 117.0),
        _ => (210.0, 76.0),
    };
    let area = h - TAB_BAR - FOOTER;
    (
        ((w - gw) * 0.5).trunc(),
        TAB_BAR + ((area - gh) * 0.166_666_67).trunc(),
    )
}
/// Vertical offset shifting focused inputs cleanly above the active IME.
fn ore_ime_lift(w: f32, h: f32, tab: usize) -> f32 {
    if !ore_ui::mobile_ui_active() {
        return 0.0;
    }
    let scale = super::last_gui_scale();
    let (_, gy) = grid(w, h, tab);
    let field_bottom = match tab {
        0 => gy + 12.0 + 22.0,
        1 => gy + 42.0 + 22.0,
        _ => return 0.0,
    };
    ore_ui::ime_lift_y(field_bottom, h, scale)
}
/// The text box of `tab`: 0 the name (Game tab), 1 the seed (World tab).
pub(super) fn field_rect(w: f32, h: f32, tab: usize) -> Option<(u8, [f32; 4])> {
    if ore_ui::mobile_ui_active() {
        let insets = ore_ui::safe_insets_gui(super::last_gui_scale());
        let sw = (w - insets.left - insets.right).max(120.0);
        let (gx, gy_raw) = grid(w, h, tab);
        let lift = ore_ime_lift(w, h, tab);
        let gy = gy_raw - lift;
        return match tab {
            0 => Some((0, [gx, gy + 12.0, 260.0f32.min(sw - 16.0), 22.0])),
            1 => Some((1, [gx, gy + 42.0, 310.0f32.min(sw - 16.0), 22.0])),
            _ => None,
        };
    }
    let (gx, gy) = grid(w, h, tab);
    match tab {
        0 => Some((0, [gx + 1.0, gy + 13.0, 208.0, 20.0])),
        1 => Some((1, [gx, gy + 41.0, 308.0, 20.0])),
        _ => None,
    }
}
/// The text box under the pointer: 0 the name, 1 the seed.
pub(super) fn field_at(w: f32, h: f32, tab: usize, (x, y): (f32, f32)) -> Option<u8> {
    let (id, [fx, fy, fw, fh]) = field_rect(w, h, tab)?;
    ui::hovered((x, y), fx, fy, fw, fh).then_some(id)
}

fn tr(key: &str) -> String {
    Text::translate(key, &[]).plain()
}
/// `CycleButton`'s "Label: Value" (`options.generic_value`).
fn labelled(key: &str, value: String) -> String {
    Text::translate(
        "options.generic_value",
        &[Text::translate(key, &[]), Text::literal(value)],
    )
    .plain()
}
fn on_off(on: bool) -> String {
    tr(if on { "options.on" } else { "options.off" })
}
fn game_mode(creative: bool, hardcore: bool) -> &'static str {
    match (creative, hardcore) {
        (true, _) => "selectWorld.gameMode.creative",
        (false, true) => "selectWorld.gameMode.hardcore",
        (false, false) => "selectWorld.gameMode.survival",
    }
}

/// The open tab's buttons and the footer's.
pub(super) fn buttons(w: f32, h: f32, creative: bool, o: &WorldOptions) -> Vec<Button> {
    if ore_ui::mobile_ui_active() {
        let insets = ore_ui::safe_insets_gui(super::last_gui_scale());
        let [sx, _sy, sw, _sh] = insets.content_rect(w, h);
        let (gx, gy_raw) = grid(w, h, o.tab);
        let lift = ore_ime_lift(w, h, o.tab);
        let gy = gy_raw - lift;
        let gw = match o.tab {
            1 => 310.0f32.min(sw - 16.0),
            _ => 260.0f32.min(sw - 16.0),
        };
        let b_ore = |x: f32,
                     y: f32,
                     bw: f32,
                     bh: f32,
                     label: String,
                     enabled: bool,
                     id: u8,
                     variant: ButtonVariant| Button {
            x,
            y,
            w: bw,
            h: bh,
            label,
            enabled,
            id,
            icon: None,
            variant,
            toggle: None,
        };
        let mut buttons = match o.tab {
            0 => vec![
                b_ore(
                    gx,
                    gy + 42.0,
                    gw,
                    ORE_BTN_H,
                    labelled("selectWorld.gameMode", tr(game_mode(creative, o.hardcore))),
                    true,
                    20,
                    ButtonVariant::Secondary,
                ),
                b_ore(
                    gx,
                    gy + 70.0,
                    gw,
                    ORE_BTN_H,
                    labelled(
                        "options.difficulty",
                        tr(&format!(
                            "options.difficulty.{}",
                            DIFFICULTIES[o.difficulty()]
                        )),
                    ),
                    !o.hardcore,
                    23,
                    ButtonVariant::Secondary,
                ),
                Button {
                    toggle: Some(o.commands(creative)),
                    ..b_ore(
                        gx + gw - 42.0,
                        gy + 100.0,
                        42.0,
                        20.0,
                        on_off(o.commands(creative)),
                        !o.hardcore,
                        24,
                        ButtonVariant::Secondary,
                    )
                },
            ],
            1 => {
                let half = ((gw - 8.0) * 0.5).floor();
                vec![
                    b_ore(
                        gx,
                        gy,
                        half,
                        ORE_BTN_H,
                        labelled(
                            "selectWorld.mapType",
                            tr(if o.flat {
                                "generator.minecraft.flat"
                            } else {
                                "generator.minecraft.normal"
                            }),
                        ),
                        true,
                        25,
                        ButtonVariant::Secondary,
                    ),
                    b_ore(
                        gx + half + 8.0,
                        gy,
                        gw - half - 8.0,
                        ORE_BTN_H,
                        tr("selectWorld.customizeType"),
                        o.flat,
                        26,
                        ButtonVariant::Secondary,
                    ),
                    Button {
                        toggle: Some(o.structures),
                        ..b_ore(
                            gx + gw - 42.0,
                            gy + 72.0,
                            42.0,
                            20.0,
                            on_off(o.structures),
                            true,
                            27,
                            ButtonVariant::Secondary,
                        )
                    },
                    Button {
                        toggle: Some(o.bonus_chest()),
                        ..b_ore(
                            gx + gw - 42.0,
                            gy + 98.0,
                            42.0,
                            20.0,
                            on_off(o.bonus_chest()),
                            !o.hardcore,
                            28,
                            ButtonVariant::Secondary,
                        )
                    },
                ]
            }
            _ => [
                "selectWorld.gameRules",
                "selectWorld.experiments",
                "selectWorld.dataPacks",
            ]
            .iter()
            .enumerate()
            .map(|(i, key)| {
                b_ore(
                    gx,
                    gy + 30.0 * i as f32,
                    gw,
                    ORE_BTN_H,
                    tr(key),
                    i == 0,
                    29 + i as u8,
                    ButtonVariant::Secondary,
                )
            })
            .collect(),
        };
        let fw = 308.0f32.min(sw - 16.0);
        let fx = (sx + (sw - fw) * 0.5).floor();
        let half = ((fw - 8.0) * 0.5).floor();
        let fy = h - insets.bottom - ORE_FOOTER + 5.0;
        buttons.push(b_ore(
            fx,
            fy,
            half,
            ORE_BTN_H,
            crate::lang::get_or("selectWorld.create", "Create"),
            true,
            21,
            ButtonVariant::Primary,
        ));
        buttons.push(b_ore(
            fx + half + 8.0,
            fy,
            fw - half - 8.0,
            ORE_BTN_H,
            crate::lang::get_or("gui.cancel", "Cancel"),
            true,
            22,
            ButtonVariant::Secondary,
        ));
        return buttons;
    }
    let b = |x: f32, y: f32, w: f32, label: String, enabled: bool, id: u8| Button {
        x,
        y,
        w,
        h: 20.0,
        label,
        enabled,
        id,
        icon: None,
        variant: ButtonVariant::Secondary,
        toggle: None,
    };
    let (gx, gy) = grid(w, h, o.tab);
    let mut buttons = match o.tab {
        0 => vec![
            b(
                gx,
                gy + 41.0,
                210.0,
                labelled("selectWorld.gameMode", tr(game_mode(creative, o.hardcore))),
                true,
                20,
            ),
            b(
                gx,
                gy + 69.0,
                210.0,
                labelled(
                    "options.difficulty",
                    tr(&format!(
                        "options.difficulty.{}",
                        DIFFICULTIES[o.difficulty()]
                    )),
                ),
                !o.hardcore,
                23,
            ),
            b(
                gx,
                gy + 97.0,
                210.0,
                labelled("selectWorld.allowCommands", on_off(o.commands(creative))),
                !o.hardcore,
                24,
            ),
        ],
        1 => vec![
            b(
                gx,
                gy,
                150.0,
                labelled(
                    "selectWorld.mapType",
                    tr(if o.flat {
                        "generator.minecraft.flat"
                    } else {
                        "generator.minecraft.normal"
                    }),
                ),
                true,
                25,
            ),
            // CreateFlatWorldScreen: only a flat generator has a preset editor.
            b(
                gx + 160.0,
                gy,
                150.0,
                tr("selectWorld.customizeType"),
                o.flat,
                26,
            ),
            // SwitchGrid: 44-wide value-only buttons at the grid's right.
            b(gx + 266.0, gy + 73.0, 44.0, on_off(o.structures), true, 27),
            b(
                gx + 266.0,
                gy + 97.0,
                44.0,
                on_off(o.bonus_chest()),
                !o.hardcore,
                28,
            ),
        ],
        // Experiments and data packs have no screens yet.
        _ => [
            "selectWorld.gameRules",
            "selectWorld.experiments",
            "selectWorld.dataPacks",
        ]
        .iter()
        .enumerate()
        .map(|(i, key)| {
            b(
                gx,
                gy + 28.0 * i as f32,
                210.0,
                tr(key),
                i == 0,
                29 + i as u8,
            )
        })
        .collect(),
    };
    // The footer: two 150-wide buttons 8 apart, centred in its 33 pixels.
    let x = ((w - 308.0) * 0.5).trunc();
    buttons.push(b(
        x,
        h - 27.0,
        150.0,
        crate::lang::get_or("selectWorld.create", "Create New World"),
        true,
        21,
    ));
    buttons.push(b(
        x + 158.0,
        h - 27.0,
        150.0,
        crate::lang::get_or("gui.cancel", "Cancel"),
        true,
        22,
    ));
    buttons
}

impl Title {
    /// Everything but the buttons, which `draw` adds after.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_create(
        &self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        cursor: (f32, f32),
        name: &str,
        seed: &str,
        focus: u8,
        o: &WorldOptions,
    ) {
        let (w, h) = (batch.width.ceil(), batch.height.ceil());
        if ore_ui::mobile_ui_active() {
            let insets = ore_ui::safe_insets_gui(batch.scale);
            let [sx, sy, sw, _sh] = insets.content_rect(w, h);
            ore_ui::screen_backdrop(batch, atlas, false);
            ore_ui::header_bar(
                batch,
                atlas,
                sx,
                sy,
                sw,
                ORE_HEADER,
                &crate::lang::get_or("selectWorld.create", "Create New World"),
                true,
            );
            let tab_labels = [tr(TABS[0]), tr(TABS[1]), tr(TABS[2])];
            let tab_refs: Vec<&str> = tab_labels.iter().map(String::as_str).collect();
            let tab_y = sy + ORE_HEADER;
            let hovered_tab = ore_ui::tab_strip_hit(sx, tab_y, sw, ORE_TAB_BAR, 3, cursor.0, cursor.1);
            ore_ui::tab_strip(
                batch,
                atlas,
                sx,
                tab_y,
                sw,
                ORE_TAB_BAR,
                &tab_refs,
                o.tab,
                hovered_tab,
            );
            let (gx, gy_raw) = grid(w, h, o.tab);
            let lift = ore_ime_lift(w, h, o.tab);
            let gy = gy_raw - lift;
            let gw = match o.tab {
                1 => 310.0f32.min(sw - 16.0),
                _ => 260.0f32.min(sw - 16.0),
            };
            let label = |batch: &mut HudBatch, key: &str, x: f32, y: f32| {
                batch.text_styled(
                    atlas,
                    &Text::translate(key, &[]),
                    x,
                    y,
                    ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY),
                    true,
                );
            };
            match o.tab {
                0 => {
                    label(batch, "selectWorld.enterName", gx, gy);
                    self.create_field(
                        atlas,
                        batch,
                        (super::WORLD_NAME, name, 32),
                        [gx, gy + 12.0, gw, 22.0],
                        focus == 0,
                        None,
                    );
                    label(batch, "selectWorld.allowCommands", gx, gy + 106.0);
                }
                1 => {
                    label(batch, "selectWorld.enterSeed", gx, gy + 30.0);
                    self.create_field(
                        atlas,
                        batch,
                        (super::WORLD_SEED, seed, 32),
                        [gx, gy + 42.0, gw, 22.0],
                        focus == 1,
                        Some("selectWorld.seedInfo"),
                    );
                    label(batch, "selectWorld.mapFeatures", gx, gy + 78.0);
                    label(batch, "selectWorld.bonusItems", gx, gy + 104.0);
                }
                _ => {}
            }
            // Footer bar backing.
            let footer_y = h - insets.bottom - ORE_FOOTER;
            ore_ui::fill_argb(batch, atlas, 0.0, footer_y, w, ORE_FOOTER + insets.bottom, ore_ui::BG_HEADER);
            ore_ui::fill_argb(batch, atlas, 0.0, footer_y, w, 2.0, ore_ui::BORDER_OUTER);
            return;
        }
        // extractMenuBackground: the tab header strip, the menu background under it.
        ui::tiled(
            batch,
            atlas,
            "gui/tab_header_background",
            0.0,
            0.0,
            w,
            TAB_BAR,
            16.0,
            u32::MAX,
        );
        ui::menu_background(batch, atlas, 0.0, TAB_BAR, w, h - TAB_BAR, false);
        // MenuTabBar: header separators either side of the tabs.
        let (x0, tw) = tabs(w);
        let right = x0 + tw * TABS.len() as f32;
        for (x, width) in [(0.0, x0), (right, w - right)] {
            ui::tiled(
                batch,
                atlas,
                "gui/header_separator",
                x,
                TAB_BAR - 2.0,
                width,
                2.0,
                32.0,
                u32::MAX,
            );
        }
        for (i, key) in TABS.iter().enumerate() {
            let x = x0 + tw * i as f32;
            let selected = o.tab == i;
            let label = Text::translate(key, &[]);
            crate::widgets::record(&label.plain(), [x, 0.0, tw, TAB_BAR], true);
            let sprite = match (selected, ui::hovered(cursor, x, 0.0, tw, TAB_BAR)) {
                (true, true) => "gui/sprites/widget/tab_selected_highlighted",
                (true, false) => "gui/sprites/widget/tab_selected",
                (false, true) => "gui/sprites/widget/tab_highlighted",
                (false, false) => "gui/sprites/widget/tab",
            };
            ui::nine_slice(batch, atlas, sprite, x, 0.0, tw, TAB_BAR, u32::MAX);
            let lw = atlas.font.width_text(&label).floor();
            if selected {
                ui::menu_background(batch, atlas, x + 2.0, 2.0, tw - 4.0, TAB_BAR - 2.0, false);
                // renderFocusUnderline.
                let uw = lw.min(tw - 4.0);
                batch.fill(
                    atlas,
                    x + ((tw - uw) / 2.0).floor(),
                    TAB_BAR - 2.0,
                    uw,
                    1.0,
                    u32::MAX,
                );
            }
            // The label sits 3 pixels lower on unselected tabs.
            let top = if selected { 0.0 } else { 3.0 };
            batch.text_styled(
                atlas,
                &label,
                x + (tw / 2.0).floor() - (lw / 2.0).floor(),
                ((top + TAB_BAR - 9.0) / 2.0).floor() + 1.0,
                u32::MAX,
                true,
            );
        }
        let (gx, gy) = grid(w, h, o.tab);
        let label = |batch: &mut HudBatch, key: &str, x: f32, y: f32| {
            batch.text_styled(atlas, &Text::translate(key, &[]), x, y, u32::MAX, true);
        };
        match o.tab {
            0 => {
                // CommonLayouts.labeledElement, centred in the 210 column.
                label(batch, "selectWorld.enterName", gx + 1.0, gy);
                    self.create_field(
                        atlas,
                        batch,
                        (super::WORLD_NAME, name, 32),
                        [gx + 1.0, gy + 13.0, 208.0, 20.0],
                        focus == 0,
                        None,
                    );
                }
                1 => {
                    label(batch, "selectWorld.enterSeed", gx, gy + 28.0);
                    self.create_field(
                        atlas,
                        batch,
                        (super::WORLD_SEED, seed, 32),
                        [gx, gy + 41.0, 308.0, 20.0],
                        focus == 1,
                        Some("selectWorld.seedInfo"),
                    );
                // SwitchGrid labels, centred on their switch rows.
                label(batch, "selectWorld.mapFeatures", gx, gy + 78.0);
                label(batch, "selectWorld.bonusItems", gx, gy + 102.0);
            }
            _ => {}
        }
        // The footer separator, drawn over the screen.
        ui::tiled(
            batch,
            atlas,
            "gui/footer_separator",
            0.0,
            h - FOOTER - 2.0,
            w,
            2.0,
            32.0,
            u32::MAX,
        );
    }
    /// An EditBox; `hint` shows while it is empty and unfocused.
    fn create_field(
        &self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        (id, value, max): (crate::clipboard::FieldId, &str, usize),
        [x, y, width, height]: [f32; 4],
        focused: bool,
        hint: Option<&str>,
    ) {
        let rect = [x, y, width, height];
        self.caret
            .borrow_mut()
            .draw(batch, atlas, (id, value, max), rect, focused, self.started);
        let field = ui::EditBox::new(x, y, width, height);
        if let Some(hint) = hint
            && value.is_empty()
            && !focused
        {
            batch.text_styled(
                atlas,
                &Text::translate(hint, &[]).with_color(crate::text::DARK_GRAY),
                field.text_x(),
                field.text_y(),
                u32::MAX,
                true,
            );
        }
    }
    /// The hovered widget's tooltip, wrapped to Tooltip's 170 pixels.
    pub(super) fn create_tooltip(
        &self,
        atlas: &HudAtlas,
        batch: &mut HudBatch,
        cursor: (f32, f32),
        name: &str,
        creative: bool,
        o: &WorldOptions,
    ) {
        if ore_ui::mobile_ui_active() {
            return;
        }
        let (w, h) = (batch.width.ceil(), batch.height.ceil());
        let (gx, gy) = grid(w, h, o.tab);
        let over = |x: f32, y: f32, width: f32| ui::hovered(cursor, x, y, width, 20.0);
        let text = match o.tab {
            0 if over(gx + 1.0, gy + 13.0, 208.0) => Some(Text::translate(
                "selectWorld.targetFolder",
                &[Text::literal(self.target_folder(name)).italic()],
            )),
            0 if over(gx, gy + 41.0, 210.0) => Some(Text::translate(
                &format!("{}.info", game_mode(creative, o.hardcore)),
                &[],
            )),
            0 if over(gx, gy + 69.0, 210.0) => Some(Text::translate(
                &format!("options.difficulty.{}.info", DIFFICULTIES[o.difficulty()]),
                &[],
            )),
            0 if over(gx, gy + 97.0, 210.0) => {
                Some(Text::translate("selectWorld.allowCommands.info", &[]))
            }
            1 if over(gx + 266.0, gy + 73.0, 44.0) => {
                Some(Text::translate("selectWorld.mapFeatures.info", &[]))
            }
            _ => None,
        };
        if let Some(text) = text {
            ui::tooltip(batch, atlas, &atlas.font.split(&text, 170.0), cursor);
        }
    }
}
