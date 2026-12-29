//! Horizon's own: the wardrobe the title screen's player opens. A library of skins (added from
//! the device, slim or classic, worn, deleted) and Mojang's capes, worn offline: what is worn
//! shows here and in the world, to this player only. The library is `wardrobe.json` and
//! `skins/` in the game folder; capes come from textures.minecraft.net once, kept in `capes/`.
use super::Game;
use horizon_client::{
    hud::{HudBatch, Rect},
    ore_ui::{self, ButtonVariant},
};
use std::sync::{Arc, Mutex};

const LIBRARY: &str = "wardrobe.json";
const SKINS_DIR: &str = "skins";
const CAPES_DIR: &str = "capes";
/// The worn cape's sprite name in the GUI atlas.
pub(super) const CAPE_LOCATION: &str = "horizon/cape";

/// Mojang's capes (capes.me's list of their textures on textures.minecraft.net).
const CAPES: &[(&str, &str)] = &[
    ("Minecon2011", "953cac8b779fe41383e675ee2b86071a71658f2180f56fbce8aa315ea70e2ed6"),
    ("Minecon2012", "a2e8d97ec79100e90a75d369d1b3ba81273c4f82bc1b737e934eed4a854be1b6"),
    ("Minecon2013", "153b1a0dfcbae953cdeb6f2c2bf6bf79943239b1372780da44bcbb29273131da"),
    ("Minecon2015", "b0cc08840700447322d953a02b965f1d65a13a603bf64b17c803c21446fe1635"),
    ("Minecon2016", "e7dfea16dc83c97df01a12fabbd1216359c0cd0ea42f9999b6e97c584963e980"),
    ("MapMaker", "17912790ff164b93196f08ba71d0e62129304776d0f347334f8a6eae509f8a56"),
    ("Migrator", "2340c0e03dd24a11b15a8b33c2a7e9e32abb2051b2481d0ba7defd635ca7a933"),
    ("Vanilla", "f9a76537647989f9a0b6d001e320dac591c359e9e61a31f4ce11c88f207f0ad4"),
    ("Cherry Blossom", "afd553b39358a24edfe3b8a9a939fa5fa4faa4d9a9c3d6af8eafb377fa05c2bb"),
    ("15th Anniversary", "cd9d82ab17fd92022dbd4a86cde4c382a7540e117fae7b9a2853658505a80625"),
    ("Purple Heart", "cb40a92e32b57fd732a00fc325e7afb00a7ca74936ad50d8e860152e482cfbde"),
    ("Follower's", "569b7f2a1d00d26f30efe3f9ab9ac817b1e6d35f4f3cfb0324ef2d328223d350"),
    ("MCC 15th Year", "56c35628fe1c4d59dd52561a3d03bfa4e1a76d397c8b9c476c2f77cb6aebb1df"),
    ("Minecraft Experience", "7658c5025c77cfac7574aab3af94a46a8886e3b7722a895255fbf22ab8652434"),
    ("Mojang Office", "5c29410057e32abec02d870ecb52ec25fb45ea81e785a7854ae8429d7236ca26"),
    ("Menace", "dbc21e222528e30dc88445314f7be6ff12d3aeebc3c192054fba7e3b3f8c77b1"),
    ("Home", "1de21419009db483900da6298a1e6cbf9f1bc1523a0dcdc16263fab150693edd"),
    ("Yearn", "308b32a9e303155a0b4262f9e5483ad4a22e3412e84fe8385a0bdd73dc41fa89"),
    ("Common", "5ec930cdd2629c8771655c60eebeb867b4b6559b0e6d3bc71c40c96347fa03f0"),
    ("Founder's", "99aba02ef05ec6aa4d42db8ee43796d6cd50e4b2954ab29f0caeb85f96bf52a1"),
    ("Pan", "28de4a81688ad18b49e735a273e086c18f1e3966956123ccb574034c06f5d336"),
    ("Copper", "5e6f3193e74cd16cdd6637d9bae5484e3a37ff2a14c2d157c659a07810b1bdca"),
    ("Zombie Horse", "a3f6e4f14801f3ea55e3d95b9b4ef3b5e8802d947f669de93d6ec4b9354a436b"),
    ("Moonlight Trail", "fe8a02dfe9e390e44ff33d69feef9d3943f76d3901015bbd50f0b67722d288bd"),
    ("Crafter", "479eacefa3cdd7aca94207f36c0dd449653ddf259daf40544a5866baf05eee22"),
    ("Builder", "2c579968c64c1719740fd8c2a451461879b238002574fce48f7d1a7c36a1c7d4"),
    ("Hero", "bb384a1079b9a6f2811520c7991b6e8150d02e5a96457e44509e30822f72f38e"),
    ("Twisted", "24aafc451aa2cc34ddc7265211678585c0ef4da4d32edb75ecec1bd8b5408381"),
    ("Aurora", "7c418dfbd37412a55e9f1425c9807a591ad10cf71b1edb576a587be9114c277f"),
    ("Cobalt", "ca35c56efe71ed290385f4ab5346a1826b546a54d519e6a3ff01efa01acce81"),
    ("Mojang-new", "9e507afc56359978a3eb3e32367042b853cddd0995d17d0da995662913fb00f7"),
    ("Mojang", "5786fe99be377dfb6858859f926c4dbc995751e91cee373468c5fbf4865e7151"),
    ("Mojang-old", "8f120319222a9f4a104e2f5cb97b2cda93199a2ee9e1585cb8d09d6f687cb761"),
    ("ScrollsChamp", "3efadf6510961830f9fcc077f19b4daf286d502b5f5aafbd807c7bbffcaca245"),
    ("Moderator", "ae677f7d98ac70a533713518416df4452fe5700365c09cf45d0d156ea9396551"),
    ("Translator", "1bf91499701404e21bd46b0191d63239a4ef76ebde88d27e4d430ac211df681e"),
    ("Translator-Chinese", "2262fb1d24912209490586ecae98aca8500df3eff91f2a07da37ee524e7e3cb6"),
    ("cheapsh0t", "ca29f5dd9e94fb1748203b92e36b66fda80750c87ebc18d6eafdb0e28cc1d05f"),
    ("Turtle", "5048ea61566353397247d2b7d946034de926b997d5e66c86483dfb1e031aee95"),
    ("Prismarine", "d8f8d13a1adf9636a16c31d47f3ecc9bb8d8533108aa5ad2a01b13b1a0c55eac"),
    ("MrMessiah", "2e002d5e1758e79ba51d08d92a0f3a95119f2f435ae7704916507b6c565a7da8"),
    ("JulianClark", "23ec737f18bfe4b547c95935fc297dd767bb84ee55bfd855144d279ac9bfd9fe"),
    ("dannyBstyle", "bcfbe84c6542a4a5c213c1cacf8979b5e913dcb4ad783a8b80e3c4a7d5c8bdac"),
    ("MillionthSale", "70efffaf86fe5bc089608d3cb297d3e276b9eb7a8f9f2fe6659c23a2d8b18edf"),
    ("Birthday", "2056f2eebd759cce93460907186ef44e9192954ae12b227d817eb4b55627a7fc"),
    ("Valentine", "e578ef995fabcf0a94768f9651ac3aaba30c59ef85d2438e9b3e0cc1d810652b"),
    ("Test", "7a93b1867eb599f2b76e6e1c30a0ddb530e6f4c7bce6515d1ba72b206df30e39"),
    ("Oxeye", "7706b5f5fc90329691e59277dcc66ba20572219fa8e5da472afd5235fad12cc8"),
    ("Document", "fdcf48f01ec480d1d7cbec27f7ddce48c9da2be6724641109444dae58d4cd013"),
];

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct SkinEntry {
    /// The image's file name in `skins/`.
    file: String,
    slim: bool,
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
struct Library {
    skins: Vec<SkinEntry>,
    /// The worn skin, an index into `skins`; none wears the name's default (or the account's).
    #[serde(default)]
    worn: Option<usize>,
    /// The worn cape's texture hash.
    #[serde(default)]
    cape: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Tab {
    #[default]
    Skins,
    Capes,
}

#[derive(Default)]
pub(super) struct Wardrobe {
    pub(super) open: bool,
    tab: Tab,
    library: Library,
    loaded: bool,
    /// The skin tiles' sprites are in the atlas.
    thumbs: bool,
    /// The grid's scroll, in GUI units.
    scroll: f32,
    /// Cape images downloaded (hash, PNG bytes), waiting to go into the atlas.
    downloads: Arc<Mutex<Vec<(String, Vec<u8>)>>>,
    fetching: bool,
    /// A line under the player for a while (a name refused).
    notice: Option<(String, std::time::Instant)>,
    /// The capes in the atlas (by hash).
    capes_ready: std::collections::HashSet<String>,
}

/// Where the wardrobe's parts are (GUI units).
struct Layout {
    panel: [f32; 4],
    header: [f32; 4],
    close: [f32; 4],
    preview_well: [f32; 4],
    preview: [f32; 4],
    name: [f32; 4],
    tab_strip: [f32; 4],
    grid_well: [f32; 4],
    grid: [f32; 4],
    buttons: [[f32; 4]; 4],
}

const TILE: f32 = 40.0;
const TILE_GAP: f32 = 5.0;
const TILE_LABEL_H: f32 = 14.0;
const HEADER_H: f32 = 28.0;
const FOOTER_H: f32 = 34.0;

fn layout(batch: &HudBatch) -> Layout {
    let insets = ore_ui::safe_insets_gui(batch.scale);
    let [sx, sy, sw, sh] = insets.content_rect(batch.width, batch.height);
    let px0 = (sx + 6.0).floor();
    let py0 = (sy + 6.0).floor();
    let pw = (sw - 12.0).max(220.0);
    let ph = (sh - 12.0).max(160.0);
    let px1 = px0 + pw;
    let py1 = py0 + ph;

    let close_sz = 20.0;
    let close = [px1 - close_sz - 4.0, py0 + 4.0, px1 - 4.0, py0 + 4.0 + close_sz];
    let header = [px0, py0, px1, py0 + HEADER_H];

    let inner_top = py0 + HEADER_H + 6.0;
    let inner_bot = py1 - FOOTER_H;
    let left_w = (pw * 0.34).clamp(96.0, 152.0).floor();
    let left_x0 = px0 + 8.0;
    let left_x1 = left_x0 + left_w;

    let name = [left_x0, inner_top, left_x1, inner_top + 22.0];
    let preview_well = [left_x0, inner_top + 26.0, left_x1, inner_bot - 12.0];
    let preview = [
        preview_well[0] + 4.0,
        preview_well[1] + 4.0,
        preview_well[2] - 4.0,
        preview_well[3] - 4.0,
    ];

    let gx0 = left_x1 + 8.0;
    let gx1 = px1 - 8.0;
    let tab_strip = [gx0, inner_top, gx1, inner_top + 22.0];
    let grid_well = [gx0, inner_top + 26.0, gx1, inner_bot];
    let grid = [
        grid_well[0] + 6.0,
        grid_well[1] + 6.0,
        grid_well[2] - 12.0,
        grid_well[3] - 6.0,
    ];

    let foot_y = py1 - FOOTER_H + 5.0;
    let foot_h = 24.0;
    let total_bw = gx1 - gx0;
    let gap = 5.0;
    let bw = ((total_bw - 3.0 * gap) / 4.0).floor();
    let button = |i: usize| {
        let bx = gx0 + i as f32 * (bw + gap);
        let bx1 = if i == 3 { gx1 } else { bx + bw };
        [bx, foot_y, bx1, foot_y + foot_h]
    };

    Layout {
        panel: [px0, py0, px1, py1],
        header,
        close,
        preview_well,
        preview,
        name,
        tab_strip,
        grid_well,
        grid,
        buttons: [button(0), button(1), button(2), button(3)],
    }
}

/// Where the wardrobe's player turns (a drag there turns it).
pub(super) fn preview_bounds(batch: &HudBatch) -> [f32; 4] {
    layout(batch).preview
}

fn inside([x0, y0, x1, y1]: [f32; 4], at: (f32, f32)) -> bool {
    ore_ui::rect_contains_touch(x0, y0, x1 - x0, y1 - y0, at.0, at.1)
}

fn skin_location(i: usize) -> String {
    format!("horizon/wardrobe/{i}")
}

fn cape_location(hash: &str) -> String {
    format!("horizon/capes/{hash}")
}

/// A cape image as a 64x32 texture (other sizes resampled), in the top of a 64x64 skin slot.
fn cape_slot(bytes: &[u8]) -> Option<Vec<u8>> {
    let (w, h, rgba) = horizon_client::hud::decode_bytes(bytes).ok()?;
    if w < 22 || h < 17 {
        return None;
    }
    // Legacy capes are 22x17 inside a 64x32 canvas; scale by the canvas the image is.
    let (cw, ch) = if w * 2 == h * 4 { (w, h) } else { (64, 32) };
    let mut out = vec![0u8; 64 * 64 * 4];
    for y in 0..32u32 {
        for x in 0..64u32 {
            let (sx, sy) = (x * cw / 64, y * ch / 32);
            if sx < w && sy < h {
                let s = ((sy * w + sx) * 4) as usize;
                let d = ((y * 64 + x) * 4) as usize;
                out[d..d + 4].copy_from_slice(&rgba[s..s + 4]);
            }
        }
    }
    Some(out)
}

impl Game<'_> {
    fn wardrobe_load(&mut self) {
        if std::mem::replace(&mut self.wardrobe.loaded, true) {
            return;
        }
        if let Some(library) = std::fs::read_to_string(LIBRARY)
            .ok()
            .and_then(|t| serde_json::from_str::<Library>(&t).ok())
        {
            self.wardrobe.library = library;
        } else if let Ok(bytes) = std::fs::read("skin.png") {
            // The skin picked before the wardrobe: its first entry.
            let _ = std::fs::create_dir_all(SKINS_DIR);
            if std::fs::write(format!("{SKINS_DIR}/1.png"), &bytes).is_ok() {
                self.wardrobe.library.skins.push(SkinEntry {
                    file: "1.png".into(),
                    slim: false,
                });
                self.wardrobe.library.worn = Some(0);
                self.wardrobe_save();
            }
        }
    }

    fn wardrobe_save(&self) {
        if let Ok(text) = serde_json::to_string_pretty(&self.wardrobe.library) {
            let _ = std::fs::write(LIBRARY, text);
        }
    }

    /// What the wardrobe has the player wear: its skin (or none for the default) and its cape.
    /// Run once when the title loads, and after every change.
    pub(super) fn wardrobe_wear(&mut self) {
        self.wardrobe_load();
        let worn = self
            .wardrobe
            .library
            .worn
            .and_then(|i| self.wardrobe.library.skins.get(i).cloned());
        match worn {
            Some(entry) => {
                if let Ok(bytes) = std::fs::read(format!("{SKINS_DIR}/{}", entry.file)) {
                    self.wear_skin(&bytes, entry.slim);
                }
            }
            None => self.wear_default_skin(),
        }
        self.wear_cape();
    }

    fn wear_cape(&mut self) {
        self.title_skin.cape = false;
        let Some(hash) = self.wardrobe.library.cape.clone() else {
            return;
        };
        let Ok(bytes) = std::fs::read(format!("{CAPES_DIR}/{hash}.png")) else {
            // Not downloaded yet: the capes tab fetches it.
            self.wardrobe_fetch_capes();
            return;
        };
        if self.store_cape(CAPE_LOCATION, &bytes) {
            self.title_skin.cape = true;
        }
    }

    /// A cape image into a skin slot under `location`, its sprite the slot's top half.
    fn store_cape(&mut self, location: &str, bytes: &[u8]) -> bool {
        let Some(rgba) = cape_slot(bytes) else {
            return false;
        };
        self.store_skin(location.into(), rgba);
        if let Some(r) = self.gui.atlas.sprites.get_mut(location) {
            r.v1 = r.v0 + (r.v1 - r.v0) / 2.0;
        }
        true
    }

    /// Mojang's capes, downloaded once into `capes/` (a thread).
    fn wardrobe_fetch_capes(&mut self) {
        if std::mem::replace(&mut self.wardrobe.fetching, true) {
            return;
        }
        let downloads = self.wardrobe.downloads.clone();
        let _ = std::thread::Builder::new()
            .name("Capes".into())
            .spawn(move || {
                let _ = std::fs::create_dir_all(CAPES_DIR);
                for (_, hash) in CAPES {
                    let path = format!("{CAPES_DIR}/{hash}.png");
                    let bytes = std::fs::read(&path).ok().or_else(|| {
                        let url = format!("https://textures.minecraft.net/texture/{hash}");
                        let bytes = horizon_client::msa::download(&url).ok()?;
                        let _ = std::fs::write(&path, &bytes);
                        Some(bytes)
                    });
                    if let (Some(bytes), Ok(mut d)) = (bytes, downloads.lock()) {
                        d.push(((*hash).to_owned(), bytes));
                    }
                }
            });
    }

    /// A skin image from the device's picker: into the library, worn.
    pub(super) fn wardrobe_add(&mut self, bytes: &[u8]) {
        self.wardrobe_load();
        let valid = horizon_client::hud::decode_bytes(bytes)
            .ok()
            .and_then(|(w, h, rgba)| horizon_client::skins::process_legacy_skin(w, h, &rgba))
            .is_some();
        if !valid {
            log::warn!("Horizon: the picked image is not a 64x64 or 64x32 skin");
            return;
        }
        let _ = std::fs::create_dir_all(SKINS_DIR);
        let n = (1..)
            .find(|n| !std::path::Path::new(&format!("{SKINS_DIR}/{n}.png")).exists())
            .unwrap_or(1);
        let file = format!("{n}.png");
        if std::fs::write(format!("{SKINS_DIR}/{file}"), bytes).is_err() {
            return;
        }
        self.wardrobe.library.skins.push(SkinEntry { file, slim: false });
        self.wardrobe.library.worn = Some(self.wardrobe.library.skins.len() - 1);
        self.wardrobe.thumbs = false;
        self.wardrobe_save();
        self.wardrobe_wear();
    }

    /// The library's skins into the atlas, for their tiles.
    fn wardrobe_thumbs(&mut self) {
        if std::mem::replace(&mut self.wardrobe.thumbs, true) {
            return;
        }
        for (i, entry) in self.wardrobe.library.skins.clone().iter().enumerate() {
            let skin = std::fs::read(format!("{SKINS_DIR}/{}", entry.file))
                .ok()
                .and_then(|b| horizon_client::hud::decode_bytes(&b).ok())
                .and_then(|(w, h, rgba)| horizon_client::skins::process_legacy_skin(w, h, &rgba));
            if let Some(rgba) = skin {
                self.store_skin(skin_location(i), rgba);
            }
        }
    }

    pub(super) fn open_wardrobe(&mut self) {
        self.wardrobe_load();
        self.wardrobe.open = true;
        self.wardrobe.scroll = 0.0;
        self.wardrobe.thumbs = false;
    }

    /// The tiles of the open tab: (sprite, uv rect of the tile's picture, label, worn).
    fn wardrobe_tiles(&self) -> Vec<(Option<String>, [f32; 4], String, bool)> {
        let lib = &self.wardrobe.library;
        match self.wardrobe.tab {
            Tab::Skins => {
                // The head's front (8,8)-(16,16) of a 64x64 skin.
                let head = [8.0 / 64.0, 8.0 / 64.0, 16.0 / 64.0, 16.0 / 64.0];
                let name = self.options.player_name();
                let default = horizon_client::tab_list::default_skin(
                    horizon_protocol::crypto::offline_uuid(&name),
                );
                let mut tiles = vec![(Some(default.to_owned()), head, "Default".into(), lib.worn.is_none())];
                for (i, entry) in lib.skins.iter().enumerate() {
                    let label = if entry.slim { "Slim" } else { "Classic" };
                    tiles.push((Some(skin_location(i)), head, label.into(), lib.worn == Some(i)));
                }
                tiles
            }
            Tab::Capes => {
                // The cape's back (1,1)-(11,17) of a 64x32 texture.
                let front = [1.0 / 64.0, 1.0 / 32.0, 11.0 / 64.0, 17.0 / 32.0];
                let mut tiles = vec![(None, front, "None".into(), lib.cape.is_none())];
                for (name, hash) in CAPES {
                    let ready = self.wardrobe.capes_ready.contains(*hash);
                    tiles.push((
                        ready.then(|| cape_location(hash)),
                        front,
                        (*name).into(),
                        lib.cape.as_deref() == Some(*hash),
                    ));
                }
                tiles
            }
        }
    }

    fn grid_columns(grid: [f32; 4]) -> usize {
        (((grid[2] - grid[0] + TILE_GAP) / (TILE + TILE_GAP)) as usize).max(1)
    }

    /// A tap while the wardrobe is open (it takes every tap).
    pub(super) fn wardrobe_tap(&mut self, at: (f32, f32), batch: &HudBatch) {
        let l = layout(batch);
        if inside(l.close, at) {
            self.wardrobe.open = false;
            return;
        }
        let [tx0, ty0, tx1, ty1] = l.tab_strip;
        if let Some(tab) = ore_ui::tab_strip_hit(tx0, ty0, tx1 - tx0, ty1 - ty0, 2, at.0, at.1) {
            self.wardrobe.tab = if tab == 0 { Tab::Skins } else { Tab::Capes };
            self.wardrobe.scroll = 0.0;
            if tab == 1 {
                self.wardrobe_fetch_capes();
            }
            return;
        }
        if inside(l.name, at) {
            let name = self.options.player_name();
            horizon_client::event_loop::ask_name(&name);
            return;
        }
        let skins = self.wardrobe.tab == Tab::Skins;
        if inside(l.buttons[3], at) {
            self.wardrobe.open = false;
            return;
        }
        if skins && inside(l.buttons[0], at) {
            horizon_client::event_loop::pick_skin();
            return;
        }
        if skins && inside(l.buttons[1], at) {
            if let Some(i) = self.wardrobe.library.worn
                && let Some(entry) = self.wardrobe.library.skins.get_mut(i)
            {
                entry.slim = !entry.slim;
                self.wardrobe_save();
                self.wardrobe_wear();
            }
            return;
        }
        if skins && inside(l.buttons[2], at) {
            if let Some(i) = self.wardrobe.library.worn {
                let entry = self.wardrobe.library.skins.remove(i);
                let _ = std::fs::remove_file(format!("{SKINS_DIR}/{}", entry.file));
                self.wardrobe.library.worn = None;
                self.wardrobe.thumbs = false;
                self.wardrobe_save();
                self.wardrobe_wear();
            }
            return;
        }
        if !inside(l.grid, at) {
            return;
        }
        let columns = Self::grid_columns(l.grid);
        let col = ((at.0 - l.grid[0]) / (TILE + TILE_GAP)) as usize;
        let row = ((at.1 - l.grid[1] + self.wardrobe.scroll) / (TILE + TILE_LABEL_H)) as usize;
        if col >= columns {
            return;
        }
        let i = row * columns + col;
        match self.wardrobe.tab {
            Tab::Skins if i <= self.wardrobe.library.skins.len() => {
                self.wardrobe.library.worn = i.checked_sub(1);
            }
            Tab::Capes if i <= CAPES.len() => {
                self.wardrobe.library.cape = i.checked_sub(1).map(|i| CAPES[i].1.to_owned());
            }
            _ => return,
        }
        self.wardrobe_save();
        self.wardrobe_wear();
    }

    /// A finger dragging the grid.
    pub(super) fn wardrobe_drag(&mut self, dy: f32, batch: &HudBatch) {
        let l = layout(batch);
        let rows = self.wardrobe_tiles().len().div_ceil(Self::grid_columns(l.grid));
        let content = rows as f32 * (TILE + TILE_LABEL_H);
        let max = (content - (l.grid[3] - l.grid[1])).max(0.0);
        self.wardrobe.scroll = (self.wardrobe.scroll - dy).clamp(0.0, max);
    }

    /// Names the name dialog gave back: kept as the offline name (horizon-player.txt), and the
    /// player's name from now on unless a Microsoft account gives one.
    fn wardrobe_names(&mut self) {
        for name in horizon_client::event_loop::take_names() {
            if !horizon_client::offline_name::is_choosable(&name) {
                self.wardrobe.notice = Some((
                    "A name is 3 to 16 letters, digits or _".into(),
                    std::time::Instant::now(),
                ));
                continue;
            }
            let dir = std::env::current_dir().unwrap_or_default();
            if let Err(e) = horizon_client::offline_name::save(&dir, &name) {
                log::warn!("Horizon: the name was not saved: {e}");
            }
            if horizon_client::auth::current().is_none() {
                self.options.player_name = Some(name);
            } else {
                self.wardrobe.notice = Some((
                    "Saved for offline play (signed in, the account's name is used)".into(),
                    std::time::Instant::now(),
                ));
            }
        }
    }

    pub(super) fn draw_wardrobe(&mut self, batch: &mut HudBatch) {
        self.wardrobe_names();
        self.wardrobe_thumbs();
        let ready: Vec<_> = self
            .wardrobe
            .downloads
            .lock()
            .map(|mut d| std::mem::take(&mut *d))
            .unwrap_or_default();
        for (hash, bytes) in ready {
            if self.store_cape(&cape_location(&hash), &bytes) {
                self.wardrobe.capes_ready.insert(hash.clone());
            }
            if self.wardrobe.library.cape.as_deref() == Some(&hash) && !self.title_skin.cape {
                self.wear_cape();
            }
        }
        let l = layout(batch);
        let tiles = self.wardrobe_tiles();
        let atlas = &self.gui.atlas;
        let cursor = self.cursor;
        ore_ui::screen_backdrop(batch, atlas, false);

        // Main Ore UI panel + header bar + close button.
        ore_ui::panel(
            batch,
            atlas,
            l.panel[0],
            l.panel[1],
            l.panel[2] - l.panel[0],
            l.panel[3] - l.panel[1],
            true,
        );
        ore_ui::header_bar(
            batch,
            atlas,
            l.header[0],
            l.header[1],
            l.header[2] - l.header[0],
            l.header[3] - l.header[1],
            "Dressing Room",
            true,
        );
        ore_ui::close_button(
            batch,
            atlas,
            l.close[0],
            l.close[1],
            l.close[2] - l.close[0],
            inside(l.close, cursor),
            false,
        );

        let white = ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY);
        let muted = ore_ui::argb_to_abgr(ore_ui::TEXT_SECONDARY);
        let danger = ore_ui::argb_to_abgr(ore_ui::TEXT_DANGER);
        let text = |batch: &mut HudBatch, t: &str, cx: f32, y: f32, color: u32| {
            let tw = HudBatch::text_width(atlas, t);
            batch.text(atlas, t, (cx - tw * 0.5).floor(), y, color, true);
        };

        // Player name button + recessed 3D preview well.
        let name = self.options.player_name();
        ore_ui::button(
            batch,
            atlas,
            l.name[0],
            l.name[1],
            l.name[2] - l.name[0],
            l.name[3] - l.name[1],
            &name,
            ButtonVariant::Secondary,
            true,
            inside(l.name, cursor),
            false,
        );
        ore_ui::inset_well(
            batch,
            atlas,
            l.preview_well[0],
            l.preview_well[1],
            l.preview_well[2] - l.preview_well[0],
            l.preview_well[3] - l.preview_well[1],
        );
        let preview_cx = (l.preview_well[0] + l.preview_well[2]) * 0.5;
        if let Some((notice, at)) = &self.wardrobe.notice
            && at.elapsed().as_secs() < 4
        {
            text(batch, notice, preview_cx, l.preview_well[3] - 10.0, danger);
        }
        text(
            batch,
            "Seen by you only (offline)",
            preview_cx,
            l.panel[3] - 20.0,
            muted,
        );

        // Skins / Capes Ore UI tab strip.
        let active_tab = if self.wardrobe.tab == Tab::Skins { 0 } else { 1 };
        let [tx0, ty0, tx1, ty1] = l.tab_strip;
        let hovered_tab = ore_ui::tab_strip_hit(tx0, ty0, tx1 - tx0, ty1 - ty0, 2, cursor.0, cursor.1);
        ore_ui::tab_strip(
            batch,
            atlas,
            tx0,
            ty0,
            tx1 - tx0,
            ty1 - ty0,
            &["Skins", "Capes"],
            active_tab,
            hovered_tab,
        );

        // Recessed grid well + Ore UI card tiles.
        ore_ui::inset_well(
            batch,
            atlas,
            l.grid_well[0],
            l.grid_well[1],
            l.grid_well[2] - l.grid_well[0],
            l.grid_well[3] - l.grid_well[1],
        );
        let [gx0, gy0, gx1, gy1] = l.grid;
        let columns = Self::grid_columns(l.grid);
        let rows = tiles.len().div_ceil(columns);
        let content_h = rows as f32 * (TILE + TILE_LABEL_H);
        let start = batch.vertices.len();
        for (i, (sprite, uv, label, worn)) in tiles.iter().enumerate() {
            let (col, row) = (i % columns, i / columns);
            let x = gx0 + col as f32 * (TILE + TILE_GAP);
            let y = gy0 + row as f32 * (TILE + TILE_LABEL_H) - self.wardrobe.scroll;
            if y + TILE + TILE_LABEL_H < gy0 || y > gy1 {
                continue;
            }
            let hovered = ore_ui::rect_contains_touch(x, y, TILE, TILE, cursor.0, cursor.1);
            ore_ui::card(batch, atlas, x, y, TILE, TILE, *worn, hovered);
            if let Some(r) = sprite.as_ref().and_then(|s| atlas.sprites.get(s.as_str())) {
                let (du, dv) = (r.u1 - r.u0, r.v1 - r.v0);
                let sub = Rect {
                    u0: r.u0 + du * uv[0],
                    v0: r.v0 + dv * uv[1],
                    u1: r.u0 + du * uv[2],
                    v1: r.v0 + dv * uv[3],
                    ..*r
                };
                let (pw, ph) = if self.wardrobe.tab == Tab::Skins {
                    (TILE - 10.0, TILE - 10.0)
                } else {
                    (18.0, TILE - 10.0)
                };
                batch.rect_uv(x + (TILE - pw) * 0.5, y + 5.0, pw, ph, sub, u32::MAX);
            } else if self.wardrobe.tab == Tab::Capes && i > 0 {
                text(batch, "...", x + TILE * 0.5, y + TILE * 0.5 - 4.0, muted);
            }
            let mut short = label.clone();
            while HudBatch::text_width(atlas, &short) > TILE + 2.0 && short.len() > 3 {
                short.pop();
            }
            text(
                batch,
                &short,
                x + TILE * 0.5,
                y + TILE + 2.0,
                if *worn { white } else { muted },
            );
        }
        let px = |v: f32| (v * batch.scale).max(0.0) as u32;
        batch.blend_since(
            start,
            horizon_client::hud::Blend::Scissor([
                px(l.grid_well[0] + 2.0),
                px(l.grid_well[1] + 2.0),
                px((l.grid_well[2] - l.grid_well[0] - 4.0).max(0.0)),
                px((l.grid_well[3] - l.grid_well[1] - 4.0).max(0.0)),
            ]),
        );
        ore_ui::scrollbar(
            batch,
            atlas,
            l.grid_well[2] - 8.0,
            gy0,
            gy1,
            content_h,
            self.wardrobe.scroll,
            5.0,
        );

        // Action footer buttons (Ore UI).
        let skins_tab = self.wardrobe.tab == Tab::Skins;
        let slim = self
            .wardrobe
            .library
            .worn
            .and_then(|i| self.wardrobe.library.skins.get(i))
            .map(|e| e.slim);
        if skins_tab {
            let b0 = l.buttons[0];
            ore_ui::button(
                batch,
                atlas,
                b0[0],
                b0[1],
                b0[2] - b0[0],
                b0[3] - b0[1],
                "Add Skin",
                ButtonVariant::Primary,
                true,
                inside(b0, cursor),
                false,
            );
            let b1 = l.buttons[1];
            let model = match slim {
                Some(true) => "Slim",
                Some(false) => "Classic",
                None => "Model",
            };
            ore_ui::button(
                batch,
                atlas,
                b1[0],
                b1[1],
                b1[2] - b1[0],
                b1[3] - b1[1],
                model,
                ButtonVariant::Secondary,
                slim.is_some(),
                slim.is_some() && inside(b1, cursor),
                false,
            );
            let b2 = l.buttons[2];
            ore_ui::button(
                batch,
                atlas,
                b2[0],
                b2[1],
                b2[2] - b2[0],
                b2[3] - b2[1],
                "Delete",
                ButtonVariant::Danger,
                slim.is_some(),
                slim.is_some() && inside(b2, cursor),
                false,
            );
        }
        let b3 = l.buttons[3];
        ore_ui::button(
            batch,
            atlas,
            b3[0],
            b3[1],
            b3[2] - b3[0],
            b3[3] - b3[1],
            "Done",
            if skins_tab {
                ButtonVariant::Secondary
            } else {
                ButtonVariant::Primary
            },
            true,
            inside(b3, cursor),
            false,
        );

        let preview = l.preview;
        let figure_size = ((preview[3] - preview[1]) * 0.45).clamp(44.0, 74.0);
        self.draw_player_figure(batch, preview, figure_size);
    }
}
