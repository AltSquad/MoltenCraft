//! Optional on-device converter from Java Edition mods (`.jar` Fabric/Forge/NeoForge/datapacks)
//! and Bedrock Edition add-ons (`.mcpack` / `.mcaddon`) into Horizon content mods (`.hmod`, API 0.2).
//!
//! Converts data/content assets cleanly (blocks, items, recipes, loot tables, tags, structures,
//! textures, models, blockstates, languages) and reports skipped Java bytecode / mixins / Bedrock
//! scripts honestly. Never runs arbitrary code from imported archives.

use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

/// Maximum single entry read into memory (16 MiB) to keep mobile conversion safe.
const MAX_ENTRY_BYTES: u64 = 16 * 1024 * 1024;
/// Reserved namespaces that a Horizon mod may add tags to, never claim as owner.
const RESERVED_NS: [&str; 3] = ["minecraft", "c", "horizon"];

/// Summary returned after converting an imported archive into a `.hmod`.
#[derive(Clone, Debug)]
pub struct ConversionReport {
    pub output_filename: String,
    pub mod_name: String,
    pub blocks: usize,
    pub items: usize,
    pub recipes: usize,
    pub assets: usize,
    pub skipped_code: usize,
    pub source_kind: &'static str,
}

impl ConversionReport {
    pub fn banner(&self) -> String {
        let mut parts = Vec::new();
        if self.blocks > 0 {
            parts.push(format!("{} blk", self.blocks));
        }
        if self.items > 0 {
            parts.push(format!("{} itm", self.items));
        }
        if self.recipes > 0 {
            parts.push(format!("{} rec", self.recipes));
        }
        if parts.is_empty() && self.assets > 0 {
            parts.push(format!("{} assets", self.assets));
        }
        let detail = if parts.is_empty() {
            "assets only".to_owned()
        } else {
            parts.join(", ")
        };
        if self.skipped_code > 0 {
            format!(
                "Converted {} ({}) -> {} ({detail}; {} code/script files skipped)",
                self.mod_name, self.source_kind, self.output_filename, self.skipped_code
            )
        } else {
            format!(
                "Converted {} ({}) -> {} ({detail})",
                self.mod_name, self.source_kind, self.output_filename
            )
        }
    }
}

/// Whether `filename` is a convertible third-party mod/add-on archive (not already `.hmod`).
pub fn is_convertible_mod_file(filename: &str) -> bool {
    let lower = filename.to_ascii_lowercase();
    lower.ends_with(".jar")
        || lower.ends_with(".mcpack")
        || lower.ends_with(".mcaddon")
        || lower.ends_with(".zip")
}

/// Converts a downloaded/imported `.jar`, `.mcpack`, `.mcaddon`, or `.zip` inside `mods_dir`
/// into a Horizon `.hmod` package in the same directory.
pub fn convert_mod_archive(source_path: &Path, mods_dir: &Path) -> Result<ConversionReport, String> {
    let bytes = fs::read(source_path)
        .map_err(|e| format!("Could not read {}: {e}", source_path.display()))?;
    let fallback_stem = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("converted_mod");
    let lower = source_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let (files, report) = if lower.ends_with(".mcpack") || lower.ends_with(".mcaddon") {
        convert_bedrock_bytes(&bytes, fallback_stem)?
    } else {
        // Peek inside ZIP to distinguish Bedrock packs saved as `.zip` from Java `.jar`/datapacks.
        let cursor = Cursor::new(bytes.as_slice());
        let mut zip = ZipArchive::new(cursor).map_err(|e| format!("Invalid archive: {e}"))?;
        if looks_like_horizon_mod(&mut zip) {
            return Err("Archive is already a Horizon .hmod package".into());
        }
        let is_bedrock = looks_like_bedrock(&mut zip);
        drop(zip);
        if is_bedrock {
            convert_bedrock_bytes(&bytes, fallback_stem)?
        } else {
            convert_java_bytes(&bytes, fallback_stem)?
        }
    };

    let out_path = mods_dir.join(&report.output_filename);
    let part_path = mods_dir.join(format!("{}.part", report.output_filename));
    write_hmod_zip(&part_path, &files)?;
    if out_path.exists() {
        let _ = fs::remove_file(&out_path);
    }
    fs::rename(&part_path, &out_path).map_err(|e| {
        let _ = fs::remove_file(&part_path);
        format!("Failed to save {}: {e}", report.output_filename)
    })?;
    Ok(report)
}

fn looks_like_horizon_mod(zip: &mut ZipArchive<Cursor<&[u8]>>) -> bool {
    zip.by_name("horizon-mod.toml").is_ok()
}

fn looks_like_bedrock(zip: &mut ZipArchive<Cursor<&[u8]>>) -> bool {
    for i in 0..zip.len() {
        let Ok(entry) = zip.by_index(i) else {
            continue;
        };
        let Ok(raw_name) = entry.name() else {
            continue;
        };
        let name = raw_name.to_ascii_lowercase();
        if name == "manifest.json"
            || name.ends_with("/manifest.json")
            || name.ends_with(".mcpack")
            || name == "textures/terrain_texture.json"
            || name.ends_with("/textures/terrain_texture.json")
        {
            return true;
        }
    }
    false
}

fn read_zip_entries(bytes: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("Invalid zip: {e}"))?;
    let mut out = BTreeMap::new();
    for i in 0..zip.len() {
        let Ok(entry) = zip.by_index(i) else {
            continue;
        };
        if entry.is_dir() {
            continue;
        }
        let Ok(raw_name) = entry.name() else {
            continue;
        };
        let Some(name) = normalize_zip_path(&raw_name) else {
            continue;
        };
        let mut buf = Vec::new();
        entry
            .take(MAX_ENTRY_BYTES + 1)
            .read_to_end(&mut buf)
            .map_err(|e| format!("Failed reading {name}: {e}"))?;
        if buf.len() as u64 > MAX_ENTRY_BYTES {
            continue;
        }
        out.insert(name, buf);
    }
    Ok(out)
}

fn normalize_zip_path(raw: &str) -> Option<String> {
    let clean = raw.replace('\\', "/");
    let mut parts = Vec::new();
    for seg in clean.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." || seg.contains('\0') {
            return None;
        }
        parts.push(seg);
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn sanitize_mod_id(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_lowercase() || lower.is_ascii_digit() || lower == '_' {
            out.push(lower);
        } else if matches!(lower, '-' | ' ' | '.') && !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
        if out.len() >= 48 {
            break;
        }
    }
    let trimmed = out.trim_matches('_').to_owned();
    if trimmed.is_empty() || RESERVED_NS.contains(&trimmed.as_str()) {
        "converted_mod".to_owned()
    } else {
        trimmed
    }
}

fn sanitize_path_id(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_lowercase()
            || lower.is_ascii_digit()
            || matches!(lower, '_' | '-' | '.' | '/')
        {
            out.push(lower);
        } else if lower == ' ' {
            out.push('_');
        }
    }
    out.trim_matches('/').to_owned()
}

fn is_valid_namespace(ns: &str) -> bool {
    (1..=64).contains(&ns.len())
        && !RESERVED_NS.contains(&ns)
        && ns
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
}

fn infer_block_template(path: &str) -> &'static str {
    let p = path.to_ascii_lowercase();
    if p.contains("stairs") {
        if p.contains("wood") || p.contains("oak") || p.contains("plank") || p.contains("birch") {
            "minecraft:oak_stairs"
        } else {
            "minecraft:stone_stairs"
        }
    } else if p.contains("slab") {
        if p.contains("wood") || p.contains("oak") || p.contains("plank") {
            "minecraft:oak_slab"
        } else {
            "minecraft:stone_slab"
        }
    } else if p.contains("fence_gate") {
        "minecraft:oak_fence_gate"
    } else if p.contains("fence") {
        "minecraft:oak_fence"
    } else if p.contains("wall") {
        "minecraft:cobblestone_wall"
    } else if p.contains("trapdoor") {
        "minecraft:oak_trapdoor"
    } else if p.contains("door") {
        "minecraft:oak_door"
    } else if p.contains("button") {
        "minecraft:stone_button"
    } else if p.contains("pressure_plate") {
        "minecraft:stone_pressure_plate"
    } else if p.contains("glass_pane") || p.contains("pane") {
        "minecraft:glass_pane"
    } else if p.contains("glass") {
        "minecraft:glass"
    } else if p.contains("leaves") {
        "minecraft:oak_leaves"
    } else if p.contains("log") || p.contains("stem") || p.contains("pillar") {
        "minecraft:oak_log"
    } else if p.contains("plank") {
        "minecraft:oak_planks"
    } else if p.contains("ore") {
        "minecraft:iron_ore"
    } else if p.contains("lamp") || p.contains("lantern") || p.contains("glow") || p.contains("light") {
        "minecraft:glowstone"
    } else if p.contains("carpet") {
        "minecraft:white_carpet"
    } else if p.contains("flower") || p.contains("sapling") || p.contains("bush") || p.contains("plant") {
        "minecraft:poppy"
    } else if p.contains("sand") || p.contains("gravel") {
        "minecraft:sand"
    } else if p.contains("dirt") || p.contains("soil") || p.contains("mud") {
        "minecraft:dirt"
    } else if p.contains("metal") || p.contains("iron") || p.contains("steel") || p.contains("copper") || p.contains("gold") || p.contains("block") {
        "minecraft:iron_block"
    } else {
        "minecraft:stone"
    }
}

fn infer_item_template(path: &str) -> &'static str {
    let p = path.to_ascii_lowercase();
    if p.contains("sword") || p.contains("blade") || p.contains("dagger") || p.contains("katana") {
        "minecraft:iron_sword"
    } else if p.contains("pickaxe") || p.contains("paxel") {
        "minecraft:iron_pickaxe"
    } else if p.contains("axe") {
        "minecraft:iron_axe"
    } else if p.contains("shovel") || p.contains("spade") {
        "minecraft:iron_shovel"
    } else if p.contains("hoe") {
        "minecraft:iron_hoe"
    } else if p.contains("helmet") || p.contains("hat") || p.contains("crown") {
        "minecraft:iron_helmet"
    } else if p.contains("chestplate") || p.contains("tunic") {
        "minecraft:iron_chestplate"
    } else if p.contains("leggings") || p.contains("pants") {
        "minecraft:iron_leggings"
    } else if p.contains("boots") || p.contains("shoes") {
        "minecraft:iron_boots"
    } else if p.contains("bow") {
        "minecraft:bow"
    } else if p.contains("apple")
        || p.contains("berry")
        || p.contains("bread")
        || p.contains("cake")
        || p.contains("pie")
        || p.contains("stew")
        || p.contains("soup")
        || p.contains("steak")
        || p.contains("meat")
        || p.contains("cookie")
        || p.contains("candy")
        || p.contains("fruit")
        || p.contains("cheese")
        || p.contains("burger")
        || p.contains("pizza")
        || p.contains("food")
    {
        "minecraft:apple"
    } else {
        "minecraft:diamond"
    }
}

/// Upgrades legacy pre-1.21 Java data-pack folder names to 26.3 singular names.
fn upgrade_java_data_path(path: &str) -> String {
    let Some(rest) = path.strip_prefix("data/") else {
        return path.to_owned();
    };
    let Some((ns, tail)) = rest.split_once('/') else {
        return path.to_owned();
    };
    let upgraded_tail = if let Some(sub) = tail.strip_prefix("recipes/") {
        format!("recipe/{sub}")
    } else if let Some(sub) = tail.strip_prefix("loot_tables/") {
        format!("loot_table/{sub}")
    } else if let Some(sub) = tail.strip_prefix("structures/") {
        format!("structure/{sub}")
    } else if let Some(sub) = tail.strip_prefix("advancements/") {
        format!("advancement/{sub}")
    } else if let Some(sub) = tail.strip_prefix("tags/blocks/") {
        format!("tags/block/{sub}")
    } else if let Some(sub) = tail.strip_prefix("tags/items/") {
        format!("tags/item/{sub}")
    } else if let Some(sub) = tail.strip_prefix("tags/entity_types/") {
        format!("tags/entity_type/{sub}")
    } else if let Some(sub) = tail.strip_prefix("tags/fluids/") {
        format!("tags/fluid/{sub}")
    } else {
        tail.to_owned()
    };
    format!("data/{ns}/{upgraded_tail}")
}

/// Converts a Java `.jar` (Fabric / Quilt / Forge / NeoForge) or datapack `.zip` into `.hmod` entries.
fn convert_java_bytes(
    bytes: &[u8],
    fallback_stem: &str,
) -> Result<(BTreeMap<String, Vec<u8>>, ConversionReport), String> {
    let entries = read_zip_entries(bytes)?;
    let (raw_id, name, version, description, authors) = parse_java_metadata(&entries, fallback_stem);
    let mod_id = sanitize_mod_id(&raw_id);

    let mut out: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut namespaces: BTreeSet<String> = BTreeSet::new();
    let mut block_ids: BTreeSet<(String, String)> = BTreeSet::new();
    let mut item_ids: BTreeSet<(String, String)> = BTreeSet::new();
    let mut existing_items_def: BTreeSet<(String, String)> = BTreeSet::new();
    let mut skipped_code = 0usize;
    let mut recipes = 0usize;
    let mut assets = 0usize;

    for (path, data) in &entries {
        if path.ends_with(".class") || path.contains("mixin") && path.ends_with(".json") {
            skipped_code += 1;
            continue;
        }
        if let Some(rest) = path.strip_prefix("assets/")
            && let Some((ns, sub)) = rest.split_once('/')
        {
            if is_valid_namespace(ns) {
                namespaces.insert(ns.to_owned());
            }
            if let Some(b) = sub
                .strip_prefix("blockstates/")
                .and_then(|s| s.strip_suffix(".json"))
                && is_valid_namespace(ns)
                && !b.contains('/')
            {
                block_ids.insert((ns.to_owned(), b.to_owned()));
            }
            if let Some(it) = sub
                .strip_prefix("models/item/")
                .and_then(|s| s.strip_suffix(".json"))
                && is_valid_namespace(ns)
                && !it.contains('/')
            {
                item_ids.insert((ns.to_owned(), it.to_owned()));
            }
            if let Some(it) = sub
                .strip_prefix("items/")
                .and_then(|s| s.strip_suffix(".json"))
                && is_valid_namespace(ns)
                && !it.contains('/')
            {
                existing_items_def.insert((ns.to_owned(), it.to_owned()));
                item_ids.insert((ns.to_owned(), it.to_owned()));
            }
            out.insert(path.clone(), data.clone());
            assets += 1;
            continue;
        }
        if path.starts_with("data/") {
            let upgraded = upgrade_java_data_path(path);
            if let Some(rest) = upgraded.strip_prefix("data/")
                && let Some((ns, sub)) = rest.split_once('/')
            {
                if is_valid_namespace(ns) {
                    namespaces.insert(ns.to_owned());
                }
                if sub.starts_with("recipe/") && sub.ends_with(".json") {
                    recipes += 1;
                }
            }
            out.insert(upgraded, data.clone());
        }
    }

    // Synthesize Horizon 0.2 block declarations for every discovered blockstate.
    let mut blocks_count = 0usize;
    for (ns, b) in &block_ids {
        let decl_path = format!("data/{ns}/horizon/block/{b}.json");
        if !out.contains_key(&decl_path) {
            let decl = json!({
                "template": infer_block_template(b),
                "item": true
            });
            out.insert(decl_path, decl.to_string().into_bytes());
            blocks_count += 1;
        }
        // Ensure 26.3 `assets/<ns>/items/<b>.json` exists so the block item renders in inventory.
        if !existing_items_def.contains(&(ns.clone(), b.clone())) {
            let item_model = if out.contains_key(&format!("assets/{ns}/models/item/{b}.json")) {
                format!("{ns}:item/{b}")
            } else {
                format!("{ns}:block/{b}")
            };
            let def = json!({
                "model": {
                    "type": "minecraft:model",
                    "model": item_model
                }
            });
            out.insert(format!("assets/{ns}/items/{b}.json"), def.to_string().into_bytes());
            existing_items_def.insert((ns.clone(), b.clone()));
        }
    }

    // Synthesize Horizon 0.2 item declarations for non-block items.
    let mut items_count = 0usize;
    for (ns, it) in &item_ids {
        if block_ids.contains(&(ns.clone(), it.clone())) {
            continue;
        }
        let decl_path = format!("data/{ns}/horizon/item/{it}.json");
        if !out.contains_key(&decl_path) {
            let decl = json!({
                "template": infer_item_template(it)
            });
            out.insert(decl_path, decl.to_string().into_bytes());
            items_count += 1;
        }
        if !existing_items_def.contains(&(ns.clone(), it.clone())) {
            let def = json!({
                "model": {
                    "type": "minecraft:model",
                    "model": format!("{ns}:item/{it}")
                }
            });
            out.insert(format!("assets/{ns}/items/{it}.json"), def.to_string().into_bytes());
        }
    }

    if out.is_empty() {
        return Err(
            "Archive contains no convertible Minecraft assets or data (pure Java code/library mod)"
                .into(),
        );
    }

    let extra_ns: Vec<String> = namespaces
        .into_iter()
        .filter(|ns| ns != &mod_id)
        .collect();
    let manifest_toml = build_manifest_toml(
        &mod_id,
        &name,
        &version,
        &description,
        &authors,
        &extra_ns,
        "Java",
        skipped_code,
    );
    out.insert("horizon-mod.toml".to_owned(), manifest_toml.into_bytes());

    let output_filename = format!("{mod_id}-converted.hmod");
    let report = ConversionReport {
        output_filename,
        mod_name: name,
        blocks: blocks_count,
        items: items_count,
        recipes,
        assets,
        skipped_code,
        source_kind: "Java",
    };
    Ok((out, report))
}

fn parse_java_metadata(
    entries: &BTreeMap<String, Vec<u8>>,
    fallback_stem: &str,
) -> (String, String, String, String, Vec<String>) {
    // 1. Fabric / Quilt (`fabric.mod.json`)
    if let Some(raw) = entries.get("fabric.mod.json")
        && let Ok(val) = serde_json::from_slice::<Value>(raw)
    {
        let id = val
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or(fallback_stem)
            .to_owned();
        let name = val
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(&id)
            .to_owned();
        let version = val
            .get("version")
            .and_then(Value::as_str)
            .unwrap_or("1.0.0")
            .to_owned();
        let desc = val
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let authors = val
            .get("authors")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|a| {
                        a.as_str()
                            .or_else(|| a.get("name").and_then(Value::as_str))
                            .map(str::to_owned)
                    })
                    .collect()
            })
            .unwrap_or_default();
        return (id, name, version, desc, authors);
    }

    // 2. Forge / NeoForge (`META-INF/neoforge.mods.toml` or `META-INF/mods.toml`)
    for toml_path in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Some(raw) = entries.get(toml_path)
            && let Ok(text) = std::str::from_utf8(raw)
            && let Some(meta) = parse_forge_mods_toml(text, fallback_stem)
        {
            return meta;
        }
    }

    // 3. Datapack / fallback (`pack.mcmeta`)
    let desc = entries
        .get("pack.mcmeta")
        .and_then(|raw| serde_json::from_slice::<Value>(raw).ok())
        .and_then(|v| {
            v.pointer("/pack/description")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_default();
    (
        fallback_stem.to_owned(),
        fallback_stem.to_owned(),
        "1.0.0".to_owned(),
        desc,
        Vec::new(),
    )
}

/// Lightweight parser for the first `[[mods]]` section in Forge/NeoForge `mods.toml`.
fn parse_forge_mods_toml(
    text: &str,
    fallback_stem: &str,
) -> Option<(String, String, String, String, Vec<String>)> {
    let mut in_mods = false;
    let mut id: Option<String> = None;
    let mut name: Option<String> = None;
    let mut version: Option<String> = None;
    let mut desc = String::new();
    let mut authors = Vec::new();
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with("[[") || line.starts_with('[') {
            if in_mods && id.is_some() {
                break;
            }
            in_mods = line.starts_with("[[mods]]");
            continue;
        }
        if !in_mods {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .trim()
            .to_owned();
        if val.is_empty() {
            continue;
        }
        match key {
            "modId" => id = Some(val),
            "displayName" => name = Some(val),
            "version" if !val.contains("${") => version = Some(val),
            "description" => desc = val,
            "authors" => {
                authors = val
                    .split(',')
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            _ => {}
        }
    }
    let id = id.unwrap_or_else(|| fallback_stem.to_owned());
    let name = name.unwrap_or_else(|| id.clone());
    let version = version.unwrap_or_else(|| "1.0.0".to_owned());
    Some((id, name, version, desc, authors))
}

/// Converts a Bedrock `.mcpack` or `.mcaddon` (including nested `.mcpack` zips) into `.hmod` entries.
fn convert_bedrock_bytes(
    bytes: &[u8],
    fallback_stem: &str,
) -> Result<(BTreeMap<String, Vec<u8>>, ConversionReport), String> {
    let top_entries = read_zip_entries(bytes)?;
    // Flatten nested `.mcpack`/`.zip` files inside `.mcaddon`, plus subdirectories holding `manifest.json`.
    let mut packs: Vec<BTreeMap<String, Vec<u8>>> = Vec::new();
    let mut loose: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for (path, data) in top_entries {
        let lower = path.to_ascii_lowercase();
        if lower.ends_with(".mcpack") || lower.ends_with(".zip") {
            if let Ok(inner) = read_zip_entries(&data) {
                packs.push(inner);
            }
        } else {
            loose.insert(path, data);
        }
    }
    if !loose.is_empty() {
        // Split top-level folders if `.mcaddon` unpacked BP/ and RP/ side by side.
        let mut by_root: BTreeMap<String, BTreeMap<String, Vec<u8>>> = BTreeMap::new();
        let has_root_manifest = loose.contains_key("manifest.json");
        if has_root_manifest {
            packs.push(loose);
        } else {
            for (path, data) in loose {
                if let Some((prefix, rest)) = path.split_once('/') {
                    by_root
                        .entry(prefix.to_owned())
                        .or_default()
                        .insert(rest.to_owned(), data);
                } else {
                    by_root
                        .entry(String::new())
                        .or_default()
                        .insert(path, data);
                }
            }
            for (_, sub) in by_root {
                packs.push(sub);
            }
        }
    }

    let mut mod_name = fallback_stem.to_owned();
    let mut mod_version = "1.0.0".to_owned();
    let mut mod_desc = String::new();
    let mut terrain_textures: BTreeMap<String, String> = BTreeMap::new();
    let mut item_textures: BTreeMap<String, String> = BTreeMap::new();
    let mut all_textures: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut raw_blocks: Vec<Vec<u8>> = Vec::new();
    let mut raw_items: Vec<Vec<u8>> = Vec::new();
    let mut raw_recipes: Vec<(String, Vec<u8>)> = Vec::new();
    let mut raw_langs: Vec<String> = Vec::new();
    let mut skipped_code = 0usize;

    for pack in &packs {
        if let Some(raw) = pack.get("manifest.json")
            && let Ok(val) = parse_lenient_json(raw)
            && let Some(header) = val.get("header")
        {
            if let Some(n) = header.get("name").and_then(Value::as_str)
                && !n.trim().is_empty()
                && mod_name == fallback_stem
            {
                mod_name = strip_mc_formatting(n);
            }
            if let Some(d) = header.get("description").and_then(Value::as_str)
                && mod_desc.is_empty()
            {
                mod_desc = strip_mc_formatting(d);
            }
            if let Some(arr) = header.get("version").and_then(Value::as_array) {
                let nums: Vec<String> = arr
                    .iter()
                    .filter_map(|v| v.as_u64().map(|n| n.to_string()))
                    .collect();
                if !nums.is_empty() {
                    mod_version = nums.join(".");
                }
            }
        }

        if let Some(raw) = pack.get("textures/terrain_texture.json") {
            parse_bedrock_texture_atlas(raw, &mut terrain_textures);
        }
        if let Some(raw) = pack.get("textures/item_texture.json") {
            parse_bedrock_texture_atlas(raw, &mut item_textures);
        }

        for (path, data) in pack {
            let lower = path.to_ascii_lowercase();
            if lower.starts_with("scripts/")
                || lower.ends_with(".js")
                || lower.ends_with(".ts")
                || lower.starts_with("entities/")
                || lower.starts_with("animation_controllers/")
            {
                skipped_code += 1;
            } else if lower.starts_with("blocks/") && lower.ends_with(".json") {
                raw_blocks.push(data.clone());
            } else if lower.starts_with("items/") && lower.ends_with(".json") {
                raw_items.push(data.clone());
            } else if lower.starts_with("recipes/") && lower.ends_with(".json") {
                raw_recipes.push((path.clone(), data.clone()));
            } else if lower.starts_with("textures/") && lower.ends_with(".png") {
                let key = lower.trim_end_matches(".png").to_owned();
                all_textures.insert(key, data.clone());
            } else if lower.ends_with("en_us.lang")
                && let Ok(text) = std::str::from_utf8(data)
            {
                raw_langs.push(text.to_owned());
            }
        }
    }

    let mod_id = sanitize_mod_id(&mod_name);
    let mut out: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut namespaces: BTreeSet<String> = BTreeSet::new();
    let mut blocks_count = 0usize;
    let mut items_count = 0usize;
    let mut recipes_count = 0usize;
    let mut assets_count = 0usize;

    // Copy Bedrock textures into Horizon's `assets/<mod_id>/textures/{block,item}/...`
    for (tex_key, png) in &all_textures {
        let dest = if let Some(rest) = tex_key.strip_prefix("textures/blocks/") {
            format!("assets/{mod_id}/textures/block/{rest}.png")
        } else if let Some(rest) = tex_key.strip_prefix("textures/items/") {
            format!("assets/{mod_id}/textures/item/{rest}.png")
        } else if let Some(rest) = tex_key.strip_prefix("textures/") {
            format!("assets/{mod_id}/textures/{rest}.png")
        } else {
            continue;
        };
        out.insert(dest, png.clone());
        assets_count += 1;
    }

    // Convert Bedrock blocks -> Horizon block declarations + blockstate + cube_all model + item model.
    for raw in &raw_blocks {
        let Ok(val) = parse_lenient_json(raw) else {
            continue;
        };
        let Some(blk) = val.get("minecraft:block") else {
            continue;
        };
        let Some(ident) = blk
            .pointer("/description/identifier")
            .and_then(Value::as_str)
        else {
            continue;
        };
        let (ns, name) = split_bedrock_ident(ident, &mod_id);
        if name.is_empty() {
            continue;
        }
        if is_valid_namespace(&ns) {
            namespaces.insert(ns.clone());
        }
        let comps = blk.get("components");
        let mut props = Map::new();
        if let Some(h) = comps
            .and_then(|c| c.get("minecraft:destructible_by_mining"))
            .and_then(|v| {
                v.as_f64()
                    .or_else(|| v.get("seconds_to_destroy").and_then(Value::as_f64))
            })
        {
            props.insert("hardness".into(), json!(h as f32));
        }
        if let Some(l) = comps
            .and_then(|c| c.get("minecraft:light_emission"))
            .and_then(Value::as_u64)
        {
            props.insert("light".into(), json!(l.min(15) as u8));
        }
        let mut decl = Map::new();
        decl.insert("template".into(), json!(infer_block_template(&name)));
        if !props.is_empty() {
            decl.insert("properties".into(), Value::Object(props));
        }
        decl.insert("item".into(), json!(true));
        out.insert(
            format!("data/{ns}/horizon/block/{name}.json"),
            Value::Object(decl).to_string().into_bytes(),
        );

        // Resolve texture name from `minecraft:material_instances` -> `terrain_texture.json`.
        let tex_short = comps
            .and_then(|c| c.pointer("/minecraft:material_instances/*/texture"))
            .and_then(Value::as_str)
            .or_else(|| {
                comps
                    .and_then(|c| c.get("minecraft:material_instances"))
                    .and_then(Value::as_object)
                    .and_then(|m| {
                        m.values()
                            .find_map(|v| v.get("texture").and_then(Value::as_str))
                    })
            })
            .unwrap_or(&name);
        let tex_ref = resolve_bedrock_tex_ref(tex_short, &terrain_textures, &mod_id, "block", &name);
        let bs = json!({
            "variants": { "": { "model": format!("{ns}:block/{name}") } }
        });
        let model = json!({
            "parent": "minecraft:block/cube_all",
            "textures": { "all": tex_ref }
        });
        let item_def = json!({
            "model": { "type": "minecraft:model", "model": format!("{ns}:block/{name}") }
        });
        out.insert(format!("assets/{ns}/blockstates/{name}.json"), bs.to_string().into_bytes());
        out.insert(format!("assets/{ns}/models/block/{name}.json"), model.to_string().into_bytes());
        out.insert(format!("assets/{ns}/items/{name}.json"), item_def.to_string().into_bytes());
        blocks_count += 1;
    }

    // Convert Bedrock items -> Horizon item declarations + generated item model.
    for raw in &raw_items {
        let Ok(val) = parse_lenient_json(raw) else {
            continue;
        };
        let Some(itm) = val.get("minecraft:item") else {
            continue;
        };
        let Some(ident) = itm
            .pointer("/description/identifier")
            .and_then(Value::as_str)
        else {
            continue;
        };
        let (ns, name) = split_bedrock_ident(ident, &mod_id);
        if name.is_empty() {
            continue;
        }
        if is_valid_namespace(&ns) {
            namespaces.insert(ns.clone());
        }
        let comps = itm.get("components");
        let mut decl = Map::new();
        let is_food = comps.and_then(|c| c.get("minecraft:food")).is_some();
        decl.insert(
            "template".into(),
            json!(if is_food {
                "minecraft:apple"
            } else {
                infer_item_template(&name)
            }),
        );
        if let Some(max_stack) = comps
            .and_then(|c| c.get("minecraft:max_stack_size"))
            .and_then(Value::as_u64)
        {
            decl.insert("max_stack_size".into(), json!(max_stack.clamp(1, 99) as u8));
        }
        out.insert(
            format!("data/{ns}/horizon/item/{name}.json"),
            Value::Object(decl).to_string().into_bytes(),
        );

        let icon_short = comps
            .and_then(|c| c.get("minecraft:icon"))
            .and_then(|v| {
                v.as_str()
                    .or_else(|| v.pointer("/textures/default").and_then(Value::as_str))
                    .or_else(|| v.get("texture").and_then(Value::as_str))
            })
            .unwrap_or(&name);
        let tex_ref = resolve_bedrock_tex_ref(icon_short, &item_textures, &mod_id, "item", &name);
        let model = json!({
            "parent": "minecraft:item/generated",
            "textures": { "layer0": tex_ref }
        });
        let item_def = json!({
            "model": { "type": "minecraft:model", "model": format!("{ns}:item/{name}") }
        });
        out.insert(format!("assets/{ns}/models/item/{name}.json"), model.to_string().into_bytes());
        out.insert(format!("assets/{ns}/items/{name}.json"), item_def.to_string().into_bytes());
        items_count += 1;
    }

    // Convert Bedrock shaped/shapeless/furnace recipes into 26.3 JSON recipes.
    for (idx, (path, raw)) in raw_recipes.iter().enumerate() {
        let Ok(val) = parse_lenient_json(raw) else {
            continue;
        };
        let stem = Path::new(path)
            .file_stem()
            .and_then(|s| s.to_str())
            .map(sanitize_path_id)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("recipe_{idx}"));
        if let Some(converted) = convert_bedrock_recipe(&val) {
            out.insert(
                format!("data/{mod_id}/recipe/{stem}.json"),
                converted.to_string().into_bytes(),
            );
            recipes_count += 1;
        }
    }

    // Convert Bedrock `en_US.lang` -> Java/Horizon `assets/<mod_id>/lang/en_us.json`.
    let mut lang_map = Map::new();
    for text in &raw_langs {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = strip_mc_formatting(v.split('#').next().unwrap_or(v).trim());
            if let Some(rest) = key
                .strip_prefix("tile.")
                .and_then(|s| s.strip_suffix(".name"))
            {
                let (ns, name) = split_bedrock_ident(rest, &mod_id);
                lang_map.insert(format!("block.{ns}.{name}"), Value::String(val));
            } else if let Some(rest) = key
                .strip_prefix("item.")
                .and_then(|s| s.strip_suffix(".name"))
            {
                let (ns, name) = split_bedrock_ident(rest, &mod_id);
                lang_map.insert(format!("item.{ns}.{name}"), Value::String(val));
            }
        }
    }
    if !lang_map.is_empty() {
        out.insert(
            format!("assets/{mod_id}/lang/en_us.json"),
            Value::Object(lang_map).to_string().into_bytes(),
        );
    }

    if blocks_count == 0 && items_count == 0 && recipes_count == 0 && assets_count == 0 {
        return Err(
            "Bedrock archive contains no convertible blocks, items, recipes, or textures".into(),
        );
    }

    let extra_ns: Vec<String> = namespaces
        .into_iter()
        .filter(|ns| ns != &mod_id)
        .collect();
    let manifest_toml = build_manifest_toml(
        &mod_id,
        &mod_name,
        &mod_version,
        &mod_desc,
        &[],
        &extra_ns,
        "Bedrock",
        skipped_code,
    );
    out.insert("horizon-mod.toml".to_owned(), manifest_toml.into_bytes());

    let output_filename = format!("{mod_id}-converted.hmod");
    let report = ConversionReport {
        output_filename,
        mod_name,
        blocks: blocks_count,
        items: items_count,
        recipes: recipes_count,
        assets: assets_count,
        skipped_code,
        source_kind: "Bedrock",
    };
    Ok((out, report))
}

fn split_bedrock_ident(ident: &str, default_ns: &str) -> (String, String) {
    if let Some((ns, name)) = ident.split_once(':') {
        let clean_ns = sanitize_mod_id(ns);
        let clean_name = sanitize_path_id(name);
        (
            if RESERVED_NS.contains(&clean_ns.as_str()) {
                default_ns.to_owned()
            } else {
                clean_ns
            },
            clean_name,
        )
    } else {
        (default_ns.to_owned(), sanitize_path_id(ident))
    }
}

fn parse_bedrock_texture_atlas(raw: &[u8], out: &mut BTreeMap<String, String>) {
    let Ok(val) = parse_lenient_json(raw) else {
        return;
    };
    let Some(data) = val.get("texture_data").and_then(Value::as_object) else {
        return;
    };
    for (short, entry) in data {
        let tex = entry.get("textures").and_then(|t| {
            t.as_str().or_else(|| {
                t.as_array()
                    .and_then(|arr| arr.first())
                    .and_then(|v| v.as_str().or_else(|| v.get("path").and_then(Value::as_str)))
            })
        });
        if let Some(t) = tex {
            out.insert(short.clone(), t.to_owned());
        }
    }
}

fn resolve_bedrock_tex_ref(
    short: &str,
    atlas: &BTreeMap<String, String>,
    mod_id: &str,
    kind: &str,
    fallback_name: &str,
) -> String {
    let raw = atlas.get(short).map(String::as_str).unwrap_or(short);
    let clean = raw
        .trim_start_matches("textures/blocks/")
        .trim_start_matches("textures/items/")
        .trim_start_matches("textures/")
        .trim_end_matches(".png");
    let clean = if clean.is_empty() {
        fallback_name
    } else {
        clean
    };
    format!("{mod_id}:{kind}/{clean}")
}

fn convert_bedrock_recipe(val: &Value) -> Option<Value> {
    if let Some(shaped) = val.get("minecraft:recipe_shaped") {
        let pattern = shaped.get("pattern")?.as_array()?;
        let key_obj = shaped.get("key")?.as_object()?;
        let mut out_key = Map::new();
        for (k, v) in key_obj {
            if let Some(item) = v.get("item").and_then(Value::as_str) {
                out_key.insert(k.clone(), json!(item));
            }
        }
        let result = shaped.get("result")?;
        let res_id = result
            .get("item")
            .and_then(Value::as_str)
            .or_else(|| result.as_array()?.first()?.get("item")?.as_str())?;
        let count = result.get("count").and_then(Value::as_u64).unwrap_or(1);
        return Some(json!({
            "type": "minecraft:crafting_shaped",
            "pattern": pattern,
            "key": out_key,
            "result": { "id": res_id, "count": count }
        }));
    }
    if let Some(shapeless) = val.get("minecraft:recipe_shapeless") {
        let ings = shapeless.get("ingredients")?.as_array()?;
        let out_ings: Vec<Value> = ings
            .iter()
            .filter_map(|v| v.get("item").and_then(Value::as_str).map(|s| json!(s)))
            .collect();
        if out_ings.is_empty() {
            return None;
        }
        let result = shapeless.get("result")?;
        let res_id = result.get("item").and_then(Value::as_str)?;
        let count = result.get("count").and_then(Value::as_u64).unwrap_or(1);
        return Some(json!({
            "type": "minecraft:crafting_shapeless",
            "ingredients": out_ings,
            "result": { "id": res_id, "count": count }
        }));
    }
    if let Some(furnace) = val.get("minecraft:recipe_furnace") {
        let input = furnace
            .get("input")
            .and_then(|v| v.as_str().or_else(|| v.get("item")?.as_str()))?;
        let output = furnace
            .get("output")
            .and_then(|v| v.as_str().or_else(|| v.get("item")?.as_str()))?;
        return Some(json!({
            "type": "minecraft:smelting",
            "ingredient": input,
            "result": { "id": output },
            "experience": 0.1,
            "cookingtime": 200
        }));
    }
    None
}

/// Strips `//` comments and BOM that Bedrock JSON files commonly include.
fn parse_lenient_json(raw: &[u8]) -> Result<Value, serde_json::Error> {
    let text = String::from_utf8_lossy(raw);
    let text = text.trim_start_matches('\u{feff}');
    if let Ok(v) = serde_json::from_str(text) {
        return Ok(v);
    }
    let stripped: String = text
        .lines()
        .map(|l| {
            // Strip `//` only outside quotes.
            let mut in_str = false;
            let mut esc = false;
            let bytes = l.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                let b = bytes[i];
                if esc {
                    esc = false;
                } else if b == b'\\' && in_str {
                    esc = true;
                } else if b == b'"' {
                    in_str = !in_str;
                } else if !in_str && b == b'/' && bytes.get(i + 1) == Some(&b'/') {
                    return &l[..i];
                }
                i += 1;
            }
            l
        })
        .collect::<Vec<_>>()
        .join("\n");
    serde_json::from_str(&stripped)
}

fn strip_mc_formatting(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            let _ = chars.next();
        } else {
            out.push(c);
        }
    }
    out.trim().to_owned()
}

#[allow(clippy::too_many_arguments)]
fn build_manifest_toml(
    id: &str,
    name: &str,
    version: &str,
    description: &str,
    authors: &[String],
    extra_namespaces: &[String],
    source_kind: &str,
    skipped_code: usize,
) -> String {
    let esc = |s: &str| {
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', " ")
            .replace('\r', "")
    };
    let mut desc = description.trim().to_owned();
    let note = if skipped_code > 0 {
        format!("Converted from {source_kind} ({skipped_code} code/script files skipped).")
    } else {
        format!("Converted from {source_kind}.")
    };
    if desc.is_empty() {
        desc = note;
    } else {
        desc = format!("{desc} [{note}]");
    }
    let mut toml = format!(
        "id = \"{}\"\nname = \"{}\"\nversion = \"{}\"\napi = \"0.2\"\nside = \"both\"\ncapabilities = [\"registries\"]\ndescription = \"{}\"\n",
        esc(id),
        esc(name),
        esc(version),
        esc(&desc),
    );
    if !authors.is_empty() {
        let list: Vec<String> = authors.iter().map(|a| format!("\"{}\"", esc(a))).collect();
        toml.push_str(&format!("authors = [{}]\n", list.join(", ")));
    }
    if !extra_namespaces.is_empty() {
        let list: Vec<String> = extra_namespaces
            .iter()
            .map(|n| format!("\"{}\"", esc(n)))
            .collect();
        toml.push_str(&format!("namespaces = [{}]\n", list.join(", ")));
    }
    toml
}

fn write_hmod_zip(path: &Path, files: &BTreeMap<String, Vec<u8>>) -> Result<(), String> {
    let file = fs::File::create(path).map_err(|e| format!("Could not create {}: {e}", path.display()))?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, data) in files {
        zip.start_file(name, opts)
            .map_err(|e| format!("Zip write {name}: {e}"))?;
        zip.write_all(data)
            .map_err(|e| format!("Zip write {name}: {e}"))?;
    }
    zip.finish().map_err(|e| format!("Zip finish: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut zip = ZipWriter::new(&mut cursor);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            for (name, data) in entries {
                zip.start_file(*name, opts).unwrap();
                zip.write_all(data).unwrap();
            }
            zip.finish().unwrap();
        }
        cursor.into_inner()
    }

    #[test]
    fn converts_java_fabric_content_jar_into_valid_hmod() {
        let jar = make_zip(&[
            (
                "fabric.mod.json",
                br#"{"id":"ruby-craft","name":"Ruby Craft","version":"1.2.0","description":"Adds ruby blocks"}"#,
            ),
            (
                "assets/ruby_craft/blockstates/ruby_ore.json",
                br#"{"variants":{"":{"model":"ruby_craft:block/ruby_ore"}}}"#,
            ),
            (
                "assets/ruby_craft/models/item/ruby_sword.json",
                br#"{"parent":"minecraft:item/handheld"}"#,
            ),
            (
                "data/ruby_craft/recipes/ruby_sword.json",
                br#"{"type":"minecraft:crafting_shaped"}"#,
            ),
            ("com/example/RubyMod.class", b"\xCA\xFE\xBA\xBE"),
        ]);
        let (files, report) = convert_java_bytes(&jar, "ruby").unwrap();
        assert_eq!(report.blocks, 1);
        assert_eq!(report.items, 1);
        assert_eq!(report.recipes, 1);
        assert_eq!(report.skipped_code, 1);
        assert!(files.contains_key("horizon-mod.toml"));
        assert!(files.contains_key("data/ruby_craft/horizon/block/ruby_ore.json"));
        assert!(files.contains_key("data/ruby_craft/horizon/item/ruby_sword.json"));
        assert!(files.contains_key("data/ruby_craft/recipe/ruby_sword.json"));
        assert!(files.contains_key("assets/ruby_craft/items/ruby_ore.json"));
        assert!(files.contains_key("assets/ruby_craft/items/ruby_sword.json"));
        let manifest_str = std::str::from_utf8(&files["horizon-mod.toml"]).unwrap();
        let _ = manifest_str; // validated below
        assert_eq!(parsed.id, "ruby_craft");
        assert_eq!(parsed.api, "0.2");
    }

    #[test]
    fn converts_bedrock_mcpack_into_valid_hmod() {
        let pack = make_zip(&[
            (
                "manifest.json",
                br#"{"header":{"name":"Crystal Pack","description":"Bedrock crystals","version":[1,0,0]}}"#,
            ),
            (
                "blocks/crystal_lamp.json",
                br#"{"minecraft:block":{"description":{"identifier":"crystal:crystal_lamp"},"components":{"minecraft:light_emission":14,"minecraft:destructible_by_mining":{"seconds_to_destroy":2.0}}}}"#,
            ),
            (
                "items/crystal_apple.json",
                br#"{"minecraft:item":{"description":{"identifier":"crystal:crystal_apple"},"components":{"minecraft:max_stack_size":16,"minecraft:food":{}}}}"#,
            ),
            (
                "texts/en_US.lang",
                b"tile.crystal:crystal_lamp.name=Crystal Lamp\nitem.crystal:crystal_apple.name=Crystal Apple\n",
            ),
            ("scripts/main.js", b"console.log('hi');"),
        ]);
        let (files, report) = convert_bedrock_bytes(&pack, "crystal").unwrap();
        assert_eq!(report.blocks, 1);
        assert_eq!(report.items, 1);
        assert_eq!(report.skipped_code, 1);
        assert!(files.contains_key("data/crystal/horizon/block/crystal_lamp.json"));
        assert!(files.contains_key("data/crystal/horizon/item/crystal_apple.json"));
        assert!(files.contains_key("assets/crystal_pack/lang/en_us.json"));
        let manifest_str = std::str::from_utf8(&files["horizon-mod.toml"]).unwrap();
        let _ = manifest_str; // validated below
        assert_eq!(parsed.id, "crystal_pack");
        assert_eq!(parsed.namespaces, vec!["crystal".to_owned()]);
    }
}
