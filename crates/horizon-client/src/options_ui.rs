//! The options screens: OptionsScreen, Video Settings, Music & Sounds,
//! Controls, Key Binds, Mouse Settings, Chat Settings, Accessibility,
//! Language and Resource Packs, laid out like vanilla's HeaderAndFooter /
//! OptionsList screens and drawn with the shared widgets.
use std::time::Instant;

pub use crate::settings::Opt;

use crate::{
    gamepad::{self, GlyphStyle},
    hud::{HudAtlas, HudBatch, rgba},
    keybinds::{self, CATEGORIES, KeyBinds, MAPPINGS},
    lang::{self, LanguageInfo},
    online_catalog::{CatalogItem, CatalogKind, CatalogState},
    ore_ui,
    settings::{SOUND_SOURCES, Settings},
    text::{self, Style, Text},
    ui,
};

fn format_catalog_size(bytes: u64) -> String {
    if bytes == 0 {
        String::new()
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0_f64 * 1024.0_f64))
    } else if bytes >= 1024 {
        format!("{} KB", (bytes + 512) / 1024)
    } else {
        format!("{bytes} B")
    }
}

fn format_download_status(item_id: &str, done: u64, total: u64) -> (String, f32) {
    if total > 0 {
        let frac = (done as f64 / total as f64).clamp(0.0_f64, 1.0_f64) as f32;
        let pct = (frac * 100.0_f32).round() as u32;
        let done_str = format_catalog_size(done);
        let total_str = format_catalog_size(total);
        (
            format!("Downloading {item_id}... {done_str} / {total_str} ({pct}%)"),
            frac,
        )
    } else if done > 0 {
        (
            format!("Downloading {item_id}... {}", format_catalog_size(done)),
            0.25_f32,
        )
    } else {
        (format!("Downloading {item_id}..."), 0.0_f32)
    }
}

fn tr(key: &str) -> Text {
    Text::translate(key, &[])
}
fn generic(caption: &str, value: Text) -> Text {
    Text::translate("options.generic_value", &[tr(caption), value])
}
fn percent(caption: &str, value: f32) -> Text {
    Text::translate(
        "options.percent_value",
        &[
            tr(caption),
            Text::literal(((f64::from(value) * 100.0) as i32).to_string()),
        ],
    )
}
fn on_off(v: bool) -> Text {
    tr(if v { "options.on" } else { "options.off" })
}
fn chat_px(caption: &str, px: f32) -> Text {
    Text::translate(
        "options.pixel_value",
        &[tr(caption), Text::literal((px as i32).to_string())],
    )
}
pub(crate) enum Kind {
    /// Slider position 0..1.
    Slider(f32),
    Cycle,
}
/// The Accessibility Settings page:
/// `AccessibilityOptionsScreen.options`, with the Controls link inserted separately.
pub(crate) const ACCESSIBILITY_OPTIONS: &[Opt] = &[
    Opt::Narrator,
    Opt::ShowSubtitles,
    Opt::HighContrast,
    Opt::MenuBlur,
    Opt::TextBackgroundOpacity,
    Opt::TextBackground,
    Opt::ChatOpacity,
    Opt::ChatLineSpacing,
    Opt::ChatDelay,
    Opt::NotificationDisplayTime,
    Opt::ViewBobbing,
    Opt::DistortionEffects,
    Opt::FovEffects,
    Opt::DarknessPulsing,
    Opt::DamageTilt,
    Opt::GlintSpeed,
    Opt::GlintStrength,
    Opt::HideLightningFlashes,
    Opt::MonochromeLogo,
    Opt::PanoramaSpeed,
    Opt::HideSplashTexts,
    Opt::NarratorHotkey,
    Opt::RotateWithMinecarts,
    Opt::HighContrastBlockOutlines,
];

/// `MouseSettingsScreen.options` in Java Edition 26.3, in vanilla order.
pub(crate) const MOUSE_OPTIONS: &[Opt] = &[
    Opt::Sensitivity,
    Opt::WheelSensitivity,
    Opt::DiscreteScroll,
    Opt::InvertX,
    Opt::InvertY,
    Opt::AllowCursorChanges,
];

impl Opt {
    /// Keep controls visible while their underlying systems are still missing.
    pub(crate) fn available(self) -> bool {
        !matches!(
            self,
            Opt::Narrator
                | Opt::NarratorHotkey
                | Opt::ChatDelay
                // Stored, but there are no blocked players, signed chat or
                // chat drafts yet.
                | Opt::HideMatchedNames
                | Opt::OnlySecureChat
                | Opt::SaveChatDrafts
                | Opt::DistortionEffects
                | Opt::MonochromeLogo
                | Opt::RotateWithMinecarts
                // Saved, but nothing in rendering reads them yet.
                | Opt::ChunkFade
                | Opt::ImprovedTransparency
                | Opt::ChunkBuilder
        )
    }
    fn file_key(self) -> Option<&'static str> {
        Some(match self {
            Opt::Narrator => "narrator",
            Opt::TextBackground => "backgroundForChatOnly",
            Opt::ChatDelay => "chatDelay",
            Opt::HideMatchedNames => "hideMatchedNames",
            Opt::OnlySecureChat => "onlyShowSecureChat",
            Opt::SaveChatDrafts => "saveChatDrafts",
            Opt::DistortionEffects => "screenEffectScale",
            Opt::FovEffects => "fovEffectScale",
            Opt::DarknessPulsing => "darknessEffectScale",
            Opt::DamageTilt => "damageTiltStrength",
            Opt::GlintSpeed => "glintSpeed",
            Opt::GlintStrength => "glintStrength",
            Opt::HideLightningFlashes => "hideLightningFlashes",
            Opt::MonochromeLogo => "darkMojangStudiosBackground",
            Opt::PanoramaSpeed => "panoramaScrollSpeed",
            Opt::HideSplashTexts => "hideSplashTexts",
            Opt::NarratorHotkey => "narratorHotkey",
            Opt::RotateWithMinecarts => "rotateWithMinecart",
            Opt::HighContrastBlockOutlines => "highContrastBlockOutline",
            Opt::MusicFrequency => "musicFrequency",
            _ => return None,
        })
    }

    pub(crate) fn caption(self) -> &'static str {
        match self {
            Opt::Fov => "options.fov",
            Opt::RenderDistance => "options.renderDistance",
            Opt::SimulationDistance => "options.simulationDistance",
            Opt::Sensitivity => "options.sensitivity",
            Opt::WheelSensitivity => "options.mouseWheelSensitivity",
            Opt::InvertX => "options.invertMouseX",
            Opt::InvertY => "options.invertMouseY",
            Opt::DiscreteScroll => "options.discrete_mouse_scroll",
            Opt::AllowCursorChanges => "options.allowCursorChanges",
            Opt::Volume(_) => "soundCategory.master",
            Opt::GuiScale => "options.guiScale",
            Opt::ViewBobbing => "options.viewBobbing",
            Opt::Gamma => "options.gamma",
            Opt::MaxFps => "options.framerateLimit",
            Opt::Vsync => "options.vsync",
            Opt::Fullscreen => "options.fullscreen",
            Opt::SmoothLighting => "options.ao",
            Opt::Clouds => "options.renderClouds",
            Opt::CloudRange => "options.renderCloudsDistance",
            Opt::Particles => "options.particles",
            Opt::EntityDistance => "options.entityDistanceScaling",
            Opt::EntityShadows => "options.entityShadows",
            Opt::BiomeBlend => "options.biomeBlendRadius",
            Opt::Preset => "options.graphics.preset",
            Opt::Mipmaps => "options.mipmapLevels",
            Opt::WeatherRadius => "options.weatherRadius",
            Opt::ChunkFade => "options.chunkFade",
            Opt::Vignette => "options.vignette",
            Opt::Autosave => "options.autosaveIndicator",
            Opt::CutoutLeaves => "options.cutoutLeaves",
            Opt::ImprovedTransparency => "options.improvedTransparency",
            Opt::AttackIndicator => "options.attackIndicator",
            Opt::InactivityFps => "options.inactivityFpsLimit",
            Opt::ChunkBuilder => "options.prioritizeChunkUpdates",
            Opt::MenuBlur => "options.accessibility.menu_background_blurriness",
            Opt::ToggleCrouch => "key.sneak",
            Opt::ToggleSprint => "key.sprint",
            Opt::AutoJump => "options.autoJump",
            Opt::ChatVisibility => "options.chat.visibility",
            Opt::ChatColors => "options.chat.color",
            Opt::ChatLinks => "options.chat.links",
            Opt::ChatLinksPrompt => "options.chat.links.prompt",
            Opt::ChatOpacity => "options.chat.opacity",
            Opt::TextBackgroundOpacity => "options.accessibility.text_background_opacity",
            Opt::ChatScale => "options.chat.scale",
            Opt::ChatWidth => "options.chat.width",
            Opt::ChatHeightFocused => "options.chat.height.focused",
            Opt::ChatHeightUnfocused => "options.chat.height.unfocused",
            Opt::ChatLineSpacing => "options.chat.line_spacing",
            Opt::AutoSuggestions => "options.autoSuggestCommands",
            Opt::HideMatchedNames => "options.hideMatchedNames",
            Opt::OnlySecureChat => "options.onlyShowSecureChat",
            Opt::SaveChatDrafts => "options.chat.drafts",
            Opt::ReducedDebugInfo => "options.reducedDebugInfo",
            Opt::HighContrast => "options.accessibility.high_contrast",
            Opt::ShowSubtitles => "options.showSubtitles",
            Opt::MusicFrequency => "options.music_frequency",
            Opt::NotificationDisplayTime => "options.notifications.display_time",
            Opt::Narrator => "options.narrator",
            Opt::TextBackground => "options.accessibility.text_background",
            Opt::ChatDelay => "Chat Delay",
            Opt::DistortionEffects => "options.screenEffectScale",
            Opt::FovEffects => "options.fovEffectScale",
            Opt::DarknessPulsing => "options.darknessEffectScale",
            Opt::DamageTilt => "options.damageTiltStrength",
            Opt::GlintSpeed => "options.glintSpeed",
            Opt::GlintStrength => "options.glintStrength",
            Opt::HideLightningFlashes => "options.hideLightningFlashes",
            Opt::MonochromeLogo => "options.darkMojangStudiosBackgroundColor",
            Opt::PanoramaSpeed => "options.accessibility.panorama_speed",
            Opt::HideSplashTexts => "options.hideSplashTexts",
            Opt::NarratorHotkey => "options.accessibility.narrator_hotkey",
            Opt::RotateWithMinecarts => "options.rotateWithMinecart",
            Opt::HighContrastBlockOutlines => "options.accessibility.high_contrast_block_outline",
            Opt::ForceUnicode => "options.forceUnicodeFont",
            Opt::JapaneseGlyphs => "options.japaneseGlyphVariants",
            // Horizon's own options: vanilla has no keys for them, so they read
            // the namespace the client bundles (assets/horizon/lang).
            Opt::PadEnabled => "horizon.options.controller",
            Opt::PadVibration => "horizon.options.vibration",
            Opt::PadAdaptiveTriggers => "horizon.options.adaptive_triggers",
            Opt::PadLightbar => "horizon.options.lightbar",
            Opt::PadLookSensitivity => "horizon.options.look_sensitivity",
            Opt::PadInvertX => "horizon.options.invert_x",
            Opt::PadInvertY => "horizon.options.invert_y",
            Opt::PadToggleSneak => "horizon.options.sneak_button",
            Opt::PadMoveDeadzone => "horizon.options.move_deadzone",
            Opt::PadLookDeadzone => "horizon.options.look_deadzone",
            Opt::PadGlyphs => "horizon.options.button_glyphs",
            Opt::PadMenuNav => "horizon.options.menu_navigation",
            Opt::PadKeyboard => "horizon.options.on_screen_keyboard",
        }
    }
    pub(crate) fn kind(self, s: &Settings) -> Kind {
        let unit = |v: f32, lo: f32, hi: f32| Kind::Slider(((v - lo) / (hi - lo)).clamp(0.0, 1.0));
        match self {
            Opt::FovEffects | Opt::DarknessPulsing => {
                Kind::Slider(s.file.double(self.file_key().unwrap()).sqrt() as f32)
            }
            Opt::DistortionEffects
            | Opt::DamageTilt
            | Opt::GlintSpeed
            | Opt::GlintStrength
            | Opt::PanoramaSpeed => Kind::Slider(s.file.double(self.file_key().unwrap()) as f32),
            Opt::Fov => unit(s.fov, 30.0, 110.0),
            Opt::RenderDistance => unit(s.render_distance as f32, 2.0, 64.0),
            Opt::SimulationDistance => unit(s.simulation_distance as f32, 5.0, 32.0),
            Opt::Sensitivity => Kind::Slider(s.sensitivity),
            Opt::WheelSensitivity => unit(s.mouse_wheel_sensitivity, 0.01, 10.0),
            Opt::Volume(i) => Kind::Slider(if i == 0 {
                s.master_volume
            } else {
                s.volumes[i]
            }),
            Opt::Gamma => Kind::Slider(s.gamma),
            Opt::MaxFps => unit(s.max_fps as f32, 10.0, 260.0),
            Opt::CloudRange => unit(s.cloud_range as f32, 2.0, 128.0),
            Opt::EntityDistance => unit(s.entity_distance, 0.5, 5.0),
            Opt::BiomeBlend => unit(s.biome_blend as f32, 0.0, 7.0),
            Opt::Preset => unit(preset_index(&s.graphics_preset) as f32, 0.0, 3.0),
            Opt::Mipmaps => unit(s.mipmap_levels as f32, 0.0, 4.0),
            Opt::WeatherRadius => unit(s.weather_radius as f32, 3.0, 10.0),
            Opt::ChunkFade => unit(s.chunk_fade, 0.0, 2.0),
            Opt::MenuBlur => unit(s.menu_blur as f32, 0.0, 10.0),
            Opt::NotificationDisplayTime => unit(s.notification_display_time, 0.5, 10.0),
            Opt::ChatOpacity => Kind::Slider(s.chat_opacity),
            Opt::TextBackgroundOpacity => Kind::Slider(s.text_background_opacity),
            Opt::ChatScale => Kind::Slider(s.chat_scale),
            Opt::ChatWidth => Kind::Slider(s.chat_width),
            Opt::ChatHeightFocused => Kind::Slider(s.chat_height_focused),
            Opt::ChatHeightUnfocused => Kind::Slider(s.chat_height_unfocused),
            Opt::ChatLineSpacing => Kind::Slider(s.chat_line_spacing),
            Opt::PadLookSensitivity => Kind::Slider(s.controller.look_sensitivity),
            Opt::PadMoveDeadzone => unit(s.controller.move_deadzone, 0.0, 0.5),
            Opt::PadLookDeadzone => unit(s.controller.look_deadzone, 0.0, 0.5),
            _ => Kind::Cycle,
        }
    }
    /// OptionInstance's static or value-dependent tooltip translation.
    fn tooltip_key(self, s: &Settings) -> String {
        let key = match self {
            Opt::InactivityFps => {
                if s.inactivity_fps_limit == "minimized" {
                    "options.inactivityFpsLimit.minimized"
                } else {
                    "options.inactivityFpsLimit.afk"
                }
            }
            Opt::ChunkBuilder => [
                "options.prioritizeChunkUpdates.none",
                "options.prioritizeChunkUpdates.byPlayer",
                "options.prioritizeChunkUpdates.nearby",
            ][usize::from(s.prioritize_chunk_updates.min(2))],
            _ => self.caption(),
        };
        format!("{key}.tooltip")
    }
    /// Boolean value for options that act as simple On/Off switches (used by
    /// mobile Bedrock Ore UI to render [`ore_ui::toggle`] controls).
    fn bool_value(self, s: &Settings) -> Option<bool> {
        Some(match self {
            Opt::HideLightningFlashes
            | Opt::MonochromeLogo
            | Opt::HideSplashTexts
            | Opt::HideMatchedNames
            | Opt::OnlySecureChat
            | Opt::SaveChatDrafts
            | Opt::NarratorHotkey
            | Opt::RotateWithMinecarts
            | Opt::HighContrastBlockOutlines => s.file.bool(self.file_key()?),
            Opt::InvertX => s.invert_x,
            Opt::InvertY => s.invert_y,
            Opt::DiscreteScroll => s.discrete_scroll,
            Opt::AllowCursorChanges => s.allow_cursor_changes,
            Opt::ViewBobbing => s.view_bobbing,
            Opt::Vsync => s.vsync,
            Opt::Fullscreen => s.fullscreen,
            Opt::SmoothLighting => s.smooth_lighting,
            Opt::EntityShadows => s.entity_shadows,
            Opt::Vignette => s.vignette,
            Opt::Autosave => s.autosave_indicator,
            Opt::CutoutLeaves => s.cutout_leaves,
            Opt::ImprovedTransparency => s.improved_transparency,
            Opt::AutoJump => s.auto_jump,
            Opt::ChatColors => s.chat_colors,
            Opt::ChatLinks => s.chat_links,
            Opt::ChatLinksPrompt => s.chat_links_prompt,
            Opt::AutoSuggestions => s.auto_suggestions,
            Opt::ReducedDebugInfo => s.reduced_debug_info,
            Opt::HighContrast => s.high_contrast,
            Opt::ShowSubtitles => s.show_subtitles,
            Opt::ForceUnicode => s.force_unicode,
            Opt::JapaneseGlyphs => s.japanese_glyphs,
            Opt::PadEnabled => s.controller.enabled,
            Opt::PadVibration => s.controller.vibration,
            Opt::PadAdaptiveTriggers => s.controller.adaptive_triggers,
            Opt::PadInvertX => s.controller.invert_x,
            Opt::PadInvertY => s.controller.invert_y,
            _ => return None,
        })
    }
    /// Short display caption (without value) for Bedrock 2-pane mobile rows.
    fn short_caption(self) -> Text {
        match self {
            Opt::Volume(i) => tr(&format!("soundCategory.{}", SOUND_SOURCES[i])),
            _ => tr(self.caption()),
        }
    }
    /// A slider's position (0..1), or `None` for a cycle button.
    pub fn slider_position(self, s: &Settings) -> Option<f32> {
        match self.kind(s) {
            Kind::Slider(v) => Some(v),
            Kind::Cycle => None,
        }
    }
    /// The widget message (OptionInstance.toString / CycleButton full name).
    pub fn label(self, s: &Settings) -> Text {
        let c = self.caption();
        match self {
            Opt::ChatDelay => tr("options.chat.delay_none"),
            Opt::FovEffects
            | Opt::DarknessPulsing
            | Opt::DistortionEffects
            | Opt::DamageTilt
            | Opt::GlintSpeed
            | Opt::GlintStrength => {
                let value = s.file.double(self.file_key().unwrap()) as f32;
                if value == 0.0 {
                    generic(c, tr("options.off"))
                } else {
                    percent(c, value)
                }
            }
            Opt::PanoramaSpeed => percent(c, s.file.double("panoramaScrollSpeed") as f32),
            Opt::Fov => match s.fov as i32 {
                70 => generic(c, tr("options.fov.min")),
                110 => generic(c, tr("options.fov.max")),
                v => generic(c, Text::literal(v.to_string())),
            },
            Opt::RenderDistance => generic(c, Text::tr("options.chunks", &[&s.render_distance])),
            Opt::SimulationDistance => {
                generic(c, Text::tr("options.chunks", &[&s.simulation_distance]))
            }
            Opt::Sensitivity => {
                if s.sensitivity == 0.0 {
                    generic(c, tr("options.sensitivity.min"))
                } else if s.sensitivity == 1.0 {
                    generic(c, tr("options.sensitivity.max"))
                } else {
                    percent(c, 2.0 * s.sensitivity)
                }
            }
            Opt::WheelSensitivity => generic(
                c,
                Text::literal(format!("{:.2}", s.mouse_wheel_sensitivity)),
            ),
            Opt::Volume(i) => {
                let v = if i == 0 {
                    s.master_volume
                } else {
                    s.volumes[i]
                };
                let caption = format!("soundCategory.{}", SOUND_SOURCES[i]);
                if v == 0.0 {
                    generic(&caption, tr("options.off"))
                } else {
                    percent(&caption, v)
                }
            }
            Opt::GuiScale => {
                let value = if s.gui_scale == 0 {
                    tr("options.guiScale.auto")
                } else {
                    Text::literal(s.gui_scale.to_string())
                };
                generic(c, value)
            }
            Opt::Gamma => match (f64::from(s.gamma) * 100.0) as i32 {
                0 => generic(c, tr("options.gamma.min")),
                50 => generic(c, tr("options.gamma.default")),
                100 => generic(c, tr("options.gamma.max")),
                v => generic(c, Text::literal(v.to_string())),
            },
            Opt::MaxFps => {
                if s.max_fps >= 260 {
                    generic(c, tr("options.framerateLimit.max"))
                } else {
                    generic(c, Text::tr("options.framerate", &[&s.max_fps]))
                }
            }
            Opt::CloudRange => generic(c, Text::tr("options.chunks", &[&s.cloud_range])),
            Opt::EntityDistance => percent(c, s.entity_distance),
            Opt::BiomeBlend => generic(
                c,
                tr(&format!(
                    "options.biomeBlendRadius.{}",
                    s.biome_blend * 2 + 1
                )),
            ),
            Opt::Preset => generic(c, tr(&format!("options.graphics.{}", s.graphics_preset))),
            Opt::Mipmaps => {
                if s.mipmap_levels == 0 {
                    generic(c, tr("options.off"))
                } else {
                    generic(c, Text::literal(s.mipmap_levels.to_string()))
                }
            }
            Opt::WeatherRadius => generic(c, Text::tr("options.blocks", &[&s.weather_radius])),
            Opt::ChunkFade => {
                if s.chunk_fade <= 0.0 {
                    tr("options.chunkFade.none")
                } else {
                    Text::tr(
                        "options.chunkFade.seconds",
                        &[&format!("{:.2}", s.chunk_fade)],
                    )
                }
            }
            Opt::MenuBlur => {
                if s.menu_blur == 0 {
                    generic(c, tr("options.off"))
                } else {
                    generic(c, Text::literal(s.menu_blur.to_string()))
                }
            }
            Opt::ChatOpacity => percent(c, s.chat_opacity * 0.9 + 0.1),
            Opt::TextBackgroundOpacity => percent(c, s.text_background_opacity),
            Opt::ChatScale => {
                if s.chat_scale == 0.0 {
                    generic(c, tr("options.off"))
                } else {
                    percent(c, s.chat_scale)
                }
            }
            Opt::ChatWidth => chat_px(c, (s.chat_width * 280.0 + 40.0).floor()),
            Opt::ChatHeightFocused => chat_px(c, (s.chat_height_focused * 160.0 + 20.0).floor()),
            Opt::ChatHeightUnfocused => {
                chat_px(c, (s.chat_height_unfocused * 160.0 + 20.0).floor())
            }
            Opt::ChatLineSpacing => percent(c, s.chat_line_spacing),
            Opt::NotificationDisplayTime => generic(
                c,
                Text::tr(
                    "options.multiplier",
                    &[&format!("{:.1}", s.notification_display_time)],
                ),
            ),
            Opt::PadLookSensitivity => percent(c, 2.0 * s.controller.look_sensitivity),
            Opt::PadMoveDeadzone | Opt::PadLookDeadzone => {
                let v = if self == Opt::PadMoveDeadzone {
                    s.controller.move_deadzone
                } else {
                    s.controller.look_deadzone
                };
                Text::translate(
                    "options.percent_value",
                    &[
                        tr(c),
                        Text::literal(((v * 100.0).round() as i32).to_string()),
                    ],
                )
            }
            _ => generic(c, self.value_text(s)),
        }
    }
    fn value_text(self, s: &Settings) -> Text {
        match self {
            Opt::TextBackground => tr(if s.file.bool("backgroundForChatOnly") {
                "options.accessibility.text_background.chat"
            } else {
                "options.accessibility.text_background.everywhere"
            }),
            Opt::Narrator => tr("options.narrator.off"),
            Opt::ChatDelay => tr("options.chat.delay_none"),
            Opt::HideLightningFlashes => on_off(s.file.bool("hideLightningFlashes")),
            Opt::MonochromeLogo => on_off(s.file.bool("darkMojangStudiosBackground")),
            Opt::HideSplashTexts => on_off(s.file.bool("hideSplashTexts")),
            Opt::HideMatchedNames | Opt::OnlySecureChat | Opt::SaveChatDrafts => {
                on_off(s.file.bool(self.file_key().unwrap()))
            }
            Opt::NarratorHotkey => on_off(s.file.bool("narratorHotkey")),
            Opt::RotateWithMinecarts => on_off(s.file.bool("rotateWithMinecart")),
            Opt::HighContrastBlockOutlines => on_off(s.file.bool("highContrastBlockOutline")),
            Opt::InvertX => on_off(s.invert_x),
            Opt::InvertY => on_off(s.invert_y),
            Opt::DiscreteScroll => on_off(s.discrete_scroll),
            Opt::AllowCursorChanges => on_off(s.allow_cursor_changes),
            Opt::ViewBobbing => on_off(s.view_bobbing),
            Opt::Vsync => on_off(s.vsync),
            Opt::Fullscreen => on_off(s.fullscreen),
            Opt::SmoothLighting => on_off(s.smooth_lighting),
            Opt::Clouds => tr(match s.clouds.as_str() {
                "false" => "options.off",
                "fast" => "options.clouds.fast",
                _ => "options.clouds.fancy",
            }),
            Opt::Particles => tr([
                "options.particles.all",
                "options.particles.decreased",
                "options.particles.minimal",
            ][usize::from(s.particles.min(2))]),
            Opt::EntityShadows => on_off(s.entity_shadows),
            Opt::Vignette => on_off(s.vignette),
            Opt::Autosave => on_off(s.autosave_indicator),
            Opt::CutoutLeaves => on_off(s.cutout_leaves),
            Opt::ImprovedTransparency => on_off(s.improved_transparency),
            Opt::AttackIndicator => tr([
                "options.off",
                "options.attack.crosshair",
                "options.attack.hotbar",
            ][usize::from(s.attack_indicator.min(2))]),
            Opt::InactivityFps => tr(if s.inactivity_fps_limit == "minimized" {
                "options.inactivityFpsLimit.minimized"
            } else {
                "options.inactivityFpsLimit.afk"
            }),
            Opt::ChunkBuilder => tr([
                "options.prioritizeChunkUpdates.none",
                "options.prioritizeChunkUpdates.byPlayer",
                "options.prioritizeChunkUpdates.nearby",
            ][usize::from(s.prioritize_chunk_updates.min(2))]),
            Opt::ToggleCrouch => tr(if s.toggle_crouch {
                "options.key.toggle"
            } else {
                "options.key.hold"
            }),
            Opt::ToggleSprint => tr(if s.toggle_sprint {
                "options.key.toggle"
            } else {
                "options.key.hold"
            }),
            Opt::AutoJump => on_off(s.auto_jump),
            Opt::ChatVisibility => tr([
                "options.chat.visibility.full",
                "options.chat.visibility.system",
                "options.chat.visibility.hidden",
            ][usize::from(s.chat_visibility.min(2))]),
            Opt::ChatColors => on_off(s.chat_colors),
            Opt::ChatLinks => on_off(s.chat_links),
            Opt::ChatLinksPrompt => on_off(s.chat_links_prompt),
            Opt::AutoSuggestions => on_off(s.auto_suggestions),
            Opt::ReducedDebugInfo => on_off(s.reduced_debug_info),
            Opt::HighContrast => on_off(s.high_contrast),
            Opt::ShowSubtitles => on_off(s.show_subtitles),
            Opt::MusicFrequency => tr([
                "options.music_frequency.default",
                "options.music_frequency.frequent",
                "options.music_frequency.constant",
            ][s.file.int("musicFrequency").clamp(0, 2) as usize]),
            Opt::ForceUnicode => on_off(s.force_unicode),
            Opt::JapaneseGlyphs => on_off(s.japanese_glyphs),
            Opt::PadEnabled => on_off(s.controller.enabled),
            Opt::PadVibration => on_off(s.controller.vibration),
            Opt::PadAdaptiveTriggers => on_off(s.controller.adaptive_triggers),
            Opt::PadInvertX => on_off(s.controller.invert_x),
            Opt::PadInvertY => on_off(s.controller.invert_y),
            Opt::PadToggleSneak => tr(if s.controller.toggle_sneak {
                "options.key.toggle"
            } else {
                "options.key.hold"
            }),
            Opt::PadLightbar => Text::literal(match s.controller.lightbar {
                gamepad::Lightbar::Health => "Health",
                gamepad::Lightbar::Dimension => "Dimension",
                gamepad::Lightbar::Off => "Off",
            }),
            Opt::PadGlyphs => Text::literal(match s.controller.glyphs {
                GlyphStyle::Auto => "Auto",
                GlyphStyle::Xbox => "Xbox",
                GlyphStyle::PlayStation => "PlayStation",
                GlyphStyle::Nintendo => "Nintendo",
            }),
            Opt::PadMenuNav => Text::literal(match s.controller.menu_nav {
                gamepad::MenuNav::Focus => "Focus",
                gamepad::MenuNav::Pointer => "Pointer",
            }),
            Opt::PadKeyboard => Text::literal(match s.controller.keyboard {
                gamepad::TextKeyboard::Auto => "Auto",
                gamepad::TextKeyboard::Horizon => "Horizon",
                gamepad::TextKeyboard::Steam => "Steam",
            }),
            _ => Text::empty(),
        }
    }
    /// Set a slider from its 0..1 position (OptionInstance value sets).
    pub fn set_slider(self, s: &mut Settings, v: f32) {
        if !self.available() {
            return;
        }
        let v = v.clamp(0.0, 1.0);
        let step = |lo: f32, hi: f32| (lo + v * (hi - lo)).round();
        match self {
            Opt::FovEffects | Opt::DarknessPulsing => s.file.set(
                self.file_key().unwrap(),
                crate::options_file::V::Double(f64::from(v).powi(2)),
            ),
            Opt::DamageTilt | Opt::PanoramaSpeed | Opt::GlintSpeed | Opt::GlintStrength => {
                s.file.set(
                    self.file_key().unwrap(),
                    crate::options_file::V::Double(f64::from(v)),
                )
            }
            Opt::Fov => s.fov = step(30.0, 110.0),
            Opt::RenderDistance => s.render_distance = step(2.0, 64.0) as i32,
            Opt::SimulationDistance => s.simulation_distance = step(5.0, 32.0) as i32,
            Opt::Sensitivity => s.sensitivity = v,
            Opt::WheelSensitivity => s.mouse_wheel_sensitivity = 0.01 + v * 9.99,
            Opt::Volume(0) => s.master_volume = v,
            Opt::Volume(i) => s.volumes[i] = v,
            Opt::Gamma => s.gamma = v,
            Opt::MaxFps => s.max_fps = (step(1.0, 26.0) as u32) * 10,
            Opt::CloudRange => s.cloud_range = step(2.0, 128.0) as i32,
            Opt::EntityDistance => s.entity_distance = step(2.0, 20.0) / 4.0,
            Opt::BiomeBlend => s.biome_blend = step(0.0, 7.0) as i32,
            Opt::Preset => s.graphics_preset = PRESETS[step(0.0, 3.0) as usize].into(),
            Opt::Mipmaps => s.mipmap_levels = step(0.0, 4.0) as i32,
            Opt::WeatherRadius => s.weather_radius = step(3.0, 10.0) as i32,
            Opt::ChunkFade => s.chunk_fade = step(0.0, 40.0) / 20.0,
            Opt::MenuBlur => s.menu_blur = step(0.0, 10.0) as i32,
            Opt::NotificationDisplayTime => s.notification_display_time = step(5.0, 100.0) / 10.0,
            Opt::ChatOpacity => s.chat_opacity = v,
            Opt::TextBackgroundOpacity => s.text_background_opacity = v,
            Opt::ChatScale => s.chat_scale = v,
            Opt::ChatWidth => s.chat_width = v,
            Opt::ChatHeightFocused => s.chat_height_focused = v,
            Opt::ChatHeightUnfocused => s.chat_height_unfocused = v,
            Opt::ChatLineSpacing => s.chat_line_spacing = v,
            Opt::PadLookSensitivity => s.controller.look_sensitivity = v,
            Opt::PadMoveDeadzone => s.controller.move_deadzone = step(0.0, 50.0) / 100.0,
            Opt::PadLookDeadzone => s.controller.look_deadzone = step(0.0, 50.0) / 100.0,
            _ => {}
        }
        if self.affects_preset() {
            s.graphics_preset = "custom".into();
        }
    }
    fn affects_preset(self) -> bool {
        matches!(
            self,
            Opt::RenderDistance
                | Opt::SimulationDistance
                | Opt::SmoothLighting
                | Opt::Clouds
                | Opt::CloudRange
                | Opt::Particles
                | Opt::EntityDistance
                | Opt::EntityShadows
                | Opt::BiomeBlend
                | Opt::Mipmaps
                | Opt::WeatherRadius
                | Opt::CutoutLeaves
                | Opt::ImprovedTransparency
                | Opt::MenuBlur
                | Opt::ChunkBuilder
        )
    }
    /// Advance a cycle button (CycleButton.cycleValue).
    pub fn cycle(self, s: &mut Settings, back: bool, framebuffer: [i32; 2]) {
        if !self.available() {
            return;
        }
        let next = |n: u8, count: u8| {
            if back {
                (n + count - 1) % count
            } else {
                (n + 1) % count
            }
        };
        match self {
            Opt::GuiScale => {
                let max = crate::window::calculate_scale(framebuffer, 0, s.force_unicode) as u32;
                let value = s.gui_scale.min(max);
                s.gui_scale = if back {
                    if value == 0 { max } else { value - 1 }
                } else if value == max {
                    0
                } else {
                    value + 1
                };
            }
            Opt::TextBackground
            | Opt::HideLightningFlashes
            | Opt::HideSplashTexts
            | Opt::HighContrastBlockOutlines
            | Opt::HideMatchedNames
            | Opt::OnlySecureChat
            | Opt::SaveChatDrafts => {
                let key = self.file_key().unwrap();
                s.file
                    .set(key, crate::options_file::V::Bool(!s.file.bool(key)));
            }
            Opt::InvertX => s.invert_x = !s.invert_x,
            Opt::InvertY => s.invert_y = !s.invert_y,
            Opt::DiscreteScroll => s.discrete_scroll = !s.discrete_scroll,
            Opt::AllowCursorChanges => s.allow_cursor_changes = !s.allow_cursor_changes,
            Opt::ViewBobbing => s.view_bobbing = !s.view_bobbing,
            Opt::Vsync => s.vsync = !s.vsync,
            Opt::Fullscreen => s.fullscreen = !s.fullscreen,
            Opt::SmoothLighting => s.smooth_lighting = !s.smooth_lighting,
            Opt::Clouds => {
                let order = ["false", "fast", "true"];
                let i = order.iter().position(|c| *c == s.clouds).unwrap_or(2) as u8;
                s.clouds = order[usize::from(next(i, 3))].into();
            }
            Opt::Particles => s.particles = next(s.particles, 3),
            Opt::EntityShadows => s.entity_shadows = !s.entity_shadows,
            Opt::Vignette => s.vignette = !s.vignette,
            Opt::Autosave => s.autosave_indicator = !s.autosave_indicator,
            Opt::CutoutLeaves => s.cutout_leaves = !s.cutout_leaves,
            Opt::ImprovedTransparency => s.improved_transparency = !s.improved_transparency,
            Opt::AttackIndicator => s.attack_indicator = next(s.attack_indicator, 3),
            Opt::InactivityFps => {
                s.inactivity_fps_limit = if s.inactivity_fps_limit == "afk" {
                    "minimized".into()
                } else {
                    "afk".into()
                }
            }
            Opt::ChunkBuilder => s.prioritize_chunk_updates = next(s.prioritize_chunk_updates, 3),
            Opt::ToggleCrouch => s.toggle_crouch = !s.toggle_crouch,
            Opt::ToggleSprint => s.toggle_sprint = !s.toggle_sprint,
            Opt::AutoJump => s.auto_jump = !s.auto_jump,
            Opt::ChatVisibility => s.chat_visibility = next(s.chat_visibility, 3),
            Opt::ChatColors => s.chat_colors = !s.chat_colors,
            Opt::ChatLinks => s.chat_links = !s.chat_links,
            Opt::ChatLinksPrompt => s.chat_links_prompt = !s.chat_links_prompt,
            Opt::AutoSuggestions => s.auto_suggestions = !s.auto_suggestions,
            Opt::ReducedDebugInfo => s.reduced_debug_info = !s.reduced_debug_info,
            Opt::HighContrast => s.high_contrast = !s.high_contrast,
            Opt::ShowSubtitles => s.show_subtitles = !s.show_subtitles,
            Opt::MusicFrequency => {
                let n = next(s.file.int("musicFrequency").clamp(0, 2) as u8, 3);
                s.file
                    .set("musicFrequency", crate::options_file::V::Int(i32::from(n)));
            }
            Opt::ForceUnicode => s.force_unicode = !s.force_unicode,
            Opt::JapaneseGlyphs => s.japanese_glyphs = !s.japanese_glyphs,
            Opt::PadEnabled => s.controller.enabled = !s.controller.enabled,
            Opt::PadVibration => s.controller.vibration = !s.controller.vibration,
            Opt::PadAdaptiveTriggers => {
                s.controller.adaptive_triggers = !s.controller.adaptive_triggers
            }
            Opt::PadInvertX => s.controller.invert_x = !s.controller.invert_x,
            Opt::PadInvertY => s.controller.invert_y = !s.controller.invert_y,
            Opt::PadToggleSneak => s.controller.toggle_sneak = !s.controller.toggle_sneak,
            Opt::PadLightbar => {
                let all = gamepad::Lightbar::ALL;
                let i = all
                    .iter()
                    .position(|l| *l == s.controller.lightbar)
                    .unwrap_or(0) as u8;
                s.controller.lightbar = all[usize::from(next(i, 3))];
            }
            Opt::PadGlyphs => {
                let i = GlyphStyle::ALL
                    .iter()
                    .position(|g| *g == s.controller.glyphs)
                    .unwrap_or(0) as u8;
                s.controller.glyphs = GlyphStyle::ALL[usize::from(next(i, 4))];
            }
            Opt::PadMenuNav => {
                s.controller.menu_nav = match s.controller.menu_nav {
                    gamepad::MenuNav::Focus => gamepad::MenuNav::Pointer,
                    gamepad::MenuNav::Pointer => gamepad::MenuNav::Focus,
                }
            }
            Opt::PadKeyboard => {
                let all = gamepad::TextKeyboard::ALL;
                let i = all
                    .iter()
                    .position(|k| *k == s.controller.keyboard)
                    .unwrap_or(0) as u8;
                s.controller.keyboard = all[usize::from(next(i, 3))];
            }
            _ => {}
        }
        if self.affects_preset() {
            s.graphics_preset = "custom".into();
        }
    }
}
const PRESETS: [&str; 4] = ["fast", "fancy", "fabulous", "custom"];
fn preset_index(p: &str) -> usize {
    PRESETS.iter().position(|x| *x == p).unwrap_or(1)
}
/// A slider moved to `v` (OptionInstance.set): the graphics preset applies
/// its options when its value changes (`Options.applyGraphicsPreset`).
pub fn set_slider(opt: Opt, s: &mut Settings, v: f32) {
    let preset = preset_index(&s.graphics_preset);
    opt.set_slider(s, v);
    if opt == Opt::Preset && preset_index(&s.graphics_preset) != preset {
        apply_preset(s);
    }
}
/// GraphicsPreset.apply: the options Fast, Fancy and Fabulous set (texture
/// filtering and anisotropy have no option here yet).
pub fn apply_preset(s: &mut Settings) {
    let fabulous = s.graphics_preset == "fabulous";
    match s.graphics_preset.as_str() {
        "fast" => {
            s.biome_blend = 1;
            s.render_distance = 8;
            s.prioritize_chunk_updates = 0;
            s.simulation_distance = 6;
            s.smooth_lighting = false;
            s.clouds = "fast".into();
            s.particles = 1;
            s.mipmap_levels = 2;
            s.entity_shadows = false;
            s.entity_distance = 0.75;
            s.menu_blur = 2;
            s.cloud_range = 32;
            s.cutout_leaves = false;
            s.improved_transparency = false;
            s.weather_radius = 5;
        }
        "fancy" | "fabulous" => {
            s.biome_blend = 2;
            // A phone gains more frame rate than view from 32 chunks: 16 at most there.
            s.render_distance = if fabulous && !cfg!(target_os = "android") {
                32
            } else {
                16
            };
            s.prioritize_chunk_updates = 1;
            s.simulation_distance = 12;
            s.smooth_lighting = true;
            s.clouds = "true".into();
            s.particles = 0;
            s.mipmap_levels = 4;
            s.entity_shadows = true;
            s.entity_distance = if fabulous { 1.25 } else { 1.0 };
            s.menu_blur = 5;
            s.cloud_range = if fabulous { 128 } else { 64 };
            s.cutout_leaves = true;
            s.improved_transparency = fabulous;
            s.weather_radius = 10;
        }
        _ => {}
    }
}

/// Touch and mobile UI profile options persisted via `Settings::save` ->
/// `horizon-touch.txt` (and synced immediately to `ore_ui::set_ui_profile`,
/// `ore_ui::set_accent_monet`, and `ore_ui::set_accent_hue`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TouchOpt {
    Scheme,
    ButtonScale,
    Opacity,
    Sensitivity,
    Haptics,
    LeftHanded,
    SwapJumpSneak,
    PinchCamera,
    TopButton,
    ModAutoConvert,
    UiProfile,
    AccentMonet,
    AccentHue,
}

impl TouchOpt {
    const ALL: [TouchOpt; 13] = [
        TouchOpt::Scheme,
        TouchOpt::ButtonScale,
        TouchOpt::Opacity,
        TouchOpt::Sensitivity,
        TouchOpt::Haptics,
        TouchOpt::LeftHanded,
        TouchOpt::SwapJumpSneak,
        TouchOpt::PinchCamera,
        TouchOpt::TopButton,
        TouchOpt::ModAutoConvert,
        TouchOpt::UiProfile,
        TouchOpt::AccentMonet,
        TouchOpt::AccentHue,
    ];
    const SCHEME_LABELS: &'static [&'static str] =
        &["Joystick + Aim", "Joystick + Tap", "D-Pad + Tap"];
    const PROFILE_LABELS: &'static [&'static str] = &["Pocket", "Classic"];
    const TOP_BUTTON_LABELS: &'static [&'static str] = &[
        "Players (Tab)",
        "Debug (F3)",
        "Screenshot (F2)",
        "Hide HUD (F1)",
        "Drop Item (Q)",
        "Hidden",
    ];

    fn caption(self) -> &'static str {
        match self {
            TouchOpt::Scheme => "Control Scheme",
            TouchOpt::ButtonScale => "Button Scale",
            TouchOpt::Opacity => "Controls Opacity",
            TouchOpt::Sensitivity => "Touch Sensitivity",
            TouchOpt::Haptics => "Haptic Feedback",
            TouchOpt::LeftHanded => "Left-Handed Layout",
            TouchOpt::SwapJumpSneak => "Swap Jump & Sneak",
            TouchOpt::PinchCamera => "Pinch Camera Zoom",
            TouchOpt::TopButton => "Top-Right Button",
            TouchOpt::ModAutoConvert => "Auto-Convert Java/Bedrock",
            TouchOpt::UiProfile => "UI Profile",
            TouchOpt::AccentMonet => "System Color (Monet)",
            TouchOpt::AccentHue => "Accent Hue",
        }
    }
    fn bool_value(self, s: &Settings) -> Option<bool> {
        Some(match self {
            TouchOpt::Haptics => s.touch_haptics,
            TouchOpt::LeftHanded => s.touch_left_handed,
            TouchOpt::SwapJumpSneak => s.touch_swap_jump_sneak,
            TouchOpt::PinchCamera => s.touch_pinch_camera,
            TouchOpt::ModAutoConvert => s.mod_auto_convert,
            TouchOpt::AccentMonet => s.accent_monet,
            _ => return None,
        })
    }
    fn slider_position(self, s: &Settings) -> Option<f32> {
        Some(match self {
            TouchOpt::ButtonScale => ((s.touch_button_scale - 0.6_f32) / 0.9_f32).clamp(0.0_f32, 1.0_f32),
            TouchOpt::Opacity => ((s.touch_opacity - 0.2_f32) / 0.8_f32).clamp(0.0_f32, 1.0_f32),
            TouchOpt::Sensitivity => ((s.touch_sensitivity - 0.25_f32) / 2.25_f32).clamp(0.0_f32, 1.0_f32),
            TouchOpt::AccentHue => (s.accent_hue.clamp(0.0_f32, 360.0_f32) / 360.0_f32).clamp(0.0_f32, 1.0_f32),
            _ => return None,
        })
    }
    fn choices(self) -> Option<&'static [&'static str]> {
        match self {
            TouchOpt::Scheme => Some(Self::SCHEME_LABELS),
            TouchOpt::UiProfile => Some(Self::PROFILE_LABELS),
            _ => None,
        }
    }
    fn active_choice(self, s: &Settings) -> usize {
        match self {
            TouchOpt::Scheme => usize::from(s.touch_scheme.min(2)),
            TouchOpt::UiProfile => usize::from(s.ui_profile.min(1)),
            _ => 0,
        }
    }
    fn value_string(self, s: &Settings) -> String {
        match self {
            TouchOpt::Scheme => Self::SCHEME_LABELS[usize::from(s.touch_scheme.min(2))].to_owned(),
            TouchOpt::ButtonScale => {
                format!("{}%", (s.touch_button_scale.clamp(0.6_f32, 1.5_f32) * 100.0_f32).round() as i32)
            }
            TouchOpt::Opacity => {
                format!("{}%", (s.touch_opacity.clamp(0.2_f32, 1.0_f32) * 100.0_f32).round() as i32)
            }
            TouchOpt::Sensitivity => {
                format!("{}%", (s.touch_sensitivity.clamp(0.25_f32, 2.5_f32) * 100.0_f32).round() as i32)
            }
            TouchOpt::Haptics => if s.touch_haptics { "On" } else { "Off" }.to_owned(),
            TouchOpt::LeftHanded => if s.touch_left_handed { "On" } else { "Off" }.to_owned(),
            TouchOpt::SwapJumpSneak => {
                if s.touch_swap_jump_sneak { "On" } else { "Off" }.to_owned()
            }
            TouchOpt::PinchCamera => {
                if s.touch_pinch_camera { "On" } else { "Off" }.to_owned()
            }
            TouchOpt::TopButton => {
                Self::TOP_BUTTON_LABELS[usize::from(s.touch_top_button.min(5))].to_owned()
            }
            TouchOpt::ModAutoConvert => {
                if s.mod_auto_convert { "On" } else { "Off" }.to_owned()
            }
            TouchOpt::UiProfile => {
                Self::PROFILE_LABELS[usize::from(s.ui_profile.min(1))].to_owned()
            }
            TouchOpt::AccentMonet => if s.accent_monet { "On" } else { "Off" }.to_owned(),
            TouchOpt::AccentHue => {
                format!("{}°", s.accent_hue.clamp(0.0_f32, 360.0_f32).round() as i32)
            }
        }
    }
    fn label(self, s: &Settings) -> Text {
        Text::literal(format!("{}: {}", self.caption(), self.value_string(s)))
    }
    fn set_hue(s: &mut Settings, hue: f32) {
        let clamped = if hue.is_finite() {
            hue.round().clamp(0.0_f32, 360.0_f32)
        } else {
            ore_ui::DEFAULT_ACCENT_HUE
        };
        s.accent_hue = clamped;
        s.accent_monet = false;
        ore_ui::set_accent_monet(false);
        ore_ui::set_accent_hue(clamped);
    }
    fn set_slider(self, s: &mut Settings, v: f32) {
        let v = v.clamp(0.0_f32, 1.0_f32);
        match self {
            TouchOpt::ButtonScale => {
                s.touch_button_scale = (((0.6_f32 + v * 0.9_f32) * 20.0_f32).round() / 20.0_f32).clamp(0.6_f32, 1.5_f32);
            }
            TouchOpt::Opacity => {
                s.touch_opacity = (((0.2_f32 + v * 0.8_f32) * 20.0_f32).round() / 20.0_f32).clamp(0.2_f32, 1.0_f32);
            }
            TouchOpt::Sensitivity => {
                s.touch_sensitivity = (((0.25_f32 + v * 2.25_f32) * 20.0_f32).round() / 20.0_f32).clamp(0.25_f32, 2.5_f32);
            }
            TouchOpt::AccentHue => {
                Self::set_hue(s, v * 360.0_f32);
            }
            _ => {}
        }
    }
    fn cycle(self, s: &mut Settings, back: bool) {
        match self {
            TouchOpt::Scheme => {
                let cur = s.touch_scheme.min(2);
                s.touch_scheme = if back { (cur + 2) % 3 } else { (cur + 1) % 3 };
            }
            TouchOpt::Haptics => s.touch_haptics = !s.touch_haptics,
            TouchOpt::LeftHanded => s.touch_left_handed = !s.touch_left_handed,
            TouchOpt::SwapJumpSneak => s.touch_swap_jump_sneak = !s.touch_swap_jump_sneak,
            TouchOpt::PinchCamera => s.touch_pinch_camera = !s.touch_pinch_camera,
            TouchOpt::TopButton => {
                let cur = s.touch_top_button.min(5);
                s.touch_top_button = if back { (cur + 5) % 6 } else { (cur + 1) % 6 };
            }
            TouchOpt::ModAutoConvert => {
                s.mod_auto_convert = !s.mod_auto_convert;
                ore_ui::set_mod_auto_convert(s.mod_auto_convert);
            }
            TouchOpt::UiProfile => {
                s.ui_profile = if s.ui_profile == 0 { 1 } else { 0 };
                ore_ui::set_ui_profile(s.ui_profile);
            }
            TouchOpt::AccentMonet => {
                s.accent_monet = !s.accent_monet;
                ore_ui::set_accent_monet(s.accent_monet);
            }
            _ => {}
        }
    }
    fn set_choice(self, s: &mut Settings, idx: usize) {
        match self {
            TouchOpt::Scheme => s.touch_scheme = (idx as u8).min(2),
            TouchOpt::UiProfile => {
                s.ui_profile = (idx as u8).min(1);
                ore_ui::set_ui_profile(s.ui_profile);
            }
            _ => {}
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Main,
    Touch,
    Video,
    Sound,
    Controls,
    KeyBinds,
    Mouse,
    Chat,
    Accessibility,
    Language,
    Font,
    Packs,
    Mods,
    /// Horizon's shader packs, either kind (`shader_pack_list`).
    ShaderPacks,
    /// Built-in online catalog browser (`Mods`, `Shaders`, `ResourcePacks`).
    OnlineCatalog(CatalogKind),
    /// Horizon's graphics settings (`graphics_ui`).
    Graphics,
    GraphicsAdvanced,
    /// Horizon's controller settings and button binds.
    Controller,
    PadBinds,
    Extras,
    /// CreditsAndAttributionScreen.
    Credits,
    /// Horizon Settings: every page Horizon adds, as a mod's settings
    /// screen hangs off vanilla's Options.
    Horizon,
    /// AI Agent: agent control on or off, whether an agent is connected, the connection details.
    Agent,
}
#[derive(Clone, Debug, PartialEq)]
enum Act {
    None,
    Push(Page),
    Done,
    Cycle(Opt),
    TouchCycle(TouchOpt),
    TouchChoice(TouchOpt, usize),
    CustomizeTouch,
    Extra(crate::extras::Item),
    Key(&'static str),
    ResetKey(&'static str),
    ResetKeys,
    /// Controller binds: wait for a button, reset one, reset all.
    PadKey(&'static str),
    ResetPadKey(&'static str),
    ResetPadKeys,
    ToggleMod(usize),
    /// Delete installed mod `s.mods.installed[i]` from `horizon-mods/`.
    DeleteMod(usize),
    /// Pick `s.shader_packs[i]`, or turn it off when it is the pick.
    PickShaderPack(usize),
    /// Delete installed shader pack `s.shader_packs[i]` from `shaderpacks/`.
    DeleteShaderPack(usize),
    OpenShaderPackFolder,
    /// The installed mod's own settings page (capability `ui`), shown as a
    /// screen: `Event::ModSettings` has the game open it.
    ModSettings(usize),
    OpenModFolder,
    /// Import a mod, shader pack, or resource pack file via the platform picker.
    ImportFile(CatalogKind),
    /// Open the built-in Online Catalog on a specific category tab.
    OpenCatalog(CatalogKind),
    /// Switch the active tab inside `Page::OnlineCatalog`.
    CatalogTab(CatalogKind),
    /// Re-fetch the online catalog index.
    CatalogRefresh,
    /// Download and install a catalog item by `(kind, id)`.
    CatalogInstall(CatalogKind, String),
    /// Remove an installed catalog item by `(kind, filename, id)`.
    CatalogUninstall(CatalogKind, String, String),
    /// Credits & Attribution's Credits button (WinScreen without the poem).
    Credits,
    CopyAgentDetails,
}
enum WKind {
    Button {
        label: Text,
        active: bool,
        act: Act,
    },
    Slider {
        label: Text,
        value: f32,
        opt: Opt,
    },
    TouchSlider {
        label: Text,
        value: f32,
        opt: TouchOpt,
    },
    Text {
        text: Text,
        color: u32,
        centered: bool,
    },
    LanguageRow {
        label: Text,
        selected: bool,
        code: String,
    },
}
struct Widget {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    kind: WKind,
    /// Scrolls with the list (clipped to the list area).
    list: bool,
}
/// What the game must do after an interaction.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// An accepted button press or the release of a slider.
    ButtonClick,
    /// Close the options screens (back to the pause menu or title).
    Close,
    /// Settings changed: apply them.
    Changed,
    /// The language changed (reload translations).
    Language(String),
    /// The pack selection changed (reload resources).
    Packs(Vec<String>),
    OpenPackFolder,
    OpenModFolder,
    /// The Shader Packs page opened: list `shaderpacks/` into `shader_packs`.
    ListShaderPacks,
    /// A shader pack was picked or turned off: save and apply it.
    ShaderPack,
    OpenShaderPackFolder,
    /// Rescan `horizon-mods/` after a file import or catalog install/uninstall.
    RescanMods,
    /// Rescan `shaderpacks/` after a file import or catalog install/uninstall.
    RescanShaders,
    /// Rescan `resourcepacks/` after a file import or catalog install/uninstall.
    RescanPacks,
    /// Open the mod's own settings page (capability `ui`): the installed
    /// mod's index in `mods.installed`.
    ModSettings(usize),
    /// Roll the credits (`CreditsAndAttributionScreen.openCreditsScreen`).
    Credits,
    /// Copy how an agent connects (the AI Agent page).
    CopyAgentDetails,
}
/// `SliderableValueSet.applyValueImmediately`: these apply 600 ms after
/// the last change (`OptionInstanceSliderButton.delayedApplyAt`).
fn delays_apply(opt: Opt) -> bool {
    matches!(
        opt,
        Opt::RenderDistance | Opt::SimulationDistance | Opt::BiomeBlend | Opt::WheelSensitivity
    )
}
/// Whether a slider still shows its own position: while held, or for a
/// delayed one until its value applies (both then `resetValue`).
fn slider_unsnapped(opt: Opt, held: bool, moved: Instant) -> bool {
    if delays_apply(opt) {
        moved.elapsed().as_millis() < 600
    } else {
        held
    }
}
pub struct OptionsUi {
    pub stack: Vec<Page>,
    scroll: f32,
    pub(crate) dragging: Option<Opt>,
    dragging_touch: Option<TouchOpt>,
    /// The pressed slider's own position (`AbstractSliderButton.value`) and
    /// when it last moved: the handle follows the pointer while the option
    /// keeps its stepped value, then snaps to it (`resetValue`).
    slider_value: Option<(Opt, f32, Instant)>,
    /// The pointer's last y while a scrollbar is held.
    pub(crate) scrollbar_drag_y: Option<f32>,
    /// Key Binds: the mapping waiting for a key.
    pub selected_key: Option<&'static str>,
    /// Controller Binds: the action waiting for a pad button.
    pub selected_pad_action: Option<&'static str>,
    /// The glyphs the binds list shows (the setting, else the pad's family).
    pub pad_style: GlyphStyle,
    pub languages: Vec<LanguageInfo>,
    language_choice: Option<String>,
    language_search: ui::EditBox,
    pub(crate) settings_search: ui::EditBox,
    /// Packs: the packs found and the selection the screen opens with.
    pub pack_infos: Vec<crate::pack_screen::PackInfo>,
    pub pack_selection: Vec<String>,
    /// The open pack screen, made at its first frame.
    pub pack_screen: Option<crate::pack_screen::PackScreen>,
    /// A reload failure, dismissed before returning to the current page.
    pub resource_error: Option<String>,
    /// When the pack screen's search box took the focus (its cursor blink).
    pack_focus: Instant,
    pub in_world: bool,
    /// Scroll the selected language into the middle on the next layout.
    center_language: bool,
    pub graphics: crate::graphics_ui::GraphicsUi,
    /// The AI Agent page's status lines (set by the game while it shows).
    pub agent_status: Vec<String>,
    /// Active category in the mobile 2-pane Bedrock Ore UI settings shell.
    mobile_tab: Page,
    /// Vertical scroll offset of the left category sidebar in mobile 2-pane mode.
    sidebar_scroll: f32,
    /// Last GUI scale seen during `draw`, used for mobile `SafeInsets`.
    last_scale: f32,
    /// Built-in online catalog client (Mods, Shaders, Resource Packs).
    pub catalog: CatalogState,
    /// Search box for `Page::OnlineCatalog`.
    catalog_search: ui::EditBox,
    /// Transient status/feedback banner for file imports & catalog actions.
    pub status_banner: Option<(String, Instant)>,
}
impl Default for OptionsUi {
    fn default() -> Self {
        let mut search = ui::EditBox::new(0.0, 0.0, 200.0, 15.0);
        search.max_length = 32;
        let mut settings_search = ui::EditBox::new(0.0, 0.0, 200.0, 15.0);
        settings_search.focused = false;
        let mut catalog_search = ui::EditBox::new(0.0_f32, 0.0_f32, 200.0_f32, 20.0_f32);
        catalog_search.focused = false;
        Self {
            stack: vec![Page::Main],
            scroll: 0.0,
            dragging: None,
            dragging_touch: None,
            slider_value: None,
            scrollbar_drag_y: None,
            selected_key: None,
            selected_pad_action: None,
            pad_style: GlyphStyle::Xbox,
            languages: Vec::new(),
            language_choice: None,
            language_search: search,
            settings_search,
            pack_infos: Vec::new(),
            pack_selection: Vec::new(),
            pack_screen: None,
            resource_error: None,
            pack_focus: Instant::now(),
            in_world: false,
            center_language: false,
            graphics: Default::default(),
            agent_status: Vec::new(),
            mobile_tab: Page::Touch,
            sidebar_scroll: 0.0,
            last_scale: 1.0,
            catalog: CatalogState::new(),
            catalog_search,
            status_banner: None,
        }
    }
}
fn touch_option_widget(s: &Settings, opt: TouchOpt, x: f32, y: f32, w: f32) -> Widget {
    if let Some(v) = opt.slider_position(s) {
        Widget {
            x,
            y,
            w,
            h: 20.0,
            kind: WKind::TouchSlider {
                label: opt.label(s),
                value: v,
                opt,
            },
            list: false,
        }
    } else {
        button(x, y, w, opt.label(s), Act::TouchCycle(opt))
    }
}
fn button(x: f32, y: f32, w: f32, label: Text, act: Act) -> Widget {
    Widget {
        x,
        y,
        w,
        h: 20.0,
        kind: WKind::Button {
            label,
            active: true,
            act,
        },
        list: false,
    }
}
fn inactive(mut w: Widget) -> Widget {
    if let WKind::Button { active, .. } = &mut w.kind {
        *active = false;
    }
    w
}
fn option_widget(s: &Settings, opt: Opt, x: f32, y: f32, w: f32) -> Widget {
    if !opt.available() {
        return inactive(button(x, y, w, opt.label(s), Act::Cycle(opt)));
    }
    match opt.kind(s) {
        Kind::Slider(v) => Widget {
            x,
            y,
            w,
            h: 20.0,
            kind: WKind::Slider {
                label: opt.label(s),
                value: v,
                opt,
            },
            list: false,
        },
        Kind::Cycle => button(x, y, w, opt.label(s), Act::Cycle(opt)),
    }
}
/// What a button opening one of Horizon's pages says on hover.
fn horizon_page_tooltip(page: Page) -> Option<&'static str> {
    Some(match page {
        Page::Touch => {
            "Touch controls, layout editor, button scale, opacity, sensitivity, haptics, accent color and UI profile."
        }
        Page::Horizon => "Horizon's own settings: graphics, controllers and extras.",
        Page::Graphics => "Graphics, simply: each setting says what it costs.",
        Page::GraphicsAdvanced => {
            "Every graphics setting, Horizon's included, with what each costs."
        }
        Page::Controller => "Controllers: their buttons, sticks, vibration and menu navigation.",
        Page::Extras => {
            "Optional additions, all off by default: the game stays vanilla until you turn one on."
        }
        Page::Agent => "Let your own AI agent play: horizon-ctl and MCP clients on this computer.",
        Page::ShaderPacks => {
            "Shader packs from the shaderpacks folder: Horizon's own and those in the shaders/ format. One runs at a time."
        }
        Page::Mods => {
            "Mods made for Horizon, from the horizon-mods folder. Each runs in a sandbox and stays off until you turn it on."
        }
        Page::OnlineCatalog(_) => {
            "Browse and install mods, shaders, and resource packs from the official Horizon registry."
        }
        _ => return None,
    })
}
/// Rows of an OptionsList: (big?, options) or a header.
enum Row {
    Big(Opt),
    Pair(Opt, Option<Opt>),
    Header(&'static str),
    /// A line of grey text (a path).
    Note(String),
    Buttons(Widget, Option<Widget>),
}
fn pairs(opts: &[Opt]) -> Vec<Row> {
    opts.chunks(2)
        .map(|c| Row::Pair(c[0], c.get(1).copied()))
        .collect()
}
impl OptionsUi {
    /// A switch of `horizon-extras.txt` as the Extras page draws it: "Caption: On".
    fn extra_button(&self, s: &Settings, item: crate::extras::Item) -> Widget {
        let label = format!("{}: {}", item.caption(), item.value(&s.extras));
        button(0.0, 0.0, 150.0, Text::literal(label), Act::Extra(item))
    }
    /// The active page taking the mobile 2-pane sidebar category into account.
    fn effective_page(&self) -> Page {
        let p = self.page();
        if ore_ui::mobile_ui_active() && p == Page::Main {
            self.mobile_tab
        } else {
            p
        }
    }
    /// Record a short-lived status message for file imports and catalog actions.
    pub fn set_status(&mut self, message: impl Into<String>) {
        self.status_banner = Some((message.into(), Instant::now()));
    }
    /// Poll background catalog installs and platform file imports, returning
    /// rescan events for the host game/startup menu.
    pub fn poll_background(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        while let Some((kind, filename)) = self.catalog.take_completed_install() {
            self.set_status(format!("Installed {filename}"));
            events.push(match kind {
                CatalogKind::Mods => Event::RescanMods,
                CatalogKind::Shaders => Event::RescanShaders,
                CatalogKind::ResourcePacks => Event::RescanPacks,
            });
        }
        while let Some(res) = crate::event_loop::take_import_result() {
            if res.ok {
                if let Some(kind) = CatalogKind::from_code(res.kind) {
                    if kind == CatalogKind::Mods
                        && crate::mod_converter::is_convertible_mod_file(&res.filename)
                    {
                        let mods_dir = std::path::Path::new(kind.dir());
                        let imported_path = mods_dir.join(&res.filename);
                        if ore_ui::mod_auto_convert() {
                            match crate::mod_converter::convert_mod_archive(
                                &imported_path,
                                mods_dir,
                            ) {
                                Ok(report) => {
                                    let _ = std::fs::remove_file(&imported_path);
                                    self.set_status(report.banner());
                                }
                                Err(err) => {
                                    let _ = std::fs::remove_file(&imported_path);
                                    self.set_status(format!("Convert failed: {err}"));
                                }
                            }
                        } else {
                            let _ = std::fs::remove_file(&imported_path);
                            self.set_status(format!(
                                "Enable 'Auto-Convert Java/Bedrock' above to convert {}",
                                res.filename
                            ));
                        }
                    } else {
                        self.set_status(format!("Imported {}", res.filename));
                    }
                    self.catalog.invalidate_installed(kind);
                    events.push(match kind {
                        CatalogKind::Mods => Event::RescanMods,
                        CatalogKind::Shaders => Event::RescanShaders,
                        CatalogKind::ResourcePacks => Event::RescanPacks,
                    });
                } else {
                    self.set_status(format!("Imported {}", res.filename));
                }
            } else {
                let err = if res.error.is_empty() {
                    "Import cancelled".to_owned()
                } else {
                    format!("Import failed: {}", res.error)
                };
                self.set_status(err);
            }
        }
        if let Some((_, at)) = &self.status_banner
            && at.elapsed().as_secs() >= 10
        {
            self.status_banner = None;
        }
        events
    }
    /// A search box has the keyboard (Android shows its own keyboard then).
    pub fn typing(&self) -> bool {
        if self.resource_error.is_some() || self.selected_key.is_some() {
            return false;
        }
        match self.effective_page() {
            Page::Packs => self.pack_screen.as_ref().is_some_and(|p| p.search_focused()),
            Page::Language => self.language_search.focused,
            Page::OnlineCatalog(_) => self.catalog_search.focused,
            _ => self.settings_search_active(),
        }
    }
    fn settings_search_active(&self) -> bool {
        self.settings_search.focused
            && matches!(
                self.effective_page(),
                Page::Video | Page::Controls | Page::KeyBinds
            )
    }
    pub fn page(&self) -> Page {
        *self.stack.last().unwrap_or(&Page::Main)
    }
    /// Jump straight to a page (control socket / tests).
    pub fn show(&mut self, page: Page) {
        if page != Page::Main {
            self.push(page);
        }
    }
    pub fn open(&mut self, in_world: bool) {
        self.open_at(in_world, Page::Main);
    }
    /// Open a page whose Done/Escape returns directly to the calling screen.
    pub fn open_at(&mut self, in_world: bool, page: Page) {
        self.stack.clear();
        self.push(page);
        self.in_world = in_world;
        self.selected_key = None;
        self.dragging_touch = None;
        self.sidebar_scroll = 0.0;
        self.mobile_tab = if page == Page::Main { Page::Touch } else { page };
    }
    fn push(&mut self, page: Page) {
        self.stack.push(page);
        self.scroll = 0.0;
        self.scrollbar_drag_y = None;
        if matches!(page, Page::Video | Page::Controls | Page::KeyBinds) {
            self.settings_search.set_value("");
            self.settings_search.focused = false;
        }
        if page == Page::Language {
            self.language_choice = None;
            self.language_search.set_value("");
            self.center_language = true;
        }
        if page == Page::Packs {
            self.pack_screen = None;
        }
        if matches!(page, Page::OnlineCatalog(_)) {
            self.catalog.ensure_loaded();
            self.catalog_search.set_value("");
            self.catalog_search.focused = false;
        }
        if matches!(page, Page::Graphics | Page::GraphicsAdvanced) {
            self.graphics.reset();
        }
    }
    /// The graphics screen level of `page`, if it is one.
    fn graphics_level(page: Page) -> Option<crate::graphics_ui::Level> {
        match page {
            Page::Graphics => Some(crate::graphics_ui::Level::Simple),
            Page::GraphicsAdvanced => Some(crate::graphics_ui::Level::Advanced),
            _ => None,
        }
    }
    fn title(page: Page) -> &'static str {
        match page {
            Page::Main => "options.title",
            Page::Touch => "Touch",
            Page::Video => "options.videoTitle",
            Page::Sound => "options.sounds.title",
            Page::Controls => "controls.title",
            Page::KeyBinds => "controls.keybinds.title",
            Page::Mouse => "options.mouse_settings.title",
            Page::Chat => "options.chat.title",
            Page::Accessibility => "options.accessibility.title",
            Page::Language => "options.language.title",
            Page::Font => "options.font.title",
            Page::Packs => "resourcePack.title",
            Page::Mods => "Mods",
            Page::ShaderPacks => "Shader Packs",
            Page::OnlineCatalog(_) => "Online Catalog",
            Page::Graphics | Page::GraphicsAdvanced => "options.videoTitle",
            Page::Controller => "Controller Settings",
            Page::PadBinds => "Controller Binds",
            Page::Extras => "Horizon Extras",
            Page::Credits => "credits_and_attribution.screen.title",
            Page::Horizon => "Horizon Settings",
            Page::Agent => "AI Agent",
        }
    }
    fn scrollbar_x(&self, width: f32) -> f32 {
        (width / 2.0).floor()
            + match self.page() {
                Page::KeyBinds | Page::PadBinds => 178.0,
                Page::Language => 118.0,
                _ => 163.0,
            }
    }
    fn filter_option_rows(&self, rows: Vec<Row>) -> Vec<Row> {
        let query = self.settings_search.value.to_lowercase();
        if query.is_empty() {
            return rows;
        }
        let mut filtered = Vec::new();
        let mut pending_header = None;
        for row in rows {
            let matches = |opt: Opt| lang::get(opt.caption()).to_lowercase().contains(&query);
            let visible = match row {
                Row::Header(key) => {
                    pending_header = Some(key);
                    continue;
                }
                Row::Big(opt) if matches(opt) => vec![Row::Big(opt)],
                Row::Pair(a, b) => pairs(
                    &[Some(a), b]
                        .into_iter()
                        .flatten()
                        .filter(|opt| matches(*opt))
                        .collect::<Vec<_>>(),
                ),
                // Keep navigation available regardless of the query.
                Row::Buttons(a, b) => {
                    filtered.push(Row::Buttons(a, b));
                    continue;
                }
                _ => Vec::new(),
            };
            if !visible.is_empty() {
                // Emit a section heading only when its first matching option is found.
                if let Some(key) = pending_header.take() {
                    filtered.push(Row::Header(key));
                }
                filtered.extend(visible);
            }
        }
        filtered
    }

    fn list_rows(&self, s: &Settings) -> Vec<Row> {
        self.list_rows_for(self.page(), s)
    }

    fn list_rows_for(&self, page: Page, s: &Settings) -> Vec<Row> {
        match page {
            Page::Extras => {
                // Each section's switches two to a row, as vanilla's
                // OptionsList.addSmall lays out an options screen.
                let extra = |item: crate::extras::Item| {
                    let value = format!("{}: {}", item.caption(), item.value(&s.extras));
                    let label = if item.key_name().is_some() && self.selected_key == item.key_name()
                    {
                        Text::literal(format!("> {value} <")).with_color(text::YELLOW)
                    } else {
                        Text::literal(value)
                    };
                    let widget = button(0.0, 0.0, 150.0, label, Act::Extra(item));
                    // A setting of a switch that is off does nothing: inactive,
                    // as vanilla greys out an option that can't apply.
                    if item
                        .parent()
                        .is_some_and(|parent| parent.switch(&s.extras) == Some(false))
                    {
                        inactive(widget)
                    } else {
                        widget
                    }
                };
                let mut rows = Vec::new();
                let mut section = Vec::new();
                let flush = |rows: &mut Vec<Row>, section: &mut Vec<crate::extras::Item>| {
                    rows.extend(
                        section
                            .chunks(2)
                            .map(|c| Row::Buttons(extra(c[0]), c.get(1).map(|&b| extra(b)))),
                    );
                    section.clear();
                };
                for row in crate::extras::rows() {
                    match row {
                        Err(header) => {
                            flush(&mut rows, &mut section);
                            rows.push(Row::Header(header));
                        }
                        Ok(item) => section.push(item),
                    }
                }
                flush(&mut rows, &mut section);
                rows
            }
            Page::Horizon => {
                // Two to a row, as vanilla's OptionsList.addSmall lays out
                // buttons; Mods and Shader Packs live directly in main Settings.
                let open = |label: &str, page: Page| {
                    button(0.0, 0.0, 150.0, Text::literal(label), Act::Push(page))
                };
                vec![
                    Row::Buttons(
                        open("Graphics...", Page::Graphics),
                        Some(open("Advanced Graphics...", Page::GraphicsAdvanced)),
                    ),
                    Row::Buttons(
                        open("Controller Settings...", Page::Controller),
                        Some(open("Extras...", Page::Extras)),
                    ),
                    // No AI hides the AI Agent page and everything AI.
                    Row::Buttons(
                        self.extra_button(s, crate::extras::Item::DiscordPresence),
                        Some(if s.extras.no_ai {
                            self.extra_button(s, crate::extras::Item::NoAi)
                        } else {
                            open("AI Agent...", Page::Agent)
                        }),
                    ),
                ]
                .into_iter()
                .chain(
                    (!s.extras.no_ai).then(|| {
                        Row::Buttons(self.extra_button(s, crate::extras::Item::NoAi), None)
                    }),
                )
                .collect()
            }
            Page::Agent => {
                let mut rows = vec![Row::Buttons(
                    self.extra_button(s, crate::extras::Item::AgentControl),
                    Some(button(
                        0.0,
                        0.0,
                        150.0,
                        Text::literal("Copy Connection Details"),
                        Act::CopyAgentDetails,
                    )),
                )];
                rows.extend(self.agent_status.iter().cloned().map(Row::Note));
                rows
            }
            Page::Video => {
                // Horizon's graphics screens, Simple and Advanced.
                let mut rows = vec![Row::Buttons(
                    button(
                        0.0,
                        0.0,
                        150.0,
                        Text::literal("Horizon Graphics..."),
                        Act::Push(Page::Graphics),
                    ),
                    Some(button(
                        0.0,
                        0.0,
                        150.0,
                        Text::literal("Advanced Graphics..."),
                        Act::Push(Page::GraphicsAdvanced),
                    )),
                )];
                rows.push(Row::Header("options.video.display.header"));
                rows.extend(pairs(&[
                    Opt::MaxFps,
                    Opt::Vsync,
                    Opt::InactivityFps,
                    Opt::GuiScale,
                    Opt::Fullscreen,
                    Opt::Gamma,
                ]));
                rows.push(Row::Header("options.video.quality.header"));
                rows.push(Row::Big(Opt::Preset));
                rows.extend(pairs(&[
                    Opt::BiomeBlend,
                    Opt::RenderDistance,
                    Opt::ChunkBuilder,
                    Opt::SimulationDistance,
                    Opt::SmoothLighting,
                    Opt::Clouds,
                    Opt::Particles,
                    Opt::Mipmaps,
                    Opt::EntityShadows,
                    Opt::EntityDistance,
                    Opt::MenuBlur,
                    Opt::CloudRange,
                    Opt::CutoutLeaves,
                    Opt::ImprovedTransparency,
                    Opt::WeatherRadius,
                ]));
                rows.push(Row::Header("options.video.preferences.header"));
                rows.extend(pairs(&[
                    Opt::Autosave,
                    Opt::Vignette,
                    Opt::AttackIndicator,
                    Opt::ChunkFade,
                ]));
                self.filter_option_rows(rows)
            }
            Page::Sound => {
                let mut rows = vec![Row::Big(Opt::Volume(0))];
                let others: Vec<Opt> = (1..SOUND_SOURCES.len()).map(Opt::Volume).collect();
                rows.extend(pairs(&others));
                rows.extend(pairs(&[Opt::ShowSubtitles]));
                // SoundOptionsScreen: Music Frequency starts the next row (with
                // Music Toast, not in Horizon yet).
                rows.extend(pairs(&[Opt::MusicFrequency]));
                rows
            }
            Page::Touch => {
                let touch_only: Vec<TouchOpt> = TouchOpt::ALL
                    .into_iter()
                    .filter(|&o| o != TouchOpt::ModAutoConvert)
                    .collect();
                let mut rows: Vec<Row> = touch_only
                    .chunks(2)
                    .map(|c| {
                        let a = touch_option_widget(s, c[0], 0.0, 0.0, 150.0);
                        let b = c
                            .get(1)
                            .map(|&o| touch_option_widget(s, o, 0.0, 0.0, 150.0));
                        Row::Buttons(a, b)
                    })
                    .collect();
                let customize = button(
                    0.0,
                    0.0,
                    310.0,
                    Text::literal("Customize Controls..."),
                    Act::CustomizeTouch,
                );
                let customize = if self.in_world {
                    customize
                } else {
                    inactive(customize)
                };
                rows.push(Row::Buttons(customize, None));
                rows
            }
            Page::Controls => {
                let mut rows = vec![Row::Buttons(
                    button(
                        0.0,
                        0.0,
                        150.0,
                        tr("options.mouse_settings"),
                        Act::Push(Page::Mouse),
                    ),
                    Some(button(
                        0.0,
                        0.0,
                        150.0,
                        tr("controls.keybinds"),
                        Act::Push(Page::KeyBinds),
                    )),
                )];
                rows.extend(pairs(&[
                    Opt::ToggleCrouch,
                    Opt::ToggleSprint,
                    Opt::AutoJump,
                ]));
                // Horizon's controller & touch pages, after vanilla's rows.
                rows.push(Row::Buttons(
                    button(
                        0.0,
                        0.0,
                        150.0,
                        Text::literal("Controller Settings..."),
                        Act::Push(Page::Controller),
                    ),
                    Some(button(
                        0.0,
                        0.0,
                        150.0,
                        Text::literal("Touch Controls..."),
                        Act::Push(Page::Touch),
                    )),
                ));
                self.filter_option_rows(rows)
            }
            Page::Controller => {
                let mut rows = vec![Row::Buttons(
                    button(
                        0.0,
                        0.0,
                        310.0,
                        Text::literal("Controller Binds..."),
                        Act::Push(Page::PadBinds),
                    ),
                    None,
                )];
                rows.extend(pairs(&[
                    Opt::PadEnabled,
                    Opt::PadVibration,
                    Opt::PadAdaptiveTriggers,
                    Opt::PadLightbar,
                    Opt::PadLookSensitivity,
                    Opt::PadToggleSneak,
                    Opt::PadInvertX,
                    Opt::PadInvertY,
                    Opt::PadMoveDeadzone,
                    Opt::PadLookDeadzone,
                    Opt::PadGlyphs,
                    Opt::PadMenuNav,
                    Opt::PadKeyboard,
                ]));
                rows
            }
            Page::Mouse => pairs(MOUSE_OPTIONS),
            Page::Chat => pairs(&[
                Opt::ChatVisibility,
                Opt::ChatColors,
                Opt::ChatLinks,
                Opt::ChatLinksPrompt,
                Opt::ChatOpacity,
                Opt::TextBackgroundOpacity,
                Opt::ChatScale,
                Opt::ChatLineSpacing,
                Opt::ChatWidth,
                Opt::ChatHeightFocused,
                Opt::ChatHeightUnfocused,
                Opt::AutoSuggestions,
                Opt::HideMatchedNames,
                Opt::ReducedDebugInfo,
                Opt::OnlySecureChat,
                Opt::SaveChatDrafts,
            ]),
            Page::Accessibility => {
                let mut rows = vec![Row::Buttons(
                    option_widget(s, Opt::Narrator, 0.0, 0.0, 150.0),
                    Some(button(
                        0.0,
                        0.0,
                        150.0,
                        tr("options.controls"),
                        Act::Push(Page::Controls),
                    )),
                )];
                rows.extend(pairs(&ACCESSIBILITY_OPTIONS[1..]));
                rows
            }
            Page::Font => pairs(&[Opt::ForceUnicode, Opt::JapaneseGlyphs]),
            Page::Mods => {
                let mut rows = vec![
                    Row::Buttons(
                        button(
                            0.0,
                            0.0,
                            150.0,
                            Text::literal("Import File"),
                            Act::ImportFile(CatalogKind::Mods),
                        ),
                        Some(button(
                            0.0,
                            0.0,
                            150.0,
                            Text::literal("Online Catalog"),
                            Act::OpenCatalog(CatalogKind::Mods),
                        )),
                    ),
                    Row::Buttons(
                        button(
                            0.0,
                            0.0,
                            310.0,
                            TouchOpt::ModAutoConvert.label(s),
                            Act::TouchCycle(TouchOpt::ModAutoConvert),
                        ),
                        None,
                    ),
                ];
                if let Some((msg, _)) = &self.status_banner {
                    rows.push(Row::Note(msg.clone()));
                }
                if s.mods.installed.is_empty() {
                    rows.push(Row::Header(
                        "No mods: put .hmod files in the horizon-mods folder",
                    ));
                    return rows;
                }
                rows.extend(
                    s.mods
                        .installed
                        .iter()
                        .enumerate()
                        .map(|(i, installed)| {
                            let mut label = Text::literal(format!("{}: ", installed.title))
                                .append(on_off(s.mods.is_on(i)));
                            if installed.problem.is_some() {
                                label = label.append(" (Stopped)");
                            } else if installed.dev {
                                label = label.append(" (Dev)");
                            }
                            let dead = installed.dev || installed.id.is_empty();
                            if installed.has_settings {
                                let toggle = button(0.0, 0.0, 150.0, label, Act::ToggleMod(i));
                                let settings = button(
                                    0.0,
                                    0.0,
                                    150.0,
                                    Text::literal("Settings"),
                                    Act::ModSettings(i),
                                );
                                Row::Buttons(
                                    if dead { inactive(toggle) } else { toggle },
                                    Some(settings),
                                )
                            } else if !installed.dev && !installed.file.is_empty() {
                                let toggle = button(0.0, 0.0, 240.0, label, Act::ToggleMod(i));
                                let del = button(
                                    0.0,
                                    0.0,
                                    62.0,
                                    Text::literal("Delete"),
                                    Act::DeleteMod(i),
                                );
                                Row::Buttons(
                                    if dead { inactive(toggle) } else { toggle },
                                    Some(del),
                                )
                            } else {
                                let widget = button(0.0, 0.0, 310.0, label, Act::ToggleMod(i));
                                Row::Buttons(if dead { inactive(widget) } else { widget }, None)
                            }
                        }),
                );
                rows
            }
            Page::ShaderPacks => {
                let mut rows = vec![Row::Buttons(
                    button(
                        0.0,
                        0.0,
                        150.0,
                        Text::literal("Import File"),
                        Act::ImportFile(CatalogKind::Shaders),
                    ),
                    Some(button(
                        0.0,
                        0.0,
                        150.0,
                        Text::literal("Online Catalog"),
                        Act::OpenCatalog(CatalogKind::Shaders),
                    )),
                )];
                if let Some((msg, _)) = &self.status_banner {
                    rows.push(Row::Note(msg.clone()));
                }
                if s.shader_packs.is_empty() {
                    rows.push(Row::Header(
                        "No shader packs: put them in the shaderpacks folder",
                    ));
                    return rows;
                }
                rows.extend(s.shader_packs.iter().enumerate().map(|(i, pack)| {
                    let kind = match pack.kind {
                        crate::shader_pack_list::Kind::Horizon => " (Horizon)",
                        crate::shader_pack_list::Kind::Classic => "",
                    };
                    let label = Text::literal(format!("{}{kind}: ", pack.title))
                        .append(on_off(s.horizon.shader_pack == pack.file));
                    let pick = button(0.0, 0.0, 240.0, label, Act::PickShaderPack(i));
                    let del = button(
                        0.0,
                        0.0,
                        62.0,
                        Text::literal("Delete"),
                        Act::DeleteShaderPack(i),
                    );
                    Row::Buttons(pick, Some(del))
                }));
                rows
            }
            _ => {
                let _ = s;
                Vec::new()
            }
        }
    }
    /// Build every widget of the current page.
    fn layout(&mut self, s: &Settings, w: f32, h: f32) -> (Vec<Widget>, f32, f32, f32) {
        let mut out = Vec::new();
        let page = self.page();
        let cx = (w / 2.0).floor();
        if matches!(page, Page::Video | Page::Controls | Page::KeyBinds) {
            self.settings_search.x = cx - 100.0;
            self.settings_search.y = 17.0;
        }
        let done = |y: f32| button(cx - 100.0, y, 200.0, tr("gui.done"), Act::Done);
        // (list top, list bottom, content height)
        let (mut top, mut bottom, mut content) = (33.0, h - 33.0, 0.0);
        match page {
            Page::Main => {
                out.push(Widget {
                    x: 0.0,
                    y: 12.0,
                    w,
                    h: 9.0,
                    kind: WKind::Text {
                        text: tr("options.title"),
                        color: u32::MAX,
                        centered: true,
                    },
                    list: false,
                });
                out.push(option_widget(s, Opt::Fov, cx - 154.0, 29.0, 150.0));
                out.push(inactive(button(
                    cx + 4.0,
                    29.0,
                    150.0,
                    tr("options.online"),
                    Act::None,
                )));
                let entries = [
                    ("options.skinCustomisation", None),
                    ("options.sounds", Some(Page::Sound)),
                    ("options.video", Some(Page::Video)),
                    ("options.controls", Some(Page::Controls)),
                    ("options.language", Some(Page::Language)),
                    ("options.chat", Some(Page::Chat)),
                    ("options.resourcepack", Some(Page::Packs)),
                    ("options.accessibility", Some(Page::Accessibility)),
                    // Vanilla's Telemetry Data and Credits slots: Horizon's
                    // settings and its mods, as a mod adds its button here.
                    // Credits & Attribution (WinScreen's credits) follows them.
                    ("Mods...", Some(Page::Mods)),
                    ("Shader Packs...", Some(Page::ShaderPacks)),
                    ("Horizon Settings...", Some(Page::Horizon)),
                    ("options.credits_and_attribution", Some(Page::Credits)),
                ];
                let rows = entries.len().div_ceil(2) as f32;
                let gy = (61.0 + 30.0f32).min(h - 33.0 - rows * 24.0);
                for (i, (key, page)) in entries.iter().enumerate() {
                    let x = cx - 158.0 + 4.0 + (i % 2) as f32 * 158.0;
                    let y = gy + (i / 2) as f32 * 24.0;
                    let b = button(x, y, 150.0, tr(key), page.map_or(Act::None, Act::Push));
                    out.push(if page.is_some() { b } else { inactive(b) });
                }
                out.push(done(h - 27.0));
                top = 0.0;
                bottom = 0.0;
            }
            Page::Credits => {
                // CreditsAndAttributionScreen: the title header, three 210-wide
                // buttons 8 apart (HeaderAndFooterLayout: 30 below the header
                // unless the footer is closer), Done.
                out.push(Widget {
                    x: 0.0,
                    y: 12.0,
                    w,
                    h: 9.0,
                    kind: WKind::Text {
                        text: tr(Self::title(page)),
                        color: u32::MAX,
                        centered: true,
                    },
                    list: false,
                });
                let y = (33.0 + 30.0f32).min(h - 33.0 - 76.0);
                let x = cx - 105.0;
                out.push(button(
                    x,
                    y,
                    210.0,
                    tr("credits_and_attribution.button.credits"),
                    Act::Credits,
                ));
                // ConfirmLinkScreen to minecraft.net: Horizon opens no links.
                for (i, key) in [
                    "credits_and_attribution.button.attribution",
                    "credits_and_attribution.button.licenses",
                ]
                .into_iter()
                .enumerate()
                {
                    let y = y + 28.0 * (i + 1) as f32;
                    out.push(inactive(button(x, y, 210.0, tr(key), Act::None)));
                }
                out.push(done(h - 27.0));
                top = 0.0;
                bottom = 0.0;
            }
            Page::KeyBinds => {
                top = 38.0;
                out.push(Widget {
                    x: 0.0,
                    y: 4.0,
                    w,
                    h: 9.0,
                    kind: WKind::Text {
                        text: tr(Self::title(page)),
                        color: u32::MAX,
                        centered: true,
                    },
                    list: false,
                });
                let mut mappings: Vec<(&str, &str)> =
                    MAPPINGS.iter().map(|(n, _, c)| (*n, *c)).collect();
                let query = self.settings_search.value.to_lowercase();
                mappings.retain(|(name, _)| {
                    query.is_empty() || lang::get(name).to_lowercase().contains(&query)
                });
                mappings.sort_by(|a, b| {
                    let ca = CATEGORIES.iter().position(|c| *c == a.1).unwrap_or(99);
                    let cb = CATEGORIES.iter().position(|c| *c == b.1).unwrap_or(99);
                    ca.cmp(&cb)
                        .then_with(|| lang::get(a.0).cmp(&lang::get(b.0)))
                });
                let row_left = cx - 170.0;
                let scrollbar_x = row_left + 340.0 + 6.0 + 2.0;
                let list_start = out.len();
                let mut y = top + 2.0 - self.scroll;
                let mut last_category = "";
                for (name, category) in mappings {
                    if category != last_category {
                        last_category = category;
                        let label =
                            Text::translate(&format!("key.category.minecraft.{category}"), &[])
                                .with_style(&Style {
                                    bold: Some(true),
                                    underlined: Some(true),
                                    ..Style::default()
                                });
                        out.push(Widget {
                            x: 0.0,
                            y: y + 7.0,
                            w,
                            h: 9.0,
                            kind: WKind::Text {
                                text: label,
                                color: u32::MAX,
                                centered: true,
                            },
                            list: false,
                        });
                        y += 20.0;
                    }
                    out.push(Widget {
                        x: row_left + 2.0,
                        y: y + 6.0,
                        w: 200.0,
                        h: 9.0,
                        kind: WKind::Text {
                            text: tr(name),
                            color: u32::MAX,
                            centered: false,
                        },
                        list: false,
                    });
                    let key = s.keys.get(name).to_owned();
                    let mut message = keybinds::display_name(&key);
                    let conflicts = s.keys.conflicts(name);
                    if !conflicts.is_empty() {
                        message = Text::literal("[ ")
                            .append(message.with_color(text::WHITE))
                            .append(" ]")
                            .with_color(text::YELLOW);
                    }
                    if self.selected_key == Some(name) {
                        message = Text::literal("> ")
                            .append(message.with_style(&Style {
                                color: Some(text::WHITE),
                                underlined: Some(true),
                                ..Style::default()
                            }))
                            .append(" <")
                            .with_color(text::YELLOW);
                    }
                    let reset_x = scrollbar_x - 50.0 - 10.0;
                    let change_x = reset_x - 5.0 - 75.0;
                    let name_static = MAPPINGS.iter().find(|m| m.0 == name).map_or("", |m| m.0);
                    out.push(button(change_x, y, 75.0, message, Act::Key(name_static)));
                    if !conflicts.is_empty() {
                        out.push(Widget {
                            x: change_x - 6.0,
                            y: y + 1.0,
                            w: 3.0,
                            h: 18.0,
                            kind: WKind::Text {
                                text: Text::empty(),
                                color: rgba(255, 255, 0, 255),
                                centered: false,
                            },
                            list: false,
                        });
                    }
                    let reset = button(
                        reset_x,
                        y,
                        50.0,
                        tr("controls.reset"),
                        Act::ResetKey(name_static),
                    );
                    out.push(if s.keys.is_default(name) {
                        inactive(reset)
                    } else {
                        reset
                    });
                    y += 20.0;
                }
                content = y + self.scroll - top + 2.0;
                out[list_start..].iter_mut().for_each(|w| w.list = true);
                out.push(button(
                    cx - 154.0,
                    h - 27.0,
                    150.0,
                    tr("controls.resetAll"),
                    Act::ResetKeys,
                ));
                out.push(button(cx + 4.0, h - 27.0, 150.0, tr("gui.done"), Act::Done));
            }
            Page::PadBinds => {
                out.push(Widget {
                    x: 0.0,
                    y: 12.0,
                    w,
                    h: 9.0,
                    kind: WKind::Text {
                        text: tr(Self::title(page)),
                        color: u32::MAX,
                        centered: true,
                    },
                    list: false,
                });
                let row_left = cx - 170.0;
                let scrollbar_x = row_left + 340.0 + 6.0 + 2.0;
                let list_start = out.len();
                let mut y = top + 2.0 - self.scroll;
                let pad = &s.controller;
                for (action, _) in gamepad::ACTIONS {
                    out.push(Widget {
                        x: row_left + 2.0,
                        y: y + 6.0,
                        w: 200.0,
                        h: 9.0,
                        kind: WKind::Text {
                            text: tr(gamepad::action_caption(action)),
                            color: u32::MAX,
                            centered: false,
                        },
                        list: false,
                    });
                    let mut message = match pad.binding(action) {
                        Some(b) => {
                            let [r, g, bl] = b.color(self.pad_style);
                            Text::literal(b.label(self.pad_style))
                                .with_color(u32::from(r) << 16 | u32::from(g) << 8 | u32::from(bl))
                        }
                        None => tr("key.keyboard.unknown"),
                    };
                    if pad.conflicts(action) {
                        message = Text::literal("[ ")
                            .append(message)
                            .append(" ]")
                            .with_color(text::YELLOW);
                    }
                    if self.selected_pad_action == Some(*action) {
                        message = Text::literal("> ")
                            .append(message.with_style(&Style {
                                underlined: Some(true),
                                ..Style::default()
                            }))
                            .append(" <")
                            .with_color(text::YELLOW);
                    }
                    let reset_x = scrollbar_x - 50.0 - 10.0;
                    let change_x = reset_x - 5.0 - 75.0;
                    out.push(button(change_x, y, 75.0, message, Act::PadKey(action)));
                    let reset = button(
                        reset_x,
                        y,
                        50.0,
                        tr("controls.reset"),
                        Act::ResetPadKey(action),
                    );
                    out.push(if pad.is_default(action) {
                        inactive(reset)
                    } else {
                        reset
                    });
                    y += 20.0;
                }
                content = y + self.scroll - top + 2.0;
                out[list_start..].iter_mut().for_each(|w| w.list = true);
                out.push(button(
                    cx - 154.0,
                    h - 27.0,
                    150.0,
                    tr("controls.resetAll"),
                    Act::ResetPadKeys,
                ));
                out.push(button(cx + 4.0, h - 27.0, 150.0, tr("gui.done"), Act::Done));
            }
            Page::Language => {
                top = 36.0;
                bottom = h - 53.0;
                out.push(Widget {
                    x: 0.0,
                    y: 4.0,
                    w,
                    h: 9.0,
                    kind: WKind::Text {
                        text: tr(Self::title(page)),
                        color: u32::MAX,
                        centered: true,
                    },
                    list: false,
                });
                self.language_search.x = cx - 100.0;
                self.language_search.y = 17.0;
                let query = self.language_search.value.to_lowercase();
                let current = self
                    .language_choice
                    .clone()
                    .unwrap_or_else(|| s.language.clone());
                if std::mem::take(&mut self.center_language)
                    && let Some(i) = self.languages.iter().position(|l| l.code == current)
                {
                    // AbstractSelectionList.centerScrollOn.
                    self.scroll = (i as f32 * 18.0 + 9.0 - (bottom - top) / 2.0).max(0.0);
                }
                let list_start = out.len();
                let mut y = top + 2.0 - self.scroll;
                for l in &self.languages {
                    if !query.is_empty()
                        && !l.label().to_lowercase().contains(&query)
                        && !l.code.contains(&query)
                    {
                        continue;
                    }
                    out.push(Widget {
                        x: cx - 110.0,
                        y,
                        w: 220.0,
                        h: 18.0,
                        kind: WKind::LanguageRow {
                            label: Text::literal(l.label()),
                            selected: l.code == current,
                            code: l.code.clone(),
                        },
                        list: false,
                    });
                    y += 18.0;
                }
                content = y + self.scroll - top + 2.0;
                out[list_start..].iter_mut().for_each(|w| w.list = true);
                out.push(Widget {
                    x: 0.0,
                    y: h - 45.0,
                    w,
                    h: 9.0,
                    kind: WKind::Text {
                        text: tr("options.languageAccuracyWarning"),
                        color: rgba(0xBA, 0xBA, 0xBA, 255),
                        centered: true,
                    },
                    list: false,
                });
                out.push(button(
                    cx - 154.0,
                    h - 28.0,
                    150.0,
                    tr("options.font"),
                    Act::Push(Page::Font),
                ));
                out.push(button(cx + 4.0, h - 28.0, 150.0, tr("gui.done"), Act::Done));
            }
            // Drawn by `pack_screen` / `draw_catalog_desktop`.
            Page::Packs | Page::OnlineCatalog(_) => {}
            _ => {
                if matches!(page, Page::Video | Page::Controls) {
                    top = 38.0;
                }
                out.push(Widget {
                    x: 0.0,
                    y: if matches!(page, Page::Video | Page::Controls) {
                        4.0
                    } else {
                        12.0
                    },
                    w,
                    h: 9.0,
                    kind: WKind::Text {
                        text: tr(Self::title(page)),
                        color: u32::MAX,
                        centered: true,
                    },
                    list: false,
                });
                let list_start = out.len();
                let mut y = top + 2.0 - self.scroll;
                for row in self.list_rows(s) {
                    match row {
                        Row::Header(key) => {
                            let padding = if y + self.scroll <= top + 2.0 {
                                0.0
                            } else {
                                18.0
                            };
                            let label = tr(key).with_style(&Style {
                                bold: Some(true),
                                underlined: Some(true),
                                ..Style::default()
                            });
                            out.push(Widget {
                                x: 0.0,
                                y: y + 2.0 + padding + 4.0,
                                w,
                                h: 9.0,
                                kind: WKind::Text {
                                    text: label,
                                    color: u32::MAX,
                                    centered: true,
                                },
                                list: false,
                            });
                            y += padding + 18.0;
                        }
                        Row::Note(text) => {
                            out.push(Widget {
                                x: 0.0,
                                y: y + 4.0,
                                w,
                                h: 9.0,
                                kind: WKind::Text {
                                    text: Text::literal(text),
                                    color: 0xFFA0A0A0,
                                    centered: true,
                                },
                                list: false,
                            });
                            y += 16.0;
                        }
                        Row::Big(opt) => {
                            out.push(option_widget(s, opt, cx - 155.0, y + 2.0, 310.0));
                            y += 25.0;
                        }
                        Row::Pair(a, b) => {
                            out.push(option_widget(s, a, cx - 155.0, y + 2.0, 150.0));
                            if let Some(b) = b {
                                out.push(option_widget(s, b, cx + 5.0, y + 2.0, 150.0));
                            }
                            y += 25.0;
                        }
                        Row::Buttons(mut a, b) => {
                            a.x = cx - 155.0;
                            a.y = y + 2.0;
                            out.push(a);
                            if let Some(mut b) = b {
                                b.x = cx + 5.0;
                                b.y = y + 2.0;
                                out.push(b);
                            }
                            y += 25.0;
                        }
                    }
                }
                content = y + self.scroll - top + 2.0;
                out[list_start..].iter_mut().for_each(|w| w.list = true);
                let folder = if cfg!(target_os = "android") {
                    None
                } else {
                    match page {
                        Page::Mods => Some(("Open Mod Folder", Act::OpenModFolder)),
                        Page::ShaderPacks => Some(("Open Pack Folder", Act::OpenShaderPackFolder)),
                        _ => None,
                    }
                };
                if let Some((label, act)) = folder {
                    out.push(button(
                        cx - 154.0,
                        h - 27.0,
                        150.0,
                        Text::literal(label),
                        act,
                    ));
                    out.push(button(cx + 4.0, h - 27.0, 150.0, tr("gui.done"), Act::Done));
                } else {
                    out.push(done(h - 27.0));
                }
            }
        }
        // Layout may change the offset (language centering), or the list may
        // shrink after a resize/search. Correct the rows in this same frame.
        let previous_scroll = self.scroll;
        self.clamp_scroll(top, bottom, content);
        for widget in &mut out {
            if widget.list {
                widget.y += previous_scroll - self.scroll;
            }
        }
        (out, top, bottom, content)
    }
    fn clamp_scroll(&mut self, top: f32, bottom: f32, content: f32) {
        let max = (content - (bottom - top)).max(0.0);
        self.scroll = self.scroll.clamp(0.0, max);
    }
    pub fn draw(
        &mut self,
        s: &Settings,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        cursor: (f32, f32),
    ) {
        let (w, h) = (batch.width, batch.height);
        self.last_scale = batch.scale.max(1.0);
        if let Some(error) = &self.resource_error {
            if ore_ui::mobile_ui_active() {
                let insets = ore_ui::safe_insets_gui(batch.scale);
                let [sx, sy, sw, sh] = insets.content_rect(w, h);
                ore_ui::screen_backdrop(batch, atlas, self.in_world);
                let pw = (sw - 24.0).clamp(200.0, 340.0).floor();
                let ph = (sh - 24.0).clamp(120.0, 200.0).floor();
                let px = (sx + (sw - pw) / 2.0).floor();
                let py = (sy + (sh - ph) / 2.0).floor();
                ore_ui::panel(batch, atlas, px, py, pw, ph, true);
                ore_ui::header_bar_text(
                    batch,
                    atlas,
                    px,
                    py,
                    pw,
                    24.0,
                    &tr("resourcePack.load_fail"),
                    true,
                );
                let lines = atlas.font.split(&Text::literal(error), (pw - 20.0).max(40.0));
                let limit = ((ph - 66.0) / 10.0).max(1.0) as usize;
                let fg = ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY);
                for (i, line) in lines.iter().take(limit).enumerate() {
                    let lw = atlas.font.width_text(line);
                    batch.text_styled(
                        atlas,
                        line,
                        px + ((pw - lw) / 2.0).floor(),
                        py + 32.0 + i as f32 * 10.0,
                        fg,
                        true,
                    );
                }
                let bw = (pw - 32.0).clamp(100.0, 180.0).floor();
                let bx = px + ((pw - bw) / 2.0).floor();
                let by = py + ph - 30.0;
                let hover = ore_ui::rect_contains_touch(bx, by, bw, 22.0, cursor.0, cursor.1);
                ore_ui::button_text(
                    batch,
                    atlas,
                    bx,
                    by,
                    bw,
                    22.0,
                    &tr("gui.done"),
                    ore_ui::ButtonVariant::Primary,
                    true,
                    hover,
                    false,
                );
                return;
            }
            ui::menu_background(batch, atlas, 0.0, 0.0, w, h, self.in_world);
            let title = tr("resourcePack.load_fail");
            batch.text_styled(
                atlas,
                &title,
                ((w - atlas.font.width_text(&title)) / 2.0).floor(),
                30.0,
                u32::MAX,
                true,
            );
            let lines = atlas.font.split(&Text::literal(error), (w - 50.0).max(1.0));
            let limit = ((h - 110.0) / 9.0).max(1.0) as usize;
            for (i, line) in lines.iter().take(limit).enumerate() {
                batch.text_styled(
                    atlas,
                    line,
                    ((w - atlas.font.width_text(line)) / 2.0).floor(),
                    60.0 + i as f32 * 9.0,
                    u32::MAX,
                    true,
                );
            }
            ui::button(
                batch,
                atlas,
                w / 2.0 - 100.0,
                h - 28.0,
                200.0,
                20.0,
                &tr("gui.done"),
                true,
                ui::hovered(cursor, w / 2.0 - 100.0, h - 28.0, 200.0, 20.0),
            );
            return;
        }
        if let Some(level) = Self::graphics_level(self.page()) {
            self.graphics
                .draw(level, s, batch, atlas, cursor, self.in_world);
            return;
        }
        if self.page() == Page::Packs {
            let blink = self.pack_focus.elapsed().as_millis() as u64;
            if ore_ui::mobile_ui_active() {
                let packs = self.packs(atlas, (w, h));
                packs.draw_ore_ui(batch, atlas, cursor, blink);
                if let Some((msg, _)) = &self.status_banner {
                    let insets = ore_ui::safe_insets_gui(batch.scale);
                    let [sx, sy, sw, _] = insets.content_rect(w, h);
                    let bw = (HudBatch::text_width(atlas, msg) + 16.0_f32)
                        .clamp(120.0_f32, (sw - 16.0_f32).max(120.0_f32))
                        .floor();
                    let bx = (sx + (sw - bw) * 0.5_f32).floor();
                    let by = sy + 28.0_f32;
                    ore_ui::fill_argb(batch, atlas, bx, by, bw, 16.0_f32, ore_ui::BG_PANEL_DARK);
                    ore_ui::border_1px(batch, atlas, bx, by, bw, 16.0_f32, ore_ui::accent_bright());
                    let tw = HudBatch::text_width(atlas, msg);
                    batch.text(
                        atlas,
                        msg,
                        bx + ((bw - tw) * 0.5_f32).floor(),
                        by + 4.0_f32,
                        ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY),
                        true,
                    );
                }
                return;
            }
            ui::menu_background(batch, atlas, 0.0, 0.0, w, h, self.in_world);
            let m = crate::screen_draw::Measure(&atlas.font);
            let mouse = (cursor.0.floor() as i32, cursor.1.floor() as i32);
            let packs = self.packs(atlas, (w, h));
            let mut draws = packs.draw(&m, mouse, blink);
            packs.bind_icons(&mut draws, atlas, &mut batch.patches);
            crate::screen_draw::paint(batch, atlas, &draws);
            return;
        }
        if ore_ui::mobile_ui_active() {
            self.draw_mobile(s, batch, atlas, cursor);
            return;
        }
        if let Page::OnlineCatalog(kind) = self.page() {
            self.draw_catalog_desktop(kind, batch, atlas, cursor);
            return;
        }
        let (widgets, top, bottom, content) = self.layout(s, w, h);
        let in_world = self.in_world;
        ui::menu_background(batch, atlas, 0.0, 0.0, w, h, in_world);
        let list = bottom > top;
        if list {
            ui::list_background(batch, atlas, top, bottom, in_world);
        }
        let visible = |wd: &Widget| !wd.list || (wd.y < bottom && wd.y + wd.h > top);
        let mut tooltip = None;
        for wd in &widgets {
            if !visible(wd) {
                continue;
            }
            let start = batch.vertices.len();
            let hover = ui::hovered(cursor, wd.x, wd.y, wd.w, wd.h)
                && (!wd.list || cursor.1 >= top && cursor.1 < bottom);
            if hover {
                if let WKind::Button {
                    act: Act::Extra(item),
                    ..
                } = &wd.kind
                {
                    tooltip = Some(atlas.font.split(&Text::literal(item.description()), 170.0));
                }
                if let WKind::Button {
                    act: Act::Push(page),
                    ..
                } = &wd.kind
                    && let Some(text) = horizon_page_tooltip(*page)
                {
                    tooltip = Some(atlas.font.split(&Text::literal(text), 170.0));
                }
                let key = match &wd.kind {
                    WKind::Button {
                        act: Act::Cycle(opt),
                        ..
                    }
                    | WKind::Slider { opt, .. } => Some(opt.tooltip_key(s)),
                    WKind::Button {
                        act: Act::Push(Page::Language),
                        ..
                    } => Some("options.language.tooltip".into()),
                    WKind::Button {
                        act: Act::Push(Page::Accessibility),
                        ..
                    } => Some("options.accessibility.tooltip".into()),
                    _ => None,
                };
                if let Some(key) = key.filter(|key| lang::has(key)) {
                    tooltip = Some(atlas.font.split(&tr(&key), 170.0));
                }
                if let WKind::Button {
                    act: Act::Cycle(opt),
                    ..
                } = &wd.kind
                    && !opt.available()
                {
                    tooltip = Some(atlas.font.split(
                        &Text::literal("This feature is not yet available in Horizon."),
                        170.0,
                    ));
                }
                if let WKind::Button {
                    act: Act::ToggleMod(i),
                    ..
                } = &wd.kind
                    && let Some(installed) = s.mods.installed.get(*i)
                {
                    let description = installed
                        .problem
                        .as_deref()
                        .unwrap_or(&installed.description);
                    tooltip = Some(atlas.font.split(
                        &Text::literal(format!("{}\n{description}", installed.title)),
                        170.0,
                    ));
                }
            }
            match &wd.kind {
                WKind::Button { label, active, act } => {
                    ui::button(batch, atlas, wd.x, wd.y, wd.w, wd.h, label, *active, hover);
                    if hover && let Act::Key(name) = act {
                        let conflicts = s.keys.conflicts(name);
                        if !conflicts.is_empty() {
                            let names = conflicts
                                .iter()
                                .map(|c| lang::get(c))
                                .collect::<Vec<_>>()
                                .join(", ");
                            let full = Text::translate(
                                "controls.keybinds.duplicateKeybinds",
                                &[Text::literal(names)],
                            );
                            tooltip = Some(
                                full.plain()
                                    .split('\n')
                                    .map(|l| Text::literal(l.to_owned()))
                                    .collect::<Vec<_>>(),
                            );
                        }
                    }
                }
                WKind::Slider { label, value, opt } => {
                    let dragging = self.dragging == Some(*opt);
                    let shown = self.slider_shown(*opt, *value);
                    ui::slider(
                        batch,
                        atlas,
                        wd.x,
                        wd.y,
                        wd.w,
                        label,
                        shown,
                        hover || dragging,
                        true,
                    );
                }
                WKind::TouchSlider { label, value, opt } => {
                    let dragging = self.dragging_touch == Some(*opt);
                    if *opt == TouchOpt::AccentHue {
                        ore_ui::hue_slider(
                            batch,
                            atlas,
                            wd.x,
                            wd.y,
                            wd.w,
                            wd.h,
                            s.accent_hue,
                            !s.accent_monet,
                            hover || dragging,
                        );
                        let hue_text = format!(
                            "Hue: {}°",
                            s.accent_hue.clamp(0.0_f32, 360.0_f32).round() as i32
                        );
                        let tw = HudBatch::text_width(atlas, &hue_text);
                        batch.text(
                            atlas,
                            &hue_text,
                            wd.x + ((wd.w - tw) * 0.5_f32).floor(),
                            wd.y + 6.0_f32,
                            ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY),
                            true,
                        );
                    } else {
                        ui::slider(
                            batch,
                            atlas,
                            wd.x,
                            wd.y,
                            wd.w,
                            label,
                            *value,
                            hover || dragging,
                            true,
                        );
                    }
                }
                WKind::Text {
                    text,
                    color,
                    centered,
                } => {
                    if text.is_empty() {
                        batch.fill(atlas, wd.x, wd.y, wd.w, wd.h, *color);
                    } else if *centered {
                        let tw = atlas.font.width_text(text);
                        batch.text_styled(
                            atlas,
                            text,
                            wd.x + ((wd.w - tw) / 2.0).floor(),
                            wd.y,
                            *color,
                            true,
                        );
                    } else {
                        batch.text_styled(atlas, text, wd.x, wd.y, *color, true);
                    }
                }
                WKind::LanguageRow {
                    label, selected, ..
                } => {
                    let rect = [wd.x, wd.y, wd.w, wd.h];
                    crate::widgets::record_as(
                        &label.plain(),
                        rect,
                        true,
                        crate::widgets::Kind::Row,
                    );
                    crate::widgets::target_as(rect, crate::widgets::Kind::Row);
                    if *selected {
                        batch.fill(atlas, wd.x, wd.y, wd.w, wd.h, u32::MAX);
                        batch.fill(
                            atlas,
                            wd.x + 1.0,
                            wd.y + 1.0,
                            wd.w - 2.0,
                            wd.h - 2.0,
                            rgba(0, 0, 0, 255),
                        );
                    }
                    let tw = atlas.font.width_text(label);
                    batch.text_styled(
                        atlas,
                        label,
                        wd.x + ((wd.w - tw) / 2.0).floor(),
                        wd.y + 2.0 + 7.0 - 4.0,
                        u32::MAX,
                        true,
                    );
                }
            }
            if wd.list && (wd.y < top || wd.y + wd.h > bottom) {
                batch.clip_since(start, 0.0, top, w, bottom);
            }
        }
        if list {
            ui::separators(batch, atlas, top, bottom, in_world);
            let sx = self.scrollbar_x(w);
            ui::scrollbar(batch, atlas, sx, top, bottom, content, self.scroll);
        }
        if self.page() == Page::Language {
            let mut search = self.language_search.clone();
            search.draw(batch, atlas, None);
            if search.value.is_empty() && !search.focused {
                batch.text_styled(
                    atlas,
                    &tr("gui.language.search").with_color(text::GRAY).italic(),
                    search.text_x(),
                    search.text_y(),
                    u32::MAX,
                    true,
                );
            }
            self.language_search = search;
        }
        if matches!(self.page(), Page::Video | Page::Controls | Page::KeyBinds) {
            let mut search = self.settings_search.clone();
            search.draw(batch, atlas, None);
            if search.value.is_empty() && !search.focused {
                batch.text_styled(
                    atlas,
                    &Text::literal("Search settings...")
                        .with_color(text::GRAY)
                        .italic(),
                    search.text_x(),
                    search.text_y(),
                    u32::MAX,
                    true,
                );
            }
            self.settings_search = search;
        }
        if let Some(lines) = tooltip {
            ui::tooltip(batch, atlas, &lines, cursor);
        }
    }
    /// Mouse press/drag. Returns events for the game.
    pub fn click(
        &mut self,
        s: &mut Settings,
        atlas: &HudAtlas,
        x: f32,
        y: f32,
        size: (f32, f32),
        framebuffer: [i32; 2],
        drag: bool,
        right: bool,
    ) -> Vec<Event> {
        if self.last_scale <= 0.0 && size.0 > 0.0 {
            self.last_scale = (framebuffer[0] as f32 / size.0).max(1.0);
        }
        if self.resource_error.is_some() {
            if !drag && !right {
                let hit = if ore_ui::mobile_ui_active() {
                    let insets = ore_ui::safe_insets_gui(self.last_scale.max(1.0));
                    let [sx, sy, sw, sh] = insets.content_rect(size.0, size.1);
                    let pw = (sw - 24.0).clamp(200.0, 340.0).floor();
                    let ph = (sh - 24.0).clamp(120.0, 200.0).floor();
                    let px = (sx + (sw - pw) / 2.0).floor();
                    let py = (sy + (sh - ph) / 2.0).floor();
                    let bw = (pw - 32.0).clamp(100.0, 180.0).floor();
                    let bx = px + ((pw - bw) / 2.0).floor();
                    let by = py + ph - 30.0;
                    ore_ui::rect_contains_touch(bx, by, bw, 22.0, x, y)
                } else {
                    ui::hovered((x, y), size.0 / 2.0 - 100.0, size.1 - 28.0, 200.0, 20.0)
                };
                if hit {
                    self.resource_error = None;
                    return vec![Event::ButtonClick];
                }
            }
            return Vec::new();
        }
        if let Some(level) = Self::graphics_level(self.page()) {
            use crate::graphics_ui::Action;
            let mut events = Vec::new();
            for action in self
                .graphics
                .click(level, s, (x, y), size, framebuffer, drag, right)
            {
                match action {
                    Action::ButtonClick => events.push(Event::ButtonClick),
                    Action::Changed => events.push(Event::Changed),
                    Action::OpenAdvanced => self.push(Page::GraphicsAdvanced),
                    Action::OpenSimple => {
                        if self.stack.len() >= 2
                            && self.stack[self.stack.len() - 2] == Page::Graphics
                        {
                            events.extend(self.back(s));
                        } else {
                            self.stack.pop();
                            self.push(Page::Graphics);
                        }
                    }
                    Action::Done => events.extend(self.back(s)),
                }
            }
            return events;
        }
        if self.page() == Page::Packs {
            let mut events = Vec::new();
            if drag {
                self.packs(atlas, size).drag(y as f64);
                return events;
            }
            if right {
                return events;
            }
            let m = crate::screen_draw::Measure(&atlas.font);
            let p = self.packs(atlas, size);
            if p.button_at(&m, x as f64, y as f64) {
                events.push(Event::ButtonClick);
            }
            let before = p.search_focused();
            let action = p.click(&m, x as f64, y as f64);
            if !before && p.search_focused() {
                self.pack_focus = Instant::now();
            }
            match action {
                crate::pack_screen::Action::OpenFolder => events.push(Event::OpenPackFolder),
                crate::pack_screen::Action::ImportPack => {
                    self.apply_act(
                        Act::ImportFile(CatalogKind::ResourcePacks),
                        s,
                        framebuffer,
                        false,
                        &mut events,
                    );
                }
                crate::pack_screen::Action::BrowseCatalog => {
                    self.apply_act(
                        Act::OpenCatalog(CatalogKind::ResourcePacks),
                        s,
                        framebuffer,
                        false,
                        &mut events,
                    );
                }
                crate::pack_screen::Action::Done => events.extend(self.back(s)),
                crate::pack_screen::Action::None => {}
            }
            return events;
        }
        if ore_ui::mobile_ui_active() {
            return self.click_mobile(s, atlas, x, y, size, framebuffer, drag, right);
        }
        if let Page::OnlineCatalog(kind) = self.page() {
            return self.click_catalog_desktop(kind, s, atlas, x, y, size, framebuffer, drag, right);
        }
        let (widgets, top, bottom, content) = self.layout(s, size.0, size.1);
        let mut events = Vec::new();
        if !drag && matches!(self.page(), Page::Video | Page::Controls | Page::KeyBinds) {
            let search = &mut self.settings_search;
            search.focused = ui::hovered((x, y), search.x, search.y, search.width, search.height);
            if search.focused {
                search.click(atlas, x, false, false);
                self.scroll = 0.0;
                events.push(Event::ButtonClick);
                return events;
            }
        }
        if drag {
            if let Some(previous_y) = self.scrollbar_drag_y {
                if let Some((_, thumb)) = ui::scrollbar_thumb(top, bottom, content, self.scroll) {
                    let max = content - (bottom - top);
                    self.scroll = if y < top {
                        0.0
                    } else if y > bottom {
                        max
                    } else {
                        self.scroll + (y - previous_y) * max / (bottom - top - thumb)
                    };
                    self.clamp_scroll(top, bottom, content);
                    self.scrollbar_drag_y = Some(y);
                } else {
                    self.scrollbar_drag_y = None;
                }
                return events;
            }
            if let Some(opt) = self.dragging
                && let Some(wd) = widgets
                    .iter()
                    .find(|wd| matches!(&wd.kind, WKind::Slider { opt: o, .. } if *o == opt))
            {
                let v = ui::slider_value(wd.x, wd.w, x);
                self.slider_value = Some((opt, v, Instant::now()));
                set_slider(opt, s, v);
                events.push(Event::Changed);
            }
            if let Some(opt) = self.dragging_touch
                && let Some(wd) = widgets
                    .iter()
                    .find(|wd| matches!(&wd.kind, WKind::TouchSlider { opt: o, .. } if *o == opt))
            {
                if opt == TouchOpt::AccentHue {
                    let hue = ore_ui::hue_slider_value(wd.x, wd.w, x);
                    TouchOpt::set_hue(s, hue);
                } else {
                    let v = ui::slider_value(wd.x, wd.w, x);
                    opt.set_slider(s, v);
                }
                events.push(Event::Changed);
            }
            return events;
        }
        // Controller Binds: a click cancels the wait.
        if self.selected_pad_action.take().is_some() {
            return events;
        }
        // Key Binds: a mouse button pressed while waiting binds it.
        if self.selected_key.is_some() {
            let button = if right {
                winit::event::MouseButton::Right
            } else {
                winit::event::MouseButton::Left
            };
            return self.bind_mouse(s, button);
        }
        // AbstractWidget accepts only the primary button. Rebinding above
        // accepts other mouse buttons, but is not a widget activation.
        if right {
            return events;
        }
        if ui::scrollbar_thumb(top, bottom, content, self.scroll).is_some()
            && ui::hovered((x, y), self.scrollbar_x(size.0), top, 6.0, bottom - top)
        {
            self.scrollbar_drag_y = Some(y);
            return events;
        }
        for wd in widgets {
            if !ui::hovered((x, y), wd.x, wd.y, wd.w, wd.h) {
                continue;
            }
            if wd.list && (y < top || y >= bottom) {
                continue;
            }
            match wd.kind {
                WKind::Button {
                    active: true, act, ..
                } => {
                    events.push(Event::ButtonClick);
                    self.apply_act(act, s, framebuffer, right, &mut events);
                }
                WKind::Slider { opt, .. } => {
                    self.dragging = Some(opt);
                    let v = ui::slider_value(wd.x, wd.w, x);
                    self.slider_value = Some((opt, v, Instant::now()));
                    set_slider(opt, s, v);
                    events.push(Event::Changed);
                }
                WKind::TouchSlider { opt, .. } => {
                    self.dragging_touch = Some(opt);
                    if opt == TouchOpt::AccentHue {
                        let hue = ore_ui::hue_slider_value(wd.x, wd.w, x);
                        TouchOpt::set_hue(s, hue);
                    } else {
                        let v = ui::slider_value(wd.x, wd.w, x);
                        opt.set_slider(s, v);
                    }
                    events.push(Event::Changed);
                }
                WKind::LanguageRow { code, .. } => {
                    if self.language_choice.as_deref() == Some(code.as_str()) {
                        events.extend(self.back(s));
                    } else {
                        self.language_choice = Some(code);
                    }
                }
                _ => {}
            }
            break;
        }
        events
    }
    /// Where a slider's handle sits: its own position while held (or until
    /// a delayed one applies), else the option's stepped value.
    fn slider_shown(&self, opt: Opt, value: f32) -> f32 {
        match self.slider_value {
            Some((o, v, at)) if o == opt && slider_unsnapped(o, self.dragging == Some(o), at) => v,
            _ => value,
        }
    }
    pub fn release(&mut self) -> Vec<Event> {
        self.scrollbar_drag_y = None;
        if let Some(p) = &mut self.pack_screen {
            p.release();
        }
        // AbstractSliderButton suppresses the press sound and plays once on
        // release, even if the pointer has left the widget or its value stayed.
        let slider = self.dragging.take().is_some();
        let touch_slider = self.dragging_touch.take().is_some();
        let graphics_slider = self.graphics.release();
        if slider || touch_slider || graphics_slider {
            vec![Event::ButtonClick]
        } else {
            Vec::new()
        }
    }
    pub fn scroll(&mut self, s: &Settings, size: (f32, f32), amount: f32) {
        if ore_ui::mobile_ui_active() {
            self.scroll_mobile(s, size, (size.0 * 0.75, size.1 * 0.5), amount);
            return;
        }
        let (_, top, bottom, content) = self.layout(s, size.0, size.1);
        self.scroll -= amount * 18.0;
        self.clamp_scroll(top, bottom, content);
    }
    /// The mouse wheel at the cursor.
    pub fn scroll_at(&mut self, s: &Settings, size: (f32, f32), cursor: (f32, f32), amount: f32) {
        if self.resource_error.is_some() {
            return;
        }
        if let Some(level) = Self::graphics_level(self.page()) {
            self.graphics.scroll(level, size.1, amount);
            return;
        }
        if self.stack.last() == Some(&Page::Packs)
            && let Some(p) = &mut self.pack_screen
        {
            p.scroll(cursor.0 as f64, cursor.1 as f64, amount as f64);
        } else if ore_ui::mobile_ui_active() {
            self.scroll_mobile(s, size, cursor, amount);
        } else if let Page::OnlineCatalog(kind) = self.page() {
            self.scroll_catalog_desktop(kind, size, amount);
        } else {
            self.scroll(s, size, amount);
        }
    }
    /// The pack screen at this GUI size, made on first use.
    fn packs(&mut self, atlas: &HudAtlas, size: (f32, f32)) -> &mut crate::pack_screen::PackScreen {
        let m = crate::screen_draw::Measure(&atlas.font);
        let (w, h) = (size.0 as i32, size.1 as i32);
        match &mut self.pack_screen {
            Some(p) => {
                if p.width != w || p.height != h {
                    p.resize(&m, w, h);
                }
            }
            None => {
                self.pack_focus = Instant::now();
                self.pack_screen = Some(crate::pack_screen::PackScreen::new(
                    &m,
                    w,
                    h,
                    self.in_world,
                    self.pack_infos.clone(),
                    &self.pack_selection,
                ));
            }
        }
        self.pack_screen.as_mut().expect("made above")
    }
    /// Escape or Done: leave the current page, applying page results.
    pub fn back(&mut self, s: &mut Settings) -> Vec<Event> {
        let mut events = Vec::new();
        let was_language = self.effective_page() == Page::Language;
        let page = self.stack.pop().unwrap_or(Page::Main);
        self.scroll = 0.0;
        self.scrollbar_drag_y = None;
        self.dragging = None;
        self.dragging_touch = None;
        self.slider_value = None;
        self.selected_key = None;
        self.selected_pad_action = None;
        if was_language
            && let Some(code) = self.language_choice.take()
            && code != s.language
        {
            s.language = code.clone();
            events.push(Event::Language(code));
        }
        match page {
            Page::Packs => {
                // PackSelectionScreen.onClose: PackSelectionModel.commit.
                if let Some(p) = self.pack_screen.take()
                    && p.changed
                {
                    let ids = p.commit();
                    s.resource_packs = ids.clone();
                    self.pack_selection = ids.clone();
                    events.push(Event::Packs(ids));
                }
            }
            _ => {}
        }
        events.push(Event::Changed);
        if self.stack.is_empty() {
            events.push(Event::Close);
        }
        events
    }
    /// Typed text (the language search box).
    pub fn type_text(&mut self, atlas: &HudAtlas, text: &str) {
        if self.resource_error.is_some() {
            return;
        }
        if self.page() == Page::Packs
            && let Some(p) = &mut self.pack_screen
        {
            p.type_text(&crate::screen_draw::Measure(&atlas.font), text);
            return;
        }
        if self.effective_page() == Page::Language {
            self.language_search.insert_text(text);
            self.scroll = 0.0;
        } else if matches!(self.effective_page(), Page::OnlineCatalog(_))
            && self.catalog_search.focused
        {
            self.catalog_search.insert_text(text);
            self.scroll = 0.0;
        } else if self.settings_search_active() {
            self.settings_search.insert_text(text);
            self.scroll = 0.0;
        }
    }
    /// Ctrl+A/C/V/X in the language, catalog, or pack search box; false when none
    /// is shown with the focus.
    pub fn shortcut(
        &mut self,
        atlas: &HudAtlas,
        shortcut: crate::clipboard::EditShortcut,
        clipboard: &mut dyn crate::clipboard::Clipboard,
    ) -> bool {
        if self.resource_error.is_some() || self.selected_key.is_some() {
            return false;
        }
        if self.page() == Page::Packs
            && let Some(p) = &mut self.pack_screen
        {
            let m = crate::screen_draw::Measure(&atlas.font);
            return p.shortcut(&m, shortcut, clipboard);
        }
        if self.effective_page() == Page::Language {
            if self.language_search.shortcut(shortcut, clipboard) {
                self.scroll = 0.0;
            }
            return true;
        }
        if matches!(self.effective_page(), Page::OnlineCatalog(_)) && self.catalog_search.focused {
            if self.catalog_search.shortcut(shortcut, clipboard) {
                self.scroll = 0.0;
            }
            return true;
        }
        if self.settings_search_active() {
            if self.settings_search.shortcut(shortcut, clipboard) {
                self.scroll = 0.0;
            }
            return true;
        }
        false
    }
    fn bind_key(&mut self, s: &mut Settings, value: String) -> Vec<Event> {
        let Some(name) = self.selected_key.take() else {
            return Vec::new();
        };
        if !s.extras.set_key(name, value.clone()) {
            s.keys.set(name, &value);
        }
        vec![Event::Changed]
    }
    /// Mouse bindings use the same settings and persistence as keyboard bindings.
    pub fn bind_mouse(
        &mut self,
        s: &mut Settings,
        button: winit::event::MouseButton,
    ) -> Vec<Event> {
        self.bind_key(s, keybinds::mouse_name(button))
    }
    /// Keys while the options are open. Returns events; `handled` false lets
    /// Escape fall through.
    pub fn key(
        &mut self,
        s: &mut Settings,
        atlas: &HudAtlas,
        key: winit::keyboard::KeyCode,
        text: Option<&str>,
    ) -> Vec<Event> {
        use winit::keyboard::KeyCode as K;
        if self.resource_error.is_some() {
            if matches!(key, K::Escape | K::Enter | K::NumpadEnter) {
                self.resource_error = None;
            }
            return Vec::new();
        }
        if self.page() == Page::Packs
            && let Some(p) = &mut self.pack_screen
        {
            let m = crate::screen_draw::Measure(&atlas.font);
            match key {
                // ConfirmScreen.keyPressed: Escape answers no.
                K::Escape if p.confirming() => {
                    p.cancel_confirm(&m);
                    return Vec::new();
                }
                K::Backspace => {
                    p.erase(&m, 1);
                    return Vec::new();
                }
                _ => {}
            }
        }
        if let Some(action) = self.selected_pad_action.take() {
            // As on Key Binds, Escape unbinds; other keys cancel.
            if key == K::Escape {
                s.controller.bind(action, None);
            }
            return vec![Event::Changed];
        }
        if self.selected_key.is_some() {
            // KeyBindsScreen.keyPressed: Escape unbinds.
            let value = if key == K::Escape {
                "key.keyboard.unknown".to_owned()
            } else {
                keybinds::key_name(key)
                    .unwrap_or("key.keyboard.unknown")
                    .to_owned()
            };
            return self.bind_key(s, value);
        }
        if key == K::Escape {
            return self.back(s);
        }
        if self.effective_page() == Page::Language {
            if !self.language_search.key(key, false, false)
                && let Some(t) = text
            {
                let typed: String = t.chars().filter(|c| !c.is_control()).collect();
                if !typed.is_empty() {
                    self.language_search.insert_text(&typed);
                }
            }
            self.scroll = 0.0;
        } else if matches!(self.effective_page(), Page::OnlineCatalog(_))
            && self.catalog_search.focused
        {
            if !self.catalog_search.key(key, false, false)
                && let Some(t) = text
            {
                let typed: String = t.chars().filter(|c| !c.is_control()).collect();
                if !typed.is_empty() {
                    self.catalog_search.insert_text(&typed);
                }
            }
            self.scroll = 0.0;
        } else if self.settings_search_active() {
            if !self.settings_search.key(key, false, false)
                && let Some(t) = text
            {
                let typed: String = t.chars().filter(|c| !c.is_control()).collect();
                if !typed.is_empty() {
                    self.settings_search.insert_text(&typed);
                }
            }
            self.scroll = 0.0;
        }
        Vec::new()
    }

    /// Execute a widget `Act`, mutating settings / navigation state and pushing
    /// resulting `Event`s. Shared by both desktop and mobile 2-pane Ore UI paths.
    fn apply_act(
        &mut self,
        act: Act,
        s: &mut Settings,
        framebuffer: [i32; 2],
        right: bool,
        events: &mut Vec<Event>,
    ) {
        match act {
            Act::Push(p) => {
                if p == Page::ShaderPacks {
                    events.push(Event::ListShaderPacks);
                }
                self.push(p)
            }
            Act::Done => events.extend(self.back(s)),
            Act::Cycle(opt) => {
                opt.cycle(s, right, framebuffer);
                if opt == Opt::Preset {
                    apply_preset(s);
                }
                if opt == Opt::HighContrast {
                    // Options.highContrast: the built-in pack follows the option.
                    let on = s.resource_packs.iter().any(|id| id == "high_contrast");
                    if on != s.high_contrast {
                        s.resource_packs.retain(|id| id != "high_contrast");
                        if s.high_contrast {
                            s.resource_packs.push("high_contrast".into());
                        }
                        // PackSelectionScreen reads the repository each time it
                        // opens: the next one starts from this selection.
                        self.pack_selection = s.resource_packs.clone();
                        self.pack_screen = None;
                        events.push(Event::Packs(s.resource_packs.clone()));
                    }
                }
                events.push(Event::Changed);
            }
            Act::TouchCycle(opt) => {
                opt.cycle(s, right);
                events.push(Event::Changed);
            }
            Act::TouchChoice(opt, idx) => {
                opt.set_choice(s, idx);
                events.push(Event::Changed);
            }
            Act::CustomizeTouch => {
                ore_ui::request_touch_editor();
            }
            Act::Extra(item) => {
                if let Some(name) = item.key_name() {
                    self.selected_key = Some(name);
                } else {
                    item.cycle(&mut s.extras, right);
                    events.push(Event::Changed);
                }
            }
            Act::Key(name) => self.selected_key = Some(name),
            Act::ResetKey(name) => {
                s.keys.set(name, KeyBinds::default_of(name));
                events.push(Event::Changed);
            }
            Act::ResetKeys => {
                s.keys.reset_all();
                events.push(Event::Changed);
            }
            Act::PadKey(action) => self.selected_pad_action = Some(action),
            Act::ResetPadKey(action) => {
                s.controller
                    .bind(action, gamepad::PadSettings::default_of(action));
                events.push(Event::Changed);
            }
            Act::ResetPadKeys => {
                s.controller.reset_bindings();
                events.push(Event::Changed);
            }
            Act::ToggleMod(i) => {
                s.mods.toggle(i);
                events.push(Event::Changed);
            }
            Act::DeleteMod(i) => {
                if let Some(installed) = s.mods.installed.get(i).cloned() {
                    if !installed.id.is_empty() {
                        s.mods.enabled.remove(&installed.id);
                    }
                    let filename = if !installed.file.is_empty() {
                        installed.file
                    } else {
                        installed.title.clone()
                    };
                    match CatalogState::uninstall_with_id(
                        CatalogKind::Mods,
                        &filename,
                        &installed.id,
                    ) {
                        Ok(()) => {
                            self.catalog.invalidate_installed(CatalogKind::Mods);
                            self.set_status(format!("Deleted {}", installed.title));
                            events.push(Event::Changed);
                            events.push(Event::RescanMods);
                        }
                        Err(err) => {
                            self.set_status(err);
                        }
                    }
                }
            }
            Act::ModSettings(i) => {
                events.push(Event::ButtonClick);
                events.push(Event::ModSettings(i));
            }
            Act::OpenModFolder => events.push(Event::OpenModFolder),
            Act::PickShaderPack(i) => {
                if let Some(pack) = s.shader_packs.get(i) {
                    s.horizon.shader_pack = if s.horizon.shader_pack == pack.file {
                        String::new()
                    } else {
                        pack.file.clone()
                    };
                    events.push(Event::ShaderPack);
                }
            }
            Act::DeleteShaderPack(i) => {
                if let Some(pack) = s.shader_packs.get(i).cloned() {
                    let was_active = s.horizon.shader_pack == pack.file;
                    match CatalogState::uninstall_with_id(CatalogKind::Shaders, &pack.file, "") {
                        Ok(()) => {
                            self.catalog.invalidate_installed(CatalogKind::Shaders);
                            if was_active {
                                s.horizon.shader_pack.clear();
                                events.push(Event::ShaderPack);
                            }
                            self.set_status(format!("Deleted {}", pack.title));
                            events.push(Event::RescanShaders);
                        }
                        Err(err) => {
                            self.set_status(err);
                        }
                    }
                }
            }
            Act::OpenShaderPackFolder => events.push(Event::OpenShaderPackFolder),
            Act::ImportFile(kind) => {
                let _ = std::fs::create_dir_all(kind.dir());
                if crate::event_loop::import_file(kind.import_code(), kind.dir()) {
                    self.set_status(format!("Select a {} file to import...", kind.label()));
                } else {
                    match kind {
                        CatalogKind::Mods => events.push(Event::OpenModFolder),
                        CatalogKind::Shaders => events.push(Event::OpenShaderPackFolder),
                        CatalogKind::ResourcePacks => events.push(Event::OpenPackFolder),
                    }
                    self.set_status(format!(
                        "Copy {} files into {}/ (folder opened)",
                        kind.label(),
                        kind.dir()
                    ));
                }
            }
            Act::OpenCatalog(kind) => {
                self.catalog.invalidate_all_installed();
                self.catalog.ensure_loaded();
                self.catalog_search.set_value("");
                self.catalog_search.focused = false;
                self.push(Page::OnlineCatalog(kind));
            }
            Act::CatalogTab(kind) => {
                self.catalog.invalidate_installed(kind);
                self.catalog.ensure_loaded();
                self.scroll = 0.0_f32;
                self.scrollbar_drag_y = None;
                self.status_banner = None;
                if let Some(last) = self.stack.last_mut() {
                    *last = Page::OnlineCatalog(kind);
                } else {
                    self.push(Page::OnlineCatalog(kind));
                }
            }
            Act::CatalogRefresh => {
                self.catalog.refresh();
                self.set_status("Refreshing online catalog...");
            }
            Act::CatalogInstall(kind, id) => {
                if let Some(item) = self
                    .catalog
                    .items(kind, "")
                    .into_iter()
                    .find(|it| it.id == id)
                {
                    if item.compatible {
                        self.catalog.install(&item);
                    } else if let Some(note) = item.compat_note {
                        self.set_status(note);
                    }
                }
            }
            Act::CatalogUninstall(kind, filename, id) => {
                match CatalogState::uninstall_with_id(kind, &filename, &id) {
                    Ok(()) => {
                        self.catalog.invalidate_installed(kind);
                        self.set_status(format!("Deleted {filename}"));
                        events.push(match kind {
                            CatalogKind::Mods => Event::RescanMods,
                            CatalogKind::Shaders => Event::RescanShaders,
                            CatalogKind::ResourcePacks => Event::RescanPacks,
                        });
                    }
                    Err(err) => {
                        self.set_status(err);
                    }
                }
            }
            Act::Credits => events.push(Event::Credits),
            Act::CopyAgentDetails => events.push(Event::CopyAgentDetails),
            Act::None => {}
        }
    }

    // -----------------------------------------------------------------------
    // Bedrock 2-pane Ore UI Settings (`ore_ui::mobile_ui_active()`)
    // -----------------------------------------------------------------------

    fn mobile_sidebar_active(page: Page) -> Page {
        match page {
            Page::KeyBinds | Page::Mouse | Page::Controller | Page::PadBinds => Page::Controls,
            Page::Font => Page::Language,
            Page::Extras | Page::Agent => Page::Horizon,
            Page::OnlineCatalog(CatalogKind::Mods) => Page::Mods,
            Page::OnlineCatalog(CatalogKind::Shaders) => Page::ShaderPacks,
            Page::OnlineCatalog(CatalogKind::ResourcePacks) => Page::Packs,
            Page::Credits => Page::Main,
            other => other,
        }
    }

    fn mobile_opt_row(opt: Opt, s: &Settings) -> MobileRow {
        let active = opt.available();
        if let Some(v) = opt.slider_position(s) {
            let full = opt.label(s).plain();
            let val = full
                .split_once(": ")
                .map(|(_, rhs)| rhs.to_owned())
                .unwrap_or(full);
            return MobileRow::Slider {
                caption: opt.short_caption(),
                value_text: Text::literal(val),
                value: v,
                active,
                target: MobileSliderTarget::Vanilla(opt),
            };
        }
        if let Some(on) = opt.bool_value(s) {
            return MobileRow::Toggle {
                caption: opt.short_caption(),
                on,
                active,
                act: Act::Cycle(opt),
            };
        }
        let full = opt.label(s).plain();
        let val = full
            .split_once(": ")
            .map(|(_, rhs)| rhs.to_owned())
            .unwrap_or_else(|| opt.value_text(s).plain());
        MobileRow::Cycle {
            caption: opt.short_caption(),
            value_text: Text::literal(val),
            active,
            act: Act::Cycle(opt),
            swatch: None,
        }
    }

    fn mobile_touch_row(opt: TouchOpt, s: &Settings, wide: bool) -> MobileRow {
        if opt == TouchOpt::AccentHue {
            return MobileRow::HueSlider {
                caption: Text::literal(opt.caption()),
                hue: s.accent_hue.clamp(0.0_f32, 360.0_f32),
                active: !s.accent_monet,
            };
        }
        if let Some(v) = opt.slider_position(s) {
            return MobileRow::Slider {
                caption: Text::literal(opt.caption()),
                value_text: Text::literal(opt.value_string(s)),
                value: v,
                active: true,
                target: MobileSliderTarget::Touch(opt),
            };
        }
        if let Some(on) = opt.bool_value(s) {
            return MobileRow::Toggle {
                caption: Text::literal(opt.caption()),
                on,
                active: true,
                act: Act::TouchCycle(opt),
            };
        }
        if let Some(labels) = opt.choices()
            && (wide || labels.len() <= 2)
        {
            return MobileRow::Segmented {
                caption: Text::literal(opt.caption()),
                labels,
                active_index: opt.active_choice(s),
                opt,
            };
        }
        MobileRow::Cycle {
            caption: Text::literal(opt.caption()),
            value_text: Text::literal(opt.value_string(s)),
            active: true,
            act: Act::TouchCycle(opt),
            swatch: None,
        }
    }

    fn mobile_button_row(&self, wd: Widget, s: &Settings) -> Option<MobileRow> {
        match wd.kind {
            WKind::Button { label, active, act } => match &act {
                Act::Cycle(opt) => Some(Self::mobile_opt_row(*opt, s)),
                Act::TouchCycle(opt) => Some(Self::mobile_touch_row(*opt, s, true)),
                Act::Extra(item) => {
                    if let Some(on) = item.switch(&s.extras) {
                        Some(MobileRow::Toggle {
                            caption: Text::literal(item.caption()),
                            on,
                            active,
                            act,
                        })
                    } else {
                        Some(MobileRow::Cycle {
                            caption: Text::literal(item.caption()),
                            value_text: Text::literal(item.value(&s.extras)),
                            active,
                            act,
                            swatch: None,
                        })
                    }
                }
                Act::ToggleMod(i) => {
                    let on = s.mods.is_on(*i);
                    let caption = s
                        .mods
                        .installed
                        .get(*i)
                        .map(|m| {
                            if m.problem.is_some() {
                                format!("{} (Stopped)", m.title)
                            } else if m.dev {
                                format!("{} (Dev)", m.title)
                            } else {
                                m.title.clone()
                            }
                        })
                        .unwrap_or_else(|| label.plain());
                    Some(MobileRow::Toggle {
                        caption: Text::literal(caption),
                        on,
                        active,
                        act,
                    })
                }
                Act::PickShaderPack(i) => {
                    let (caption, on) = s
                        .shader_packs
                        .get(*i)
                        .map(|pack| {
                            let kind = match pack.kind {
                                crate::shader_pack_list::Kind::Horizon => " (Horizon)",
                                crate::shader_pack_list::Kind::Classic => "",
                            };
                            (
                                format!("{}{kind}", pack.title),
                                s.horizon.shader_pack == pack.file,
                            )
                        })
                        .unwrap_or_else(|| (label.plain(), false));
                    Some(MobileRow::Toggle {
                        caption: Text::literal(caption),
                        on,
                        active,
                        act,
                    })
                }
                _ => Some(MobileRow::Button {
                    label,
                    active,
                    primary: matches!(act, Act::CustomizeTouch | Act::OpenCatalog(_)),
                    act,
                }),
            },
            WKind::Slider { opt, .. } => Some(Self::mobile_opt_row(opt, s)),
            WKind::TouchSlider { opt, .. } => Some(Self::mobile_touch_row(opt, s, true)),
            _ => None,
        }
    }

    fn mobile_rows_for(&self, page: Page, s: &Settings, inner_w: f32) -> Vec<MobileRow> {
        let mut rows = Vec::new();
        let wide_tabs = inner_w >= 210.0;
        match page {
            Page::Touch => {
                rows.push(MobileRow::Header(Text::literal("Touch Controls")));
                rows.push(Self::mobile_touch_row(TouchOpt::Scheme, s, wide_tabs));
                rows.push(MobileRow::Button {
                    label: Text::literal("Customize Controls..."),
                    active: self.in_world,
                    primary: true,
                    act: Act::CustomizeTouch,
                });
                if !self.in_world {
                    rows.push(MobileRow::Note(
                        "Enter a world to move and resize touch controls.".to_owned(),
                    ));
                }
                rows.push(Self::mobile_touch_row(TouchOpt::Sensitivity, s, wide_tabs));
                rows.push(Self::mobile_touch_row(TouchOpt::ButtonScale, s, wide_tabs));
                rows.push(Self::mobile_touch_row(TouchOpt::Opacity, s, wide_tabs));
                rows.push(MobileRow::Header(Text::literal("Layout & Feedback")));
                rows.push(Self::mobile_touch_row(TouchOpt::Haptics, s, wide_tabs));
                rows.push(Self::mobile_touch_row(TouchOpt::LeftHanded, s, wide_tabs));
                rows.push(Self::mobile_touch_row(
                    TouchOpt::SwapJumpSneak,
                    s,
                    wide_tabs,
                ));
                rows.push(Self::mobile_touch_row(
                    TouchOpt::PinchCamera,
                    s,
                    wide_tabs,
                ));
                rows.push(Self::mobile_touch_row(TouchOpt::TopButton, s, wide_tabs));
                rows.push(MobileRow::Header(Text::literal("Interface")));
                rows.push(Self::mobile_touch_row(TouchOpt::UiProfile, s, wide_tabs));
                rows.push(Self::mobile_touch_row(TouchOpt::AccentMonet, s, wide_tabs));
                rows.push(Self::mobile_touch_row(TouchOpt::AccentHue, s, wide_tabs));
            }
            Page::Main => {
                rows.push(MobileRow::Header(Text::literal("Gameplay")));
                rows.push(Self::mobile_opt_row(Opt::Fov, s));
                rows.push(Self::mobile_opt_row(Opt::AutoJump, s));
                rows.push(MobileRow::Header(Text::literal("Add-ons")));
                rows.push(MobileRow::Button {
                    label: Text::literal("Mods..."),
                    active: true,
                    primary: false,
                    act: Act::Push(Page::Mods),
                });
                rows.push(MobileRow::Button {
                    label: Text::literal("Shader Packs..."),
                    active: true,
                    primary: false,
                    act: Act::Push(Page::ShaderPacks),
                });
                rows.push(MobileRow::Header(Text::literal("Quick Access")));
                rows.push(MobileRow::Button {
                    label: Text::literal("Horizon Settings..."),
                    active: true,
                    primary: false,
                    act: Act::Push(Page::Horizon),
                });
                rows.push(MobileRow::Button {
                    label: tr("options.credits_and_attribution"),
                    active: true,
                    primary: false,
                    act: Act::Push(Page::Credits),
                });
            }
            Page::Credits => {
                rows.push(MobileRow::Header(tr(Self::title(page))));
                rows.push(MobileRow::Button {
                    label: tr("credits_and_attribution.button.credits"),
                    active: true,
                    primary: true,
                    act: Act::Credits,
                });
                rows.push(MobileRow::Button {
                    label: tr("credits_and_attribution.button.attribution"),
                    active: false,
                    primary: false,
                    act: Act::None,
                });
                rows.push(MobileRow::Button {
                    label: tr("credits_and_attribution.button.licenses"),
                    active: false,
                    primary: false,
                    act: Act::None,
                });
            }
            Page::KeyBinds => {
                let mut mappings: Vec<(&'static str, &'static str)> =
                    MAPPINGS.iter().map(|(n, _, c)| (*n, *c)).collect();
                let query = self.settings_search.value.to_lowercase();
                mappings.retain(|(name, _)| {
                    query.is_empty() || lang::get(name).to_lowercase().contains(&query)
                });
                mappings.sort_by(|a, b| {
                    let ca = CATEGORIES.iter().position(|c| *c == a.1).unwrap_or(99);
                    let cb = CATEGORIES.iter().position(|c| *c == b.1).unwrap_or(99);
                    ca.cmp(&cb)
                        .then_with(|| lang::get(a.0).cmp(&lang::get(b.0)))
                });
                let mut last_category = "";
                for (name, category) in mappings {
                    if category != last_category {
                        last_category = category;
                        rows.push(MobileRow::Header(Text::translate(
                            &format!("key.category.minecraft.{category}"),
                            &[],
                        )));
                    }
                    let key = s.keys.get(name).to_owned();
                    let mut message = keybinds::display_name(&key);
                    let conflict = !s.keys.conflicts(name).is_empty();
                    if conflict {
                        message = Text::literal("[ ")
                            .append(message.with_color(text::WHITE))
                            .append(" ]")
                            .with_color(text::YELLOW);
                    }
                    if self.selected_key == Some(name) {
                        message = Text::literal("> ")
                            .append(message.with_style(&Style {
                                color: Some(text::WHITE),
                                underlined: Some(true),
                                ..Style::default()
                            }))
                            .append(" <")
                            .with_color(text::YELLOW);
                    }
                    rows.push(MobileRow::KeyBind {
                        caption: tr(name),
                        key_label: message,
                        conflict,
                        is_default: s.keys.is_default(name),
                        bind_act: Act::Key(name),
                        reset_act: Act::ResetKey(name),
                    });
                }
                rows.push(MobileRow::Button {
                    label: tr("controls.resetAll"),
                    active: true,
                    primary: false,
                    act: Act::ResetKeys,
                });
            }
            Page::PadBinds => {
                let pad = &s.controller;
                for (action, _) in gamepad::ACTIONS {
                    let mut message = match pad.binding(action) {
                        Some(b) => {
                            let [r, g, bl] = b.color(self.pad_style);
                            Text::literal(b.label(self.pad_style))
                                .with_color(u32::from(r) << 16 | u32::from(g) << 8 | u32::from(bl))
                        }
                        None => tr("key.keyboard.unknown"),
                    };
                    let conflict = pad.conflicts(action);
                    if conflict {
                        message = Text::literal("[ ")
                            .append(message)
                            .append(" ]")
                            .with_color(text::YELLOW);
                    }
                    if self.selected_pad_action == Some(*action) {
                        message = Text::literal("> ")
                            .append(message.with_style(&Style {
                                underlined: Some(true),
                                ..Style::default()
                            }))
                            .append(" <")
                            .with_color(text::YELLOW);
                    }
                    rows.push(MobileRow::KeyBind {
                        caption: tr(gamepad::action_caption(action)),
                        key_label: message,
                        conflict,
                        is_default: pad.is_default(action),
                        bind_act: Act::PadKey(action),
                        reset_act: Act::ResetPadKey(action),
                    });
                }
                rows.push(MobileRow::Button {
                    label: tr("controls.resetAll"),
                    active: true,
                    primary: false,
                    act: Act::ResetPadKeys,
                });
            }
            Page::Language => {
                let query = self.language_search.value.to_lowercase();
                let current = self
                    .language_choice
                    .clone()
                    .unwrap_or_else(|| s.language.clone());
                for l in &self.languages {
                    if !query.is_empty()
                        && !l.label().to_lowercase().contains(&query)
                        && !l.code.contains(&query)
                    {
                        continue;
                    }
                    rows.push(MobileRow::LanguageRow {
                        label: Text::literal(l.label()),
                        selected: l.code == current,
                        code: l.code.clone(),
                    });
                }
                rows.push(MobileRow::Note(
                    tr("options.languageAccuracyWarning").plain(),
                ));
                rows.push(MobileRow::Button {
                    label: tr("options.font"),
                    active: true,
                    primary: false,
                    act: Act::Push(Page::Font),
                });
            }
            Page::Mods => {
                rows.push(MobileRow::ActionPair {
                    left_label: Text::literal("Import File"),
                    left_act: Act::ImportFile(CatalogKind::Mods),
                    left_primary: false,
                    right_label: Text::literal("Online Catalog"),
                    right_act: Act::OpenCatalog(CatalogKind::Mods),
                    right_primary: true,
                });
                rows.push(Self::mobile_touch_row(
                    TouchOpt::ModAutoConvert,
                    s,
                    wide_tabs,
                ));
                if let Some((msg, _)) = &self.status_banner {
                    rows.push(MobileRow::Note(msg.clone()));
                }
                if s.mods.installed.is_empty() {
                    rows.push(MobileRow::Header(Text::literal(
                        "No mods installed yet",
                    )));
                    rows.push(MobileRow::Note(
                        "Tap Import File (.hmod, or .jar/.mcpack/.mcaddon when Auto-Convert is ON) or Online Catalog."
                            .to_owned(),
                    ));
                } else {
                    for (i, installed) in s.mods.installed.iter().enumerate() {
                        let caption = if installed.problem.is_some() {
                            format!("{} (Stopped)", installed.title)
                        } else if installed.dev {
                            format!("{} (Dev)", installed.title)
                        } else {
                            installed.title.clone()
                        };
                        let dead = installed.dev || installed.id.is_empty();
                        rows.push(MobileRow::ToggleWithDelete {
                            caption: Text::literal(caption),
                            on: s.mods.is_on(i),
                            active: !dead,
                            toggle_act: Act::ToggleMod(i),
                            delete_act: Act::DeleteMod(i),
                            can_delete: !installed.dev && !installed.file.is_empty(),
                        });
                        if installed.has_settings {
                            rows.push(MobileRow::Button {
                                label: Text::literal(format!("{} Settings", installed.title)),
                                active: true,
                                primary: false,
                                act: Act::ModSettings(i),
                            });
                        }
                    }
                }
                if !cfg!(target_os = "android") {
                    rows.push(MobileRow::Button {
                        label: Text::literal("Open Mod Folder"),
                        active: true,
                        primary: false,
                        act: Act::OpenModFolder,
                    });
                }
            }
            Page::ShaderPacks => {
                rows.push(MobileRow::ActionPair {
                    left_label: Text::literal("Import File"),
                    left_act: Act::ImportFile(CatalogKind::Shaders),
                    left_primary: false,
                    right_label: Text::literal("Online Catalog"),
                    right_act: Act::OpenCatalog(CatalogKind::Shaders),
                    right_primary: true,
                });
                if let Some((msg, _)) = &self.status_banner {
                    rows.push(MobileRow::Note(msg.clone()));
                }
                if s.shader_packs.is_empty() {
                    rows.push(MobileRow::Header(Text::literal(
                        "No shader packs installed yet",
                    )));
                    rows.push(MobileRow::Note(
                        "Tap Import File or Online Catalog above to add shaders.".to_owned(),
                    ));
                } else {
                    for (i, pack) in s.shader_packs.iter().enumerate() {
                        let kind = match pack.kind {
                            crate::shader_pack_list::Kind::Horizon => " (Horizon)",
                            crate::shader_pack_list::Kind::Classic => "",
                        };
                        rows.push(MobileRow::ToggleWithDelete {
                            caption: Text::literal(format!("{}{kind}", pack.title)),
                            on: s.horizon.shader_pack == pack.file,
                            active: true,
                            toggle_act: Act::PickShaderPack(i),
                            delete_act: Act::DeleteShaderPack(i),
                            can_delete: true,
                        });
                    }
                }
                if !cfg!(target_os = "android") {
                    rows.push(MobileRow::Button {
                        label: Text::literal("Open Pack Folder"),
                        active: true,
                        primary: false,
                        act: Act::OpenShaderPackFolder,
                    });
                }
            }
            Page::OnlineCatalog(kind) => {
                let items = self.catalog.items(kind, &self.catalog_search.value);
                if items.is_empty() {
                    if self.catalog.is_loading() {
                        rows.push(MobileRow::Note("Loading online catalog...".to_owned()));
                    } else if self.catalog.error().is_some() {
                        rows.push(MobileRow::Note(
                            "Tap Refresh above to retry loading the catalog.".to_owned(),
                        ));
                    } else if self.catalog.total_count(kind) == 0 {
                        rows.push(MobileRow::Note(format!(
                            "No {} available in the catalog yet.",
                            kind.label().to_lowercase()
                        )));
                    } else {
                        rows.push(MobileRow::Note(format!(
                            "No {} match \"{}\".",
                            kind.label().to_lowercase(),
                            self.catalog_search.value.trim()
                        )));
                    }
                } else {
                    for item in items {
                        rows.push(MobileRow::CatalogCard(item));
                    }
                }
            }
            Page::Packs => {}
            _ => {
                for row in self.list_rows_for(page, s) {
                    match row {
                        Row::Header(key) => rows.push(MobileRow::Header(tr(key))),
                        Row::Note(text) => rows.push(MobileRow::Note(text)),
                        Row::Big(opt) => rows.push(Self::mobile_opt_row(opt, s)),
                        Row::Pair(a, b) => {
                            rows.push(Self::mobile_opt_row(a, s));
                            if let Some(b) = b {
                                rows.push(Self::mobile_opt_row(b, s));
                            }
                        }
                        Row::Buttons(a, b) => {
                            if let Some(r) = self.mobile_button_row(a, s) {
                                rows.push(r);
                            }
                            if let Some(b) = b
                                && let Some(r) = self.mobile_button_row(b, s)
                            {
                                rows.push(r);
                            }
                        }
                    }
                }
            }
        }
        rows
    }

    fn mobile_layout(&mut self, s: &Settings, w: f32, h: f32) -> MobileLayout {
        let insets = ore_ui::safe_insets_gui(self.last_scale.max(1.0));
        let [sx, sy, sw, sh] = insets.content_rect(w, h);
        let header_h = 26.0;
        let header = [sx, sy, sw, header_h];
        let show_back = self.stack.len() > 1;
        let back_btn = show_back.then_some([sx + 3.0, sy + 2.0, 26.0, 22.0]);
        let close_btn = [sx + sw - 25.0, sy + 2.0, 22.0, 22.0];

        let body_y = sy + header_h;
        let body_h = (sh - header_h).max(60.0);
        let sidebar_w = (sw * 0.28).clamp(84.0, 124.0).floor();
        let sidebar = [sx, body_y, sidebar_w, body_h];
        let content_x = sx + sidebar_w;
        let content_w = (sw - sidebar_w).max(100.0);
        let content = [content_x, body_y, content_w, body_h];

        let page = self.effective_page();
        let is_catalog = matches!(page, Page::OnlineCatalog(_));
        let has_search = matches!(
            page,
            Page::Language | Page::Video | Page::Controls | Page::KeyBinds
        );
        let pad = 8.0_f32;
        let full_inner_w = (content_w - pad * 2.0_f32).max(80.0_f32);
        let mut cursor_y = body_y + 4.0_f32;

        let catalog_tabs = if is_catalog {
            let r = [content_x + pad, cursor_y, full_inner_w, 20.0_f32];
            cursor_y += 23.0_f32;
            Some(r)
        } else {
            None
        };

        let (search_rect, catalog_refresh_btn) = if is_catalog {
            let ref_w = 54.0_f32.min(full_inner_w * 0.35_f32).floor();
            let sw_box = (full_inner_w - ref_w - 4.0_f32).max(48.0_f32);
            let sr = [content_x + pad, cursor_y, sw_box, 18.0_f32];
            let rb = [content_x + pad + sw_box + 4.0_f32, cursor_y, ref_w, 18.0_f32];
            self.catalog_search.x = sr[0];
            self.catalog_search.y = sr[1];
            self.catalog_search.width = sr[2];
            self.catalog_search.height = sr[3];
            cursor_y += 21.0_f32;
            (Some(sr), Some(rb))
        } else if has_search {
            let sr = [content_x + pad, body_y + 6.0_f32, full_inner_w, 20.0_f32];
            if page == Page::Language {
                self.language_search.x = sr[0];
                self.language_search.y = sr[1];
                self.language_search.width = sr[2];
                self.language_search.height = sr[3];
            } else {
                self.settings_search.x = sr[0];
                self.settings_search.y = sr[1];
                self.settings_search.width = sr[2];
                self.settings_search.height = sr[3];
            }
            cursor_y = sr[1] + sr[3] + 6.0_f32;
            (Some(sr), None)
        } else {
            (None, None)
        };

        let catalog_status_rect = if is_catalog {
            if self.catalog.active_download().is_some() {
                let r = [content_x + pad, cursor_y, full_inner_w, 20.0_f32];
                cursor_y += 22.0_f32;
                Some(r)
            } else if self.catalog.error().is_some()
                || self.catalog.status_message().is_some()
                || self.status_banner.is_some()
            {
                let r = [content_x + pad, cursor_y, full_inner_w, 11.0_f32];
                cursor_y += 13.0_f32;
                Some(r)
            } else {
                None
            }
        } else {
            None
        };

        let list_top = cursor_y;
        let list_bottom = (body_y + body_h - 4.0_f32).max(list_top + 20.0_f32);
        // Keep clear separation between row controls and the right scrollbar grab column.
        let inner_w = (content_w - pad * 2.0_f32 - 10.0_f32).max(80.0_f32);
        let rows = self.mobile_rows_for(page, s, inner_w);

        let mut total_h = 4.0_f32;
        for row in &rows {
            total_h += row.height() + 4.0_f32;
        }
        let max_scroll = (total_h - (list_bottom - list_top)).max(0.0_f32);
        if page == Page::Language && std::mem::take(&mut self.center_language) {
            if let Some(idx) = rows
                .iter()
                .position(|r| matches!(r, MobileRow::LanguageRow { selected: true, .. }))
            {
                self.scroll =
                    (idx as f32 * 28.0_f32 - (list_bottom - list_top) / 2.0_f32).clamp(0.0_f32, max_scroll);
            }
        }
        self.scroll = self.scroll.clamp(0.0_f32, max_scroll);

        let sidebar_content_h = MOBILE_SIDEBAR.len() as f32 * 24.0_f32 + 4.0_f32;
        let max_sidebar = (sidebar_content_h - body_h).max(0.0_f32);
        self.sidebar_scroll = self.sidebar_scroll.clamp(0.0_f32, max_sidebar);

        let item_x = content_x + pad;
        let mut y = list_top + 2.0_f32 - self.scroll;
        let mut entries = Vec::with_capacity(rows.len());
        for row in rows {
            let rh = row.height();
            entries.push(MobileEntry {
                x: item_x,
                y,
                w: inner_w,
                h: rh,
                row,
            });
            y += rh + 4.0_f32;
        }

        MobileLayout {
            page,
            header,
            back_btn,
            close_btn,
            sidebar,
            sidebar_content_h,
            content,
            catalog_tabs,
            catalog_refresh_btn,
            catalog_status_rect,
            search_rect,
            list_top,
            list_bottom,
            content_h: total_h,
            scrollbar_x: content_x + content_w - 8.0_f32,
            entries,
        }
    }

    fn draw_mobile(
        &mut self,
        s: &Settings,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        cursor: (f32, f32),
    ) {
        let (w, h) = (batch.width, batch.height);
        let ml = self.mobile_layout(s, w, h);

        ore_ui::screen_backdrop(batch, atlas, self.in_world);

        // Top header bar with title, optional back button, and close X button.
        let header_title = match ml.page {
            Page::Main => Text::literal("Settings - General"),
            Page::Touch => Text::literal("Settings - Touch"),
            _ => tr(Self::title(ml.page)),
        };
        ore_ui::header_bar_text(
            batch,
            atlas,
            ml.header[0],
            ml.header[1],
            ml.header[2],
            ml.header[3],
            &header_title,
            true,
        );
        if let Some(back) = ml.back_btn {
            let bh = ore_ui::rect_contains_touch(back[0], back[1], back[2], back[3], cursor.0, cursor.1);
            ore_ui::icon_button_glyph(
                batch,
                atlas,
                back[0],
                back[1],
                back[2],
                back[3],
                "<",
                "Back",
                ore_ui::ButtonVariant::Secondary,
                true,
                bh,
                false,
            );
        }
        let close_hover = ore_ui::rect_contains_touch(
            ml.close_btn[0],
            ml.close_btn[1],
            ml.close_btn[2],
            ml.close_btn[3],
            cursor.0,
            cursor.1,
        );
        ore_ui::close_button(
            batch,
            atlas,
            ml.close_btn[0],
            ml.close_btn[1],
            ml.close_btn[2],
            close_hover,
            false,
        );

        // Left category sidebar (`BG_PANEL_DARK` + green accent on selected tab).
        let [sbx, sby, sbw, sbh] = ml.sidebar;
        ore_ui::fill_argb(batch, atlas, sbx, sby, sbw, sbh, ore_ui::BG_PANEL_DARK);
        let active_cat = Self::mobile_sidebar_active(ml.page);
        let sb_start = batch.vertices.len();
        for (i, (label, target)) in MOBILE_SIDEBAR.iter().enumerate() {
            let ry = sby + 2.0 + i as f32 * 24.0 - self.sidebar_scroll;
            if ry + 24.0 < sby || ry > sby + sbh {
                continue;
            }
            let selected = *target == active_cat;
            let hovered = ore_ui::rect_contains(sbx, ry, sbw - 2.0, 24.0, cursor.0, cursor.1)
                && ore_ui::rect_contains(sbx, sby, sbw, sbh, cursor.0, cursor.1);
            crate::widgets::record_as(
                label,
                [sbx, ry, sbw - 2.0, 24.0],
                true,
                crate::widgets::Kind::Tab(selected),
            );
            if hovered {
                crate::widgets::widget_cursor(true, true);
            }
            if selected {
                ore_ui::fill_argb(batch, atlas, sbx, ry, sbw - 2.0, 24.0, ore_ui::BG_PANEL);
                ore_ui::fill_argb(
                    batch,
                    atlas,
                    sbx,
                    ry,
                    3.0,
                    24.0,
                    ore_ui::accent_bright(),
                );
                ore_ui::fill_argb(batch, atlas, sbx, ry, sbw - 2.0, 1.0, ore_ui::BORDER_BEVEL_LIGHT);
                ore_ui::fill_argb(batch, atlas, sbx, ry + 23.0, sbw - 2.0, 1.0, ore_ui::BORDER_OUTER);
            } else if hovered {
                ore_ui::fill_argb(batch, atlas, sbx, ry, sbw - 2.0, 24.0, ore_ui::BG_PANEL_ELEVATED);
            }
            let fg = ore_ui::argb_to_abgr(if selected || hovered {
                ore_ui::TEXT_PRIMARY
            } else {
                ore_ui::TEXT_SECONDARY
            });
            let max_lw = (sbw - 14.0).max(16.0);
            let lines = atlas.font.split(&Text::literal(*label), max_lw);
            if let Some(first) = lines.first() {
                batch.text_styled(atlas, first, sbx + 8.0, ry + 8.0, fg, true);
            }
        }
        batch.clip_since(sb_start, sbx, sby, sbx + sbw - 2.0, sby + sbh);
        ore_ui::fill_argb(batch, atlas, sbx + sbw - 2.0, sby, 2.0, sbh, ore_ui::BORDER_OUTER);

        // Right content pane (`BG_PANEL`).
        let [cx, cy, cw, ch] = ml.content;
        ore_ui::fill_argb(batch, atlas, cx, cy, cw, ch, ore_ui::BG_PANEL);

        // Optional Online Catalog top tab strip.
        if let (Page::OnlineCatalog(kind), Some(tr_rect)) = (ml.page, ml.catalog_tabs) {
            let labels = ["Mods", "Shaders", "Resource Packs"];
            let hovered_tab = ore_ui::tab_strip_hit(
                tr_rect[0],
                tr_rect[1],
                tr_rect[2],
                tr_rect[3],
                labels.len(),
                cursor.0,
                cursor.1,
            );
            ore_ui::tab_strip(
                batch,
                atlas,
                tr_rect[0],
                tr_rect[1],
                tr_rect[2],
                tr_rect[3],
                &labels,
                kind.tab_index(),
                hovered_tab,
            );
        }

        // Optional top search bar (IME-safe position at top of pane).
        if let Some(sr) = ml.search_rect {
            if matches!(ml.page, Page::OnlineCatalog(_)) {
                let shown = if self.catalog_search.focused {
                    format!("{}|", self.catalog_search.value)
                } else {
                    self.catalog_search.value.clone()
                };
                ore_ui::text_field(
                    batch,
                    atlas,
                    sr[0],
                    sr[1],
                    sr[2],
                    sr[3],
                    &shown,
                    "Search catalog...",
                    self.catalog_search.focused,
                    true,
                );
                if self.catalog_search.focused || !self.catalog_search.value.is_empty() {
                    let ch = ore_ui::search_clear_hit(sr[0], sr[1], sr[2], sr[3], cursor.0, cursor.1);
                    ore_ui::draw_search_clear(batch, atlas, sr[0], sr[1], sr[2], sr[3], ch);
                }
            } else if ml.page == Page::Language {
                let mut search = self.language_search.clone();
                search.draw(batch, atlas, None);
                if search.value.is_empty() && !search.focused {
                    batch.text_styled(
                        atlas,
                        &tr("gui.language.search").with_color(text::GRAY).italic(),
                        search.text_x(),
                        search.text_y(),
                        u32::MAX,
                        true,
                    );
                }
                if search.focused || !search.value.is_empty() {
                    let ch = ore_ui::search_clear_hit(sr[0], sr[1], sr[2], sr[3], cursor.0, cursor.1);
                    ore_ui::draw_search_clear(batch, atlas, sr[0], sr[1], sr[2], sr[3], ch);
                }
                self.language_search = search;
            } else {
                let mut search = self.settings_search.clone();
                search.draw(batch, atlas, None);
                if search.value.is_empty() && !search.focused {
                    batch.text_styled(
                        atlas,
                        &Text::literal("Search settings...")
                            .with_color(text::GRAY)
                            .italic(),
                        search.text_x(),
                        search.text_y(),
                        u32::MAX,
                        true,
                    );
                }
                if search.focused || !search.value.is_empty() {
                    let ch = ore_ui::search_clear_hit(sr[0], sr[1], sr[2], sr[3], cursor.0, cursor.1);
                    ore_ui::draw_search_clear(batch, atlas, sr[0], sr[1], sr[2], sr[3], ch);
                }
                self.settings_search = search;
            }
        }

        // Optional Online Catalog Refresh button.
        if let Some(rb) = ml.catalog_refresh_btn {
            let loading = self.catalog.is_loading();
            let rh = ore_ui::rect_contains_touch(rb[0], rb[1], rb[2], rb[3], cursor.0, cursor.1);
            ore_ui::button(
                batch,
                atlas,
                rb[0],
                rb[1],
                rb[2],
                rb[3],
                if loading { "..." } else { "Refresh" },
                ore_ui::ButtonVariant::Secondary,
                !loading,
                rh && !loading,
                false,
            );
        }

        // Optional Online Catalog download progress / status bar.
        let active_dl = self.catalog.active_download();
        if let Some(st) = ml.catalog_status_rect {
            if let Some((ref dl_id, done, total)) = active_dl {
                let (msg, frac) = format_download_status(dl_id, done, total);
                let lines = atlas.font.split(&Text::literal(msg), st[2]);
                if let Some(first) = lines.first() {
                    batch.text_styled(
                        atlas,
                        first,
                        st[0],
                        st[1] + 1.0_f32,
                        ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY),
                        true,
                    );
                }
                ore_ui::progress_bar(batch, atlas, st[0], st[1] + 12.0_f32, st[2], 10.0_f32, frac);
            } else if let Some(err) = self.catalog.error() {
                let lines = atlas.font.split(&Text::literal(err), st[2]);
                if let Some(first) = lines.first() {
                    batch.text_styled(
                        atlas,
                        first,
                        st[0],
                        st[1] + 2.0_f32,
                        ore_ui::argb_to_abgr(ore_ui::TEXT_DANGER),
                        true,
                    );
                }
            } else if let Some(msg) = self
                .catalog
                .status_message()
                .or_else(|| self.status_banner.as_ref().map(|(m, _)| m.clone()))
            {
                let lines = atlas.font.split(&Text::literal(msg), st[2]);
                if let Some(first) = lines.first() {
                    batch.text_styled(
                        atlas,
                        first,
                        st[0],
                        st[1] + 2.0_f32,
                        ore_ui::argb_to_abgr(ore_ui::accent_bright()),
                        true,
                    );
                }
            }
        }

        // Scrollable option cards.
        let list_start = batch.vertices.len();
        let in_list = cursor.1 >= ml.list_top && cursor.1 < ml.list_bottom;
        let primary_fg = ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY);
        let secondary_fg = ore_ui::argb_to_abgr(ore_ui::TEXT_SECONDARY);
        let muted_fg = ore_ui::argb_to_abgr(ore_ui::TEXT_MUTED);
        let accent_fg = ore_ui::argb_to_abgr(ore_ui::accent_bright());

        for entry in &ml.entries {
            if entry.y + entry.h < ml.list_top || entry.y > ml.list_bottom {
                continue;
            }
            let row_hover = in_list
                && ore_ui::rect_contains(entry.x, entry.y, entry.w, entry.h, cursor.0, cursor.1);
            match &entry.row {
                MobileRow::Header(label) => {
                    batch.text_styled(atlas, label, entry.x + 2.0, entry.y + 3.0, accent_fg, true);
                    ore_ui::fill_argb(
                        batch,
                        atlas,
                        entry.x,
                        entry.y + entry.h - 2.0,
                        entry.w,
                        1.0,
                        ore_ui::BORDER_BEVEL_LIGHT,
                    );
                }
                MobileRow::Note(text) => {
                    let lines = atlas.font.split(&Text::literal(text), entry.w - 4.0);
                    if let Some(first) = lines.first() {
                        batch.text_styled(
                            atlas,
                            first,
                            entry.x + 2.0,
                            entry.y + 4.0,
                            secondary_fg,
                            true,
                        );
                    }
                }
                MobileRow::ToggleWithDelete {
                    caption,
                    on,
                    active,
                    can_delete,
                    ..
                } => {
                    ore_ui::card(
                        batch,
                        atlas,
                        entry.x,
                        entry.y,
                        entry.w,
                        entry.h,
                        false,
                        row_hover && *active,
                    );
                    let del_w = if *can_delete { 46.0_f32 } else { 0.0_f32 };
                    let del_gap = if *can_delete { 5.0_f32 } else { 0.0_f32 };
                    let del_x = entry.x + entry.w - del_w - 6.0_f32;
                    let tog_w = 34.0_f32;
                    let tog_h = 18.0_f32;
                    let tog_x = if *can_delete {
                        del_x - del_gap - tog_w
                    } else {
                        entry.x + entry.w - tog_w - 6.0_f32
                    };
                    let tog_y = entry.y + ((entry.h - tog_h) / 2.0_f32).floor();
                    let label_w = (tog_x - entry.x - 12.0_f32).max(20.0_f32);
                    let fg = if *active { primary_fg } else { muted_fg };
                    if let Some(first) = atlas.font.split(caption, label_w).first() {
                        batch.text_styled(
                            atlas,
                            first,
                            entry.x + 8.0_f32,
                            entry.y + ((entry.h - 8.0_f32) / 2.0_f32).floor(),
                            fg,
                            true,
                        );
                    }
                    let del_hover = *can_delete
                        && in_list
                        && ore_ui::rect_contains_touch(
                            del_x,
                            entry.y + 4.0_f32,
                            del_w,
                            20.0_f32,
                            cursor.0,
                            cursor.1,
                        );
                    ore_ui::toggle(
                        batch,
                        atlas,
                        tog_x,
                        tog_y,
                        tog_w,
                        tog_h,
                        *on,
                        *active,
                        row_hover && *active && !del_hover,
                    );
                    if *can_delete {
                        ore_ui::button(
                            batch,
                            atlas,
                            del_x,
                            entry.y + 4.0_f32,
                            del_w,
                            20.0_f32,
                            "Del",
                            ore_ui::ButtonVariant::Danger,
                            true,
                            del_hover,
                            false,
                        );
                    }
                }
                MobileRow::Toggle {
                    caption,
                    on,
                    active,
                    ..
                } => {
                    ore_ui::card(
                        batch,
                        atlas,
                        entry.x,
                        entry.y,
                        entry.w,
                        entry.h,
                        false,
                        row_hover && *active,
                    );
                    let tog_w = 36.0;
                    let tog_h = 18.0;
                    let tog_x = entry.x + entry.w - tog_w - 6.0;
                    let tog_y = entry.y + ((entry.h - tog_h) / 2.0).floor();
                    let label_w = (tog_x - entry.x - 14.0).max(20.0);
                    let fg = if *active { primary_fg } else { muted_fg };
                    if let Some(first) = atlas.font.split(caption, label_w).first() {
                        batch.text_styled(
                            atlas,
                            first,
                            entry.x + 8.0,
                            entry.y + ((entry.h - 8.0) / 2.0).floor(),
                            fg,
                            true,
                        );
                    }
                    ore_ui::toggle(
                        batch,
                        atlas,
                        tog_x,
                        tog_y,
                        tog_w,
                        tog_h,
                        *on,
                        *active,
                        row_hover && *active,
                    );
                }
                MobileRow::Slider {
                    caption,
                    value_text,
                    value,
                    active,
                    target,
                } => {
                    let is_dragging = match target {
                        MobileSliderTarget::Vanilla(o) => self.dragging == Some(*o),
                        MobileSliderTarget::Touch(o) => self.dragging_touch == Some(*o),
                    };
                    let shown = match target {
                        MobileSliderTarget::Vanilla(o) => self.slider_shown(*o, *value),
                        MobileSliderTarget::Touch(_) => *value,
                    };
                    ore_ui::card(
                        batch,
                        atlas,
                        entry.x,
                        entry.y,
                        entry.w,
                        entry.h,
                        false,
                        (row_hover || is_dragging) && *active,
                    );
                    let vw = atlas.font.width_text(value_text);
                    let vx = (entry.x + entry.w - 8.0 - vw).max(entry.x + 8.0);
                    let label_w = (vx - entry.x - 14.0).max(20.0);
                    let fg = if *active { primary_fg } else { muted_fg };
                    if let Some(first) = atlas.font.split(caption, label_w).first() {
                        batch.text_styled(atlas, first, entry.x + 8.0, entry.y + 5.0, fg, true);
                    }
                    batch.text_styled(
                        atlas,
                        value_text,
                        vx,
                        entry.y + 5.0,
                        if *active { accent_fg } else { muted_fg },
                        true,
                    );
                    let track_x = entry.x + 8.0;
                    let track_w = (entry.w - 16.0).max(20.0);
                    let track_y = entry.y + 18.0;
                    ore_ui::slider(
                        batch,
                        atlas,
                        track_x,
                        track_y,
                        track_w,
                        16.0,
                        shown,
                        *active,
                        (row_hover || is_dragging) && *active,
                    );
                }
                MobileRow::Segmented {
                    caption,
                    labels,
                    active_index,
                    ..
                } => {
                    ore_ui::card(batch, atlas, entry.x, entry.y, entry.w, entry.h, false, false);
                    batch.text_styled(
                        atlas,
                        caption,
                        entry.x + 8.0,
                        entry.y + 5.0,
                        primary_fg,
                        true,
                    );
                    let tx = entry.x + 6.0;
                    let ty = entry.y + 18.0;
                    let tw = (entry.w - 12.0).max(40.0);
                    let th = 22.0;
                    let hovered_tab = if in_list {
                        ore_ui::tab_strip_hit(tx, ty, tw, th, labels.len(), cursor.0, cursor.1)
                    } else {
                        None
                    };
                    ore_ui::tab_strip(
                        batch,
                        atlas,
                        tx,
                        ty,
                        tw,
                        th,
                        labels,
                        *active_index,
                        hovered_tab,
                    );
                }
                MobileRow::Cycle {
                    caption,
                    value_text,
                    active,
                    swatch,
                    ..
                } => {
                    ore_ui::card(
                        batch,
                        atlas,
                        entry.x,
                        entry.y,
                        entry.w,
                        entry.h,
                        false,
                        row_hover && *active,
                    );
                    let btn_w = (entry.w * 0.42_f32).clamp(72.0_f32, 124.0_f32).floor();
                    let btn_x = entry.x + entry.w - btn_w - 6.0_f32;
                    let btn_y = entry.y + 4.0_f32;
                    let text_x = if let Some(swatch_argb) = *swatch {
                        let sw = 12.0_f32;
                        let sx = (entry.x + 8.0_f32).floor();
                        let sy = (entry.y + (entry.h - sw) * 0.5_f32).floor();
                        ore_ui::border_1px(batch, atlas, sx, sy, sw, sw, ore_ui::BORDER_OUTER);
                        ore_ui::fill_argb(
                            batch,
                            atlas,
                            sx + 1.0_f32,
                            sy + 1.0_f32,
                            sw - 2.0_f32,
                            sw - 2.0_f32,
                            swatch_argb,
                        );
                        ore_ui::fill_argb(
                            batch,
                            atlas,
                            sx + 1.0_f32,
                            sy + 1.0_f32,
                            sw - 2.0_f32,
                            1.0_f32,
                            ore_ui::scale_alpha(ore_ui::TEXT_PRIMARY, 0.35_f32),
                        );
                        sx + sw + 6.0_f32
                    } else {
                        entry.x + 8.0_f32
                    };
                    let label_w = (btn_x - text_x - 6.0_f32).max(20.0_f32);
                    let fg = if *active { primary_fg } else { muted_fg };
                    if let Some(first) = atlas.font.split(caption, label_w).first() {
                        batch.text_styled(
                            atlas,
                            first,
                            text_x,
                            entry.y + ((entry.h - 8.0_f32) / 2.0_f32).floor(),
                            fg,
                            true,
                        );
                    }
                    ore_ui::button_text(
                        batch,
                        atlas,
                        btn_x,
                        btn_y,
                        btn_w,
                        20.0,
                        value_text,
                        ore_ui::ButtonVariant::Secondary,
                        *active,
                        row_hover && *active,
                        false,
                    );
                }
                MobileRow::Button {
                    label,
                    active,
                    primary,
                    ..
                } => {
                    let variant = if *primary {
                        ore_ui::ButtonVariant::Primary
                    } else {
                        ore_ui::ButtonVariant::Secondary
                    };
                    ore_ui::button_text(
                        batch,
                        atlas,
                        entry.x,
                        entry.y,
                        entry.w,
                        entry.h,
                        label,
                        variant,
                        *active,
                        row_hover && *active,
                        false,
                    );
                }
                MobileRow::KeyBind {
                    caption,
                    key_label,
                    conflict,
                    is_default,
                    ..
                } => {
                    ore_ui::card(batch, atlas, entry.x, entry.y, entry.w, entry.h, *conflict, false);
                    let reset_w = 46.0;
                    let key_w = (entry.w * 0.30).clamp(58.0, 82.0).floor();
                    let reset_x = entry.x + entry.w - reset_w - 5.0;
                    let key_x = reset_x - key_w - 4.0;
                    let label_w = (key_x - entry.x - 12.0).max(20.0);
                    if let Some(first) = atlas.font.split(caption, label_w).first() {
                        batch.text_styled(
                            atlas,
                            first,
                            entry.x + 8.0,
                            entry.y + ((entry.h - 8.0) / 2.0).floor(),
                            primary_fg,
                            true,
                        );
                    }
                    let key_hover = in_list
                        && ore_ui::rect_contains_touch(key_x, entry.y + 4.0, key_w, 20.0, cursor.0, cursor.1);
                    ore_ui::button_text(
                        batch,
                        atlas,
                        key_x,
                        entry.y + 4.0,
                        key_w,
                        20.0,
                        key_label,
                        ore_ui::ButtonVariant::Secondary,
                        true,
                        key_hover,
                        false,
                    );
                    let reset_hover = in_list
                        && !*is_default
                        && ore_ui::rect_contains_touch(
                            reset_x,
                            entry.y + 4.0,
                            reset_w,
                            20.0,
                            cursor.0,
                            cursor.1,
                        );
                    ore_ui::button_text(
                        batch,
                        atlas,
                        reset_x,
                        entry.y + 4.0,
                        reset_w,
                        20.0,
                        &tr("controls.reset"),
                        ore_ui::ButtonVariant::Secondary,
                        !*is_default,
                        reset_hover,
                        false,
                    );
                }
                MobileRow::HueSlider {
                    caption,
                    hue,
                    active,
                } => {
                    let is_dragging = self.dragging_touch == Some(TouchOpt::AccentHue);
                    ore_ui::card(
                        batch,
                        atlas,
                        entry.x,
                        entry.y,
                        entry.w,
                        entry.h,
                        false,
                        row_hover || is_dragging,
                    );
                    let deg_str = format!("{}°", hue.clamp(0.0_f32, 360.0_f32).round() as i32);
                    let deg_w = HudBatch::text_width(atlas, &deg_str);
                    let deg_x = (entry.x + entry.w - 8.0_f32 - deg_w).max(entry.x + 8.0_f32);
                    let sw = 10.0_f32;
                    let sw_x = (deg_x - sw - 5.0_f32).max(entry.x + 8.0_f32);
                    let sw_y = entry.y + 4.0_f32;
                    let label_w = (sw_x - entry.x - 12.0_f32).max(20.0_f32);
                    let fg = if *active { primary_fg } else { muted_fg };
                    if let Some(first) = atlas.font.split(caption, label_w).first() {
                        batch.text_styled(atlas, first, entry.x + 8.0_f32, entry.y + 5.0_f32, fg, true);
                    }
                    let swatch_argb = if (*hue - ore_ui::DEFAULT_ACCENT_HUE).abs() < 1.0_f32 {
                        ore_ui::BTN_PRIMARY
                    } else {
                        ore_ui::hsv_to_argb(*hue, 0.72_f32, 0.62_f32)
                    };
                    ore_ui::border_1px(batch, atlas, sw_x, sw_y, sw, sw, ore_ui::BORDER_OUTER);
                    ore_ui::fill_argb(
                        batch,
                        atlas,
                        sw_x + 1.0_f32,
                        sw_y + 1.0_f32,
                        sw - 2.0_f32,
                        sw - 2.0_f32,
                        swatch_argb,
                    );
                    batch.text(
                        atlas,
                        &deg_str,
                        deg_x,
                        entry.y + 5.0_f32,
                        if *active { accent_fg } else { muted_fg },
                        true,
                    );
                    ore_ui::hue_slider(
                        batch,
                        atlas,
                        entry.x + 8.0_f32,
                        entry.y + 19.0_f32,
                        (entry.w - 16.0_f32).max(20.0_f32),
                        18.0_f32,
                        *hue,
                        *active,
                        row_hover || is_dragging,
                    );
                }
                MobileRow::ActionPair {
                    left_label,
                    left_primary,
                    right_label,
                    right_primary,
                    ..
                } => {
                    let gap = 6.0_f32;
                    let half_w = ((entry.w - gap) * 0.5_f32).floor().max(32.0_f32);
                    let right_w = (entry.w - half_w - gap).max(32.0_f32);
                    let left_hover = in_list
                        && ore_ui::rect_contains_touch(
                            entry.x,
                            entry.y,
                            half_w,
                            entry.h,
                            cursor.0,
                            cursor.1,
                        );
                    let right_x = entry.x + half_w + gap;
                    let right_hover = in_list
                        && ore_ui::rect_contains_touch(
                            right_x,
                            entry.y,
                            right_w,
                            entry.h,
                            cursor.0,
                            cursor.1,
                        );
                    ore_ui::button_text(
                        batch,
                        atlas,
                        entry.x,
                        entry.y,
                        half_w,
                        entry.h,
                        left_label,
                        if *left_primary {
                            ore_ui::ButtonVariant::Primary
                        } else {
                            ore_ui::ButtonVariant::Secondary
                        },
                        true,
                        left_hover,
                        false,
                    );
                    ore_ui::button_text(
                        batch,
                        atlas,
                        right_x,
                        entry.y,
                        right_w,
                        entry.h,
                        right_label,
                        if *right_primary {
                            ore_ui::ButtonVariant::Primary
                        } else {
                            ore_ui::ButtonVariant::Secondary
                        },
                        true,
                        right_hover,
                        false,
                    );
                }
                MobileRow::CatalogCard(item) => {
                    let installed = self
                        .catalog
                        .is_installed_cached(item.kind, &item.filename, &item.id);
                    let downloading = active_dl.as_ref().and_then(|(id, done, total)| {
                        (id == &item.id).then_some((*done, *total))
                    });
                    ore_ui::card(
                        batch,
                        atlas,
                        entry.x,
                        entry.y,
                        entry.w,
                        entry.h,
                        installed,
                        row_hover && (item.compatible || installed),
                    );
                    let btn_w = 64.0_f32;
                    let btn_x = entry.x + entry.w - btn_w - 6.0_f32;
                    let max_text_w = (btn_x - entry.x - 12.0_f32).max(28.0_f32);

                    // Title + version/size/format metadata line.
                    let size_str = format_catalog_size(item.size);
                    let tag = if item.raw_kind == "shaderpack" {
                        " [.zip]"
                    } else {
                        ""
                    };
                    let meta = match (item.version.is_empty(), size_str.is_empty()) {
                        (false, false) => format!(" v{}{tag} - {size_str}", item.version),
                        (false, true) => format!(" v{}{tag}", item.version),
                        (true, false) => format!("{tag} {size_str}"),
                        (true, true) => tag.to_owned(),
                    };
                    let title_fg = if item.compatible || installed {
                        primary_fg
                    } else {
                        muted_fg
                    };
                    let title_lines = atlas.font.split(&Text::literal(&item.name), max_text_w);
                    if let Some(first) = title_lines.first() {
                        batch.text_styled(
                            atlas,
                            first,
                            entry.x + 8.0_f32,
                            entry.y + 6.0_f32,
                            title_fg,
                            true,
                        );
                        let tw = atlas.font.width_text(first);
                        let rem = (max_text_w - tw - 2.0_f32).max(0.0_f32);
                        if !meta.is_empty() && rem >= 24.0_f32 {
                            let meta_lines = atlas.font.split(&Text::literal(&meta), rem);
                            if let Some(m0) = meta_lines.first() {
                                batch.text_styled(
                                    atlas,
                                    m0,
                                    entry.x + 8.0_f32 + tw + 2.0_f32,
                                    entry.y + 6.0_f32,
                                    if item.raw_kind == "shaderpack" {
                                        accent_fg
                                    } else {
                                        muted_fg
                                    },
                                    true,
                                );
                            }
                        }
                    }

                    // 2-line summary (or clear compatibility note for unsupported API 0.2 shaders).
                    if !item.compatible
                        && let Some(ref note) = item.compat_note
                    {
                        for (li, line) in atlas
                            .font
                            .split(&Text::literal(note), max_text_w)
                            .iter()
                            .take(2)
                            .enumerate()
                        {
                            batch.text_styled(
                                atlas,
                                line,
                                entry.x + 8.0_f32,
                                entry.y + 19.0_f32 + li as f32 * 10.0_f32,
                                ore_ui::argb_to_abgr(ore_ui::TEXT_DANGER),
                                true,
                            );
                        }
                    } else if !item.summary.is_empty() {
                        for (li, line) in atlas
                            .font
                            .split(&Text::literal(&item.summary), max_text_w)
                            .iter()
                            .take(2)
                            .enumerate()
                        {
                            batch.text_styled(
                                atlas,
                                line,
                                entry.x + 8.0_f32,
                                entry.y + 19.0_f32 + li as f32 * 10.0_f32,
                                secondary_fg,
                                true,
                            );
                        }
                    }

                    // Right action control: downloading progress, Installed + Delete, Install, or API badge.
                    if let Some((done, total)) = downloading {
                        let pct = if total > 0 {
                            ((done as f64 / total as f64).clamp(0.0_f64, 1.0_f64) * 100.0_f64)
                                .round() as u32
                        } else {
                            0
                        };
                        let label = if total > 0 {
                            format!("{pct}%")
                        } else {
                            "...".to_owned()
                        };
                        ore_ui::button(
                            batch,
                            atlas,
                            btn_x,
                            entry.y + 15.0_f32,
                            btn_w,
                            24.0_f32,
                            &label,
                            ore_ui::ButtonVariant::Secondary,
                            false,
                            false,
                            false,
                        );
                    } else if installed {
                        let badge = "Installed";
                        let bw = HudBatch::text_width(atlas, badge);
                        batch.text(
                            atlas,
                            badge,
                            btn_x + ((btn_w - bw) * 0.5_f32).floor(),
                            entry.y + 6.0_f32,
                            accent_fg,
                            true,
                        );
                        let by = entry.y + 22.0_f32;
                        let bh = in_list
                            && ore_ui::rect_contains_touch(
                                btn_x, by, btn_w, 24.0_f32, cursor.0, cursor.1,
                            );
                        ore_ui::button(
                            batch,
                            atlas,
                            btn_x,
                            by,
                            btn_w,
                            24.0_f32,
                            "Delete",
                            ore_ui::ButtonVariant::Danger,
                            true,
                            bh,
                            false,
                        );
                    } else if !item.compatible {
                        let badge = if !item.api.is_empty() {
                            format!("API {}", item.api)
                        } else {
                            "Desktop".to_owned()
                        };
                        ore_ui::button(
                            batch,
                            atlas,
                            btn_x,
                            entry.y + 15.0_f32,
                            btn_w,
                            24.0_f32,
                            &badge,
                            ore_ui::ButtonVariant::Secondary,
                            false,
                            false,
                            false,
                        );
                    } else {
                        let by = entry.y + 15.0_f32;
                        let bh = in_list
                            && ore_ui::rect_contains_touch(
                                btn_x, by, btn_w, 24.0_f32, cursor.0, cursor.1,
                            );
                        ore_ui::button(
                            batch,
                            atlas,
                            btn_x,
                            by,
                            btn_w,
                            24.0_f32,
                            "Install",
                            ore_ui::ButtonVariant::Primary,
                            true,
                            bh,
                            false,
                        );
                    }
                }
                MobileRow::LanguageRow {
                    label, selected, ..
                } => {
                    ore_ui::card(
                        batch,
                        atlas,
                        entry.x,
                        entry.y,
                        entry.w,
                        entry.h,
                        *selected,
                        row_hover,
                    );
                    let tw = atlas.font.width_text(label);
                    batch.text_styled(
                        atlas,
                        label,
                        entry.x + ((entry.w - tw) / 2.0).floor(),
                        entry.y + ((entry.h - 8.0) / 2.0).floor(),
                        primary_fg,
                        true,
                    );
                }
            }
        }
        batch.clip_since(list_start, cx, ml.list_top, cx + cw, ml.list_bottom);

        ore_ui::scrollbar(
            batch,
            atlas,
            ml.scrollbar_x,
            ml.list_top + 2.0,
            ml.list_bottom - 2.0,
            ml.content_h,
            self.scroll,
            5.0,
        );
    }

    fn click_mobile(
        &mut self,
        s: &mut Settings,
        atlas: &HudAtlas,
        x: f32,
        y: f32,
        size: (f32, f32),
        framebuffer: [i32; 2],
        drag: bool,
        right: bool,
    ) -> Vec<Event> {
        let ml = self.mobile_layout(s, size.0, size.1);
        let mut events = Vec::new();

        if drag {
            if let Some(previous_y) = self.scrollbar_drag_y {
                if let Some((_, thumb)) = ui::scrollbar_thumb(
                    ml.list_top + 2.0,
                    ml.list_bottom - 2.0,
                    ml.content_h,
                    self.scroll,
                ) {
                    let max = (ml.content_h - (ml.list_bottom - ml.list_top)).max(0.0);
                    let track = ((ml.list_bottom - ml.list_top - 4.0) - thumb).max(1.0);
                    self.scroll = (self.scroll + (y - previous_y) * max / track).clamp(0.0, max);
                    self.scrollbar_drag_y = Some(y);
                } else {
                    self.scrollbar_drag_y = None;
                }
                return events;
            }
            if let Some(opt) = self.dragging
                && let Some(entry) = ml.entries.iter().find(|e| {
                    matches!(
                        e.row,
                        MobileRow::Slider {
                            target: MobileSliderTarget::Vanilla(o),
                            ..
                        } if o == opt
                    )
                })
            {
                let v = ore_ui::slider_value(entry.x + 8.0, (entry.w - 16.0).max(20.0), x);
                self.slider_value = Some((opt, v, Instant::now()));
                set_slider(opt, s, v);
                events.push(Event::Changed);
                return events;
            }
            if let Some(TouchOpt::AccentHue) = self.dragging_touch
                && let Some(entry) = ml
                    .entries
                    .iter()
                    .find(|e| matches!(e.row, MobileRow::HueSlider { .. }))
            {
                let hue = ore_ui::hue_slider_value(
                    entry.x + 8.0_f32,
                    (entry.w - 16.0_f32).max(20.0_f32),
                    x,
                );
                TouchOpt::set_hue(s, hue);
                events.push(Event::Changed);
                return events;
            }
            if let Some(opt) = self.dragging_touch
                && let Some(entry) = ml.entries.iter().find(|e| {
                    matches!(
                        e.row,
                        MobileRow::Slider {
                            target: MobileSliderTarget::Touch(o),
                            ..
                        } if o == opt
                    )
                })
            {
                let v = ore_ui::slider_value(entry.x + 8.0, (entry.w - 16.0).max(20.0), x);
                opt.set_slider(s, v);
                events.push(Event::Changed);
                return events;
            }
            return events;
        }

        if self.selected_pad_action.take().is_some() {
            return events;
        }
        if self.selected_key.is_some() {
            let button = if right {
                winit::event::MouseButton::Right
            } else {
                winit::event::MouseButton::Left
            };
            return self.bind_mouse(s, button);
        }
        if right {
            return events;
        }

        // Header Back / Close buttons.
        if let Some(back) = ml.back_btn
            && ore_ui::rect_contains_touch(back[0], back[1], back[2], back[3], x, y)
        {
            events.push(Event::ButtonClick);
            events.extend(self.back(s));
            return events;
        }
        if ore_ui::rect_contains_touch(
            ml.close_btn[0],
            ml.close_btn[1],
            ml.close_btn[2],
            ml.close_btn[3],
            x,
            y,
        ) {
            events.push(Event::ButtonClick);
            // Close settings cleanly from the root (applying pending language choice).
            while !self.stack.is_empty() {
                events.extend(self.back(s));
            }
            return events;
        }

        // Left category sidebar clicks.
        let [sbx, sby, sbw, sbh] = ml.sidebar;
        if ore_ui::rect_contains(sbx, sby, sbw, sbh, x, y) {
            for (i, (_, target)) in MOBILE_SIDEBAR.iter().enumerate() {
                let ry = sby + 2.0 + i as f32 * 24.0 - self.sidebar_scroll;
                if y >= ry && y < ry + 24.0 {
                    events.push(Event::ButtonClick);
                    let target = *target;
                    if target == Page::Packs {
                        self.push(Page::Packs);
                        return events;
                    }
                    // Apply pending language choice before switching tabs.
                    if ml.page == Page::Language
                        && let Some(code) = self.language_choice.take()
                        && code != s.language
                    {
                        s.language = code.clone();
                        events.push(Event::Language(code));
                        events.push(Event::Changed);
                    }
                    self.scroll = 0.0;
                    self.scrollbar_drag_y = None;
                    self.selected_key = None;
                    self.selected_pad_action = None;
                    self.settings_search.focused = false;
                    self.language_search.focused = false;
                    self.catalog_search.focused = false;
                    if target == Page::Language {
                        self.language_choice = None;
                        self.language_search.set_value("");
                        self.center_language = true;
                    } else if matches!(target, Page::Video | Page::Controls | Page::KeyBinds) {
                        self.settings_search.set_value("");
                    } else if target == Page::ShaderPacks {
                        events.push(Event::ListShaderPacks);
                    } else if target == Page::Mods {
                        events.push(Event::RescanMods);
                    }
                    if self.stack.len() > 1 {
                        self.stack.truncate(1);
                    }
                    if self.stack.first() == Some(&Page::Main) {
                        self.mobile_tab = target;
                    } else if let Some(root) = self.stack.first_mut() {
                        *root = target;
                    }
                    return events;
                }
            }
            return events;
        }

        // Online Catalog top tab strip.
        if let (Page::OnlineCatalog(_), Some(tr_rect)) = (ml.page, ml.catalog_tabs)
            && let Some(idx) = ore_ui::tab_strip_hit(
                tr_rect[0],
                tr_rect[1],
                tr_rect[2],
                tr_rect[3],
                3,
                x,
                y,
            )
        {
            events.push(Event::ButtonClick);
            self.apply_act(
                Act::CatalogTab(CatalogKind::from_tab_index(idx)),
                s,
                framebuffer,
                false,
                &mut events,
            );
            return events;
        }

        // Online Catalog Refresh button.
        if let Some(rb) = ml.catalog_refresh_btn
            && !self.catalog.is_loading()
            && ore_ui::rect_contains_touch(rb[0], rb[1], rb[2], rb[3], x, y)
        {
            events.push(Event::ButtonClick);
            self.apply_act(Act::CatalogRefresh, s, framebuffer, false, &mut events);
            return events;
        }

        // Search field focus inside right pane (inline `X` clears & unfocuses).
        if let Some(sr) = ml.search_rect {
            let clear_hit = ore_ui::search_clear_hit(sr[0], sr[1], sr[2], sr[3], x, y);
            let hit = ore_ui::rect_contains_touch(sr[0], sr[1], sr[2], sr[3], x, y);
            if matches!(ml.page, Page::OnlineCatalog(_)) {
                if clear_hit && (self.catalog_search.focused || !self.catalog_search.value.is_empty()) {
                    self.catalog_search.set_value("");
                    self.catalog_search.focused = false;
                    self.scroll = 0.0_f32;
                    events.push(Event::ButtonClick);
                    return events;
                }
                self.catalog_search.focused = hit;
                if hit {
                    self.catalog_search.click(atlas, x, false, false);
                    self.scroll = 0.0_f32;
                    return events;
                }
            } else if ml.page == Page::Language {
                if clear_hit && (self.language_search.focused || !self.language_search.value.is_empty()) {
                    self.language_search.set_value("");
                    self.language_search.focused = false;
                    self.scroll = 0.0;
                    events.push(Event::ButtonClick);
                    return events;
                }
                self.language_search.focused = hit;
                if hit {
                    self.language_search.click(atlas, x, false, false);
                    self.scroll = 0.0;
                    return events;
                }
            } else {
                if clear_hit && (self.settings_search.focused || !self.settings_search.value.is_empty()) {
                    self.settings_search.set_value("");
                    self.settings_search.focused = false;
                    self.scroll = 0.0;
                    events.push(Event::ButtonClick);
                    return events;
                }
                self.settings_search.focused = hit;
                if hit {
                    self.settings_search.click(atlas, x, false, false);
                    self.scroll = 0.0;
                    events.push(Event::ButtonClick);
                    return events;
                }
            }
        }

        // Scrollbar drag in right pane (tight grab column clear of row controls).
        if ui::scrollbar_thumb(
            ml.list_top + 2.0_f32,
            ml.list_bottom - 2.0_f32,
            ml.content_h,
            self.scroll,
        )
        .is_some()
            && x >= ml.scrollbar_x - 2.0_f32
            && x <= ml.scrollbar_x + 10.0_f32
            && y >= ml.list_top
            && y < ml.list_bottom
        {
            self.scrollbar_drag_y = Some(y);
            return events;
        }

        // Right-pane option row interactions.
        if y < ml.list_top || y >= ml.list_bottom {
            return events;
        }
        for entry in ml.entries {
            if !ore_ui::rect_contains(entry.x - 2.0_f32, entry.y, entry.w + 4.0_f32, entry.h, x, y)
            {
                continue;
            }
            match entry.row {
                MobileRow::ToggleWithDelete {
                    active,
                    toggle_act,
                    delete_act,
                    can_delete,
                    ..
                } => {
                    let del_w = 46.0_f32;
                    let del_x = entry.x + entry.w - del_w - 6.0_f32;
                    if can_delete
                        && ore_ui::rect_contains_touch(
                            del_x - 2.0_f32,
                            entry.y + 2.0_f32,
                            del_w + 4.0_f32,
                            entry.h - 4.0_f32,
                            x,
                            y,
                        )
                    {
                        events.push(Event::ButtonClick);
                        self.apply_act(delete_act, s, framebuffer, false, &mut events);
                    } else if active {
                        events.push(Event::ButtonClick);
                        self.apply_act(toggle_act, s, framebuffer, right, &mut events);
                    }
                }
                MobileRow::Toggle {
                    active: true, act, ..
                }
                | MobileRow::Cycle {
                    active: true, act, ..
                }
                | MobileRow::Button {
                    active: true, act, ..
                } => {
                    events.push(Event::ButtonClick);
                    self.apply_act(act, s, framebuffer, right, &mut events);
                }
                MobileRow::Slider {
                    active: true,
                    target,
                    ..
                } => {
                    let v = ore_ui::slider_value(entry.x + 8.0, (entry.w - 16.0).max(20.0), x);
                    match target {
                        MobileSliderTarget::Vanilla(opt) => {
                            self.dragging = Some(opt);
                            self.slider_value = Some((opt, v, Instant::now()));
                            set_slider(opt, s, v);
                        }
                        MobileSliderTarget::Touch(opt) => {
                            self.dragging_touch = Some(opt);
                            opt.set_slider(s, v);
                        }
                    }
                    events.push(Event::Changed);
                }
                MobileRow::Segmented { labels, opt, .. } => {
                    let tx = entry.x + 6.0;
                    let ty = entry.y + 18.0;
                    let tw = (entry.w - 12.0).max(40.0);
                    if let Some(idx) = ore_ui::tab_strip_hit(tx, ty, tw, 22.0, labels.len(), x, y) {
                        events.push(Event::ButtonClick);
                        self.apply_act(Act::TouchChoice(opt, idx), s, framebuffer, false, &mut events);
                    }
                }
                MobileRow::KeyBind {
                    is_default,
                    bind_act,
                    reset_act,
                    ..
                } => {
                    let reset_w = 46.0;
                    let key_w = (entry.w * 0.30).clamp(58.0, 82.0).floor();
                    let reset_x = entry.x + entry.w - reset_w - 5.0;
                    let key_x = reset_x - key_w - 4.0;
                    if !is_default
                        && ore_ui::rect_contains_touch(reset_x, entry.y + 4.0, reset_w, 20.0, x, y)
                    {
                        events.push(Event::ButtonClick);
                        self.apply_act(reset_act, s, framebuffer, false, &mut events);
                    } else if ore_ui::rect_contains_touch(key_x, entry.y + 4.0, key_w, 20.0, x, y) {
                        events.push(Event::ButtonClick);
                        self.apply_act(bind_act, s, framebuffer, false, &mut events);
                    }
                }
                MobileRow::HueSlider { .. } => {
                    let hue = ore_ui::hue_slider_value(
                        entry.x + 8.0_f32,
                        (entry.w - 16.0_f32).max(20.0_f32),
                        x,
                    );
                    self.dragging_touch = Some(TouchOpt::AccentHue);
                    TouchOpt::set_hue(s, hue);
                    events.push(Event::Changed);
                }
                MobileRow::ActionPair {
                    left_act,
                    right_act,
                    ..
                } => {
                    let gap = 6.0_f32;
                    let half_w = ((entry.w - gap) * 0.5_f32).floor().max(32.0_f32);
                    let right_x = entry.x + half_w + gap;
                    let right_w = (entry.w - half_w - gap).max(32.0_f32);
                    if ore_ui::rect_contains_touch(entry.x, entry.y, half_w, entry.h, x, y) {
                        events.push(Event::ButtonClick);
                        self.apply_act(left_act, s, framebuffer, false, &mut events);
                    } else if ore_ui::rect_contains_touch(right_x, entry.y, right_w, entry.h, x, y)
                    {
                        events.push(Event::ButtonClick);
                        self.apply_act(right_act, s, framebuffer, false, &mut events);
                    }
                }
                MobileRow::CatalogCard(item) => {
                    let btn_w = 64.0_f32;
                    let btn_x = entry.x + entry.w - btn_w - 6.0_f32;
                    let downloading = self
                        .catalog
                        .active_download()
                        .is_some_and(|(id, _, _)| id == item.id);
                    if !downloading {
                        let installed = self
                            .catalog
                            .is_installed_cached(item.kind, &item.filename, &item.id);
                        if installed {
                            let by = entry.y + 22.0_f32;
                            if ore_ui::rect_contains_touch(
                                btn_x - 4.0_f32,
                                by - 2.0_f32,
                                btn_w + 8.0_f32,
                                28.0_f32,
                                x,
                                y,
                            ) {
                                events.push(Event::ButtonClick);
                                self.apply_act(
                                    Act::CatalogUninstall(item.kind, item.filename, item.id),
                                    s,
                                    framebuffer,
                                    false,
                                    &mut events,
                                );
                            }
                        } else if !item.compatible {
                            if let Some(note) = item.compat_note {
                                self.set_status(note);
                            }
                        } else if ore_ui::rect_contains_touch(
                            btn_x - 6.0_f32,
                            entry.y + 6.0_f32,
                            btn_w + 10.0_f32,
                            entry.h - 12.0_f32,
                            x,
                            y,
                        ) {
                            events.push(Event::ButtonClick);
                            self.apply_act(
                                Act::CatalogInstall(item.kind, item.id),
                                s,
                                framebuffer,
                                false,
                                &mut events,
                            );
                        }
                    }
                }
                MobileRow::LanguageRow { code, .. } => {
                    events.push(Event::ButtonClick);
                    if code != s.language {
                        s.language = code.clone();
                        self.language_choice = Some(code.clone());
                        events.push(Event::Language(code));
                        events.push(Event::Changed);
                    } else {
                        self.language_choice = Some(code);
                    }
                }
                _ => {}
            }
            break;
        }
        events
    }

    fn scroll_mobile(&mut self, s: &Settings, size: (f32, f32), cursor: (f32, f32), amount: f32) {
        let ml = self.mobile_layout(s, size.0, size.1);
        let [sbx, sby, sbw, sbh] = ml.sidebar;
        if ore_ui::rect_contains(sbx, sby, sbw, sbh, cursor.0, cursor.1) {
            let max_sb = (ml.sidebar_content_h - sbh).max(0.0_f32);
            self.sidebar_scroll = (self.sidebar_scroll - amount * 30.0_f32).clamp(0.0_f32, max_sb);
        } else {
            let max_c = (ml.content_h - (ml.list_bottom - ml.list_top)).max(0.0_f32);
            self.scroll = (self.scroll - amount * 30.0_f32).clamp(0.0_f32, max_c);
        }
    }

    // -----------------------------------------------------------------------
    // Desktop Online Catalog (`Page::OnlineCatalog` when `!mobile_ui_active()`)
    // -----------------------------------------------------------------------

    fn desktop_catalog_geom(&mut self, kind: CatalogKind, w: f32, h: f32) -> DesktopCatalogGeom {
        let panel_w = (w - 32.0_f32).clamp(240.0_f32, 360.0_f32).floor();
        let px = ((w - panel_w) * 0.5_f32).floor();
        let tabs = [px, 28.0_f32, panel_w, 22.0_f32];
        let ref_w = 58.0_f32;
        let search = [px, 54.0_f32, (panel_w - ref_w - 4.0_f32).max(60.0_f32), 20.0_f32];
        let refresh = [px + search[2] + 4.0_f32, 54.0_f32, ref_w, 20.0_f32];
        self.catalog_search.x = search[0];
        self.catalog_search.y = search[1];
        self.catalog_search.width = search[2];
        self.catalog_search.height = search[3];

        let mut list_top = 78.0_f32;
        let status = if self.catalog.active_download().is_some() {
            let r = [px, list_top, panel_w, 24.0_f32];
            list_top += 26.0_f32;
            Some(r)
        } else if self.catalog.error().is_some()
            || self.catalog.status_message().is_some()
            || self.status_banner.is_some()
        {
            let r = [px, list_top, panel_w, 13.0_f32];
            list_top += 15.0_f32;
            Some(r)
        } else {
            None
        };
        let list_bottom = (h - 34.0_f32).max(list_top + 40.0_f32);
        let items = self.catalog.items(kind, &self.catalog_search.value);
        let content_h = (items.len() as f32 * 58.0_f32 + 6.0_f32).max(24.0_f32);
        let max_scroll = (content_h - (list_bottom - list_top)).max(0.0_f32);
        self.scroll = self.scroll.clamp(0.0_f32, max_scroll);
        let done_btn = [((w - 200.0_f32) * 0.5_f32).floor(), h - 27.0_f32, 200.0_f32, 20.0_f32];
        DesktopCatalogGeom {
            px,
            panel_w,
            tabs,
            search,
            refresh,
            status,
            list_top,
            list_bottom,
            scrollbar_x: px + panel_w - 6.0_f32,
            content_h,
            done_btn,
            items,
        }
    }

    fn draw_catalog_desktop(
        &mut self,
        kind: CatalogKind,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        cursor: (f32, f32),
    ) {
        let (w, h) = (batch.width, batch.height);
        let g = self.desktop_catalog_geom(kind, w, h);
        ore_ui::screen_backdrop(batch, atlas, self.in_world);
        ore_ui::header_bar(batch, atlas, 0.0_f32, 0.0_f32, w, 24.0_f32, "Online Catalog", true);

        let labels = ["Mods", "Shaders", "Resource Packs"];
        let hovered_tab = ore_ui::tab_strip_hit(
            g.tabs[0],
            g.tabs[1],
            g.tabs[2],
            g.tabs[3],
            labels.len(),
            cursor.0,
            cursor.1,
        );
        ore_ui::tab_strip(
            batch,
            atlas,
            g.tabs[0],
            g.tabs[1],
            g.tabs[2],
            g.tabs[3],
            &labels,
            kind.tab_index(),
            hovered_tab,
        );

        let shown = if self.catalog_search.focused {
            format!("{}|", self.catalog_search.value)
        } else {
            self.catalog_search.value.clone()
        };
        ore_ui::text_field(
            batch,
            atlas,
            g.search[0],
            g.search[1],
            g.search[2],
            g.search[3],
            &shown,
            "Search catalog...",
            self.catalog_search.focused,
            true,
        );
        if self.catalog_search.focused || !self.catalog_search.value.is_empty() {
            let ch = ore_ui::search_clear_hit(
                g.search[0],
                g.search[1],
                g.search[2],
                g.search[3],
                cursor.0,
                cursor.1,
            );
            ore_ui::draw_search_clear(batch, atlas, g.search[0], g.search[1], g.search[2], g.search[3], ch);
        }

        let loading = self.catalog.is_loading();
        let ref_hover = ore_ui::rect_contains(
            g.refresh[0],
            g.refresh[1],
            g.refresh[2],
            g.refresh[3],
            cursor.0,
            cursor.1,
        );
        ore_ui::button(
            batch,
            atlas,
            g.refresh[0],
            g.refresh[1],
            g.refresh[2],
            g.refresh[3],
            if loading { "..." } else { "Refresh" },
            ore_ui::ButtonVariant::Secondary,
            !loading,
            ref_hover && !loading,
            false,
        );

        let active_dl = self.catalog.active_download();
        if let Some(st) = g.status {
            if let Some((ref dl_id, done, total)) = active_dl {
                let (msg, frac) = format_download_status(dl_id, done, total);
                let lines = atlas.font.split(&Text::literal(msg), st[2]);
                if let Some(first) = lines.first() {
                    batch.text_styled(
                        atlas,
                        first,
                        st[0],
                        st[1] + 1.0_f32,
                        ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY),
                        true,
                    );
                }
                ore_ui::progress_bar(batch, atlas, st[0], st[1] + 12.0_f32, st[2], 10.0_f32, frac);
            } else if let Some(err) = self.catalog.error() {
                let lines = atlas.font.split(&Text::literal(err), st[2]);
                if let Some(first) = lines.first() {
                    batch.text_styled(
                        atlas,
                        first,
                        st[0],
                        st[1] + 2.0_f32,
                        ore_ui::argb_to_abgr(ore_ui::TEXT_DANGER),
                        true,
                    );
                }
            } else if let Some(msg) = self
                .catalog
                .status_message()
                .or_else(|| self.status_banner.as_ref().map(|(m, _)| m.clone()))
            {
                let lines = atlas.font.split(&Text::literal(msg), st[2]);
                if let Some(first) = lines.first() {
                    batch.text_styled(
                        atlas,
                        first,
                        st[0],
                        st[1] + 2.0_f32,
                        ore_ui::argb_to_abgr(ore_ui::accent_bright()),
                        true,
                    );
                }
            }
        }

        ore_ui::inset_well(
            batch,
            atlas,
            g.px,
            g.list_top,
            g.panel_w,
            g.list_bottom - g.list_top,
        );

        let list_start = batch.vertices.len();
        let in_list = cursor.1 >= g.list_top && cursor.1 < g.list_bottom;
        let primary_fg = ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY);
        let secondary_fg = ore_ui::argb_to_abgr(ore_ui::TEXT_SECONDARY);
        let muted_fg = ore_ui::argb_to_abgr(ore_ui::TEXT_MUTED);
        let accent_fg = ore_ui::argb_to_abgr(ore_ui::accent_bright());
        let card_x = g.px + 4.0_f32;
        let card_w = (g.panel_w - 16.0_f32).max(80.0_f32);

        if g.items.is_empty() {
            let msg = if loading {
                "Loading online catalog...".to_owned()
            } else if self.catalog.error().is_some() {
                "Could not load catalog. Click Refresh to retry.".to_owned()
            } else {
                format!("No {} found.", kind.label().to_lowercase())
            };
            let tw = HudBatch::text_width(atlas, &msg);
            batch.text(
                atlas,
                &msg,
                g.px + ((g.panel_w - tw) * 0.5_f32).floor(),
                g.list_top + ((g.list_bottom - g.list_top - 8.0_f32) * 0.5_f32).floor(),
                muted_fg,
                true,
            );
        } else {
            for (i, item) in g.items.iter().enumerate() {
                let cy = g.list_top + 4.0_f32 + i as f32 * 58.0_f32 - self.scroll;
                let ch = 54.0_f32;
                if cy + ch < g.list_top || cy > g.list_bottom {
                    continue;
                }
                let installed = self
                    .catalog
                    .is_installed_cached(item.kind, &item.filename, &item.id);
                let downloading = active_dl.as_ref().and_then(|(id, done, total)| {
                    (id == &item.id).then_some((*done, *total))
                });
                let row_hover =
                    in_list && ore_ui::rect_contains(card_x, cy, card_w, ch, cursor.0, cursor.1);
                ore_ui::card(batch, atlas, card_x, cy, card_w, ch, installed, row_hover);

                let btn_w = 56.0_f32;
                let btn_x = card_x + card_w - btn_w - 6.0_f32;
                let max_text_w = (btn_x - card_x - 14.0_f32).max(28.0_f32);
                let size_str = format_catalog_size(item.size);
                let meta = match (item.version.is_empty(), size_str.is_empty()) {
                    (false, false) => format!(" v{} - {size_str}", item.version),
                    (false, true) => format!(" v{}", item.version),
                    (true, false) => format!(" {size_str}"),
                    (true, true) => String::new(),
                };
                if let Some(first) = atlas.font.split(&Text::literal(&item.name), max_text_w).first() {
                    batch.text_styled(atlas, first, card_x + 8.0_f32, cy + 6.0_f32, primary_fg, true);
                    let tw = atlas.font.width_text(first);
                    let rem = (max_text_w - tw - 2.0_f32).max(0.0_f32);
                    if !meta.is_empty() && rem >= 24.0_f32
                        && let Some(m0) = atlas.font.split(&Text::literal(&meta), rem).first()
                    {
                        batch.text_styled(
                            atlas,
                            m0,
                            card_x + 8.0_f32 + tw + 2.0_f32,
                            cy + 6.0_f32,
                            muted_fg,
                            true,
                        );
                    }
                }
                if !item.summary.is_empty() {
                    for (li, line) in atlas
                        .font
                        .split(&Text::literal(&item.summary), max_text_w)
                        .iter()
                        .take(2)
                        .enumerate()
                    {
                        batch.text_styled(
                            atlas,
                            line,
                            card_x + 8.0_f32,
                            cy + 19.0_f32 + li as f32 * 10.0_f32,
                            secondary_fg,
                            true,
                        );
                    }
                }
                if let Some((done, total)) = downloading {
                    let pct = if total > 0 {
                        ((done as f64 / total as f64).clamp(0.0_f64, 1.0_f64) * 100.0_f64).round()
                            as u32
                    } else {
                        0
                    };
                    let label = if total > 0 {
                        format!("{pct}%")
                    } else {
                        "...".to_owned()
                    };
                    ore_ui::button(
                        batch,
                        atlas,
                        btn_x,
                        cy + 16.0_f32,
                        btn_w,
                        22.0_f32,
                        &label,
                        ore_ui::ButtonVariant::Secondary,
                        false,
                        false,
                        false,
                    );
                } else if installed {
                    let badge = "Installed";
                    let bw = HudBatch::text_width(atlas, badge);
                    batch.text(
                        atlas,
                        badge,
                        btn_x + ((btn_w - bw) * 0.5_f32).floor(),
                        cy + 7.0_f32,
                        accent_fg,
                        true,
                    );
                    let by = cy + 24.0_f32;
                    let bh = in_list && ore_ui::rect_contains(btn_x, by, btn_w, 22.0_f32, cursor.0, cursor.1);
                    ore_ui::button(
                        batch,
                        atlas,
                        btn_x,
                        by,
                        btn_w,
                        22.0_f32,
                        "Delete",
                        ore_ui::ButtonVariant::Danger,
                        true,
                        bh,
                        false,
                    );
                } else if !item.compatible {
                    let badge = if !item.api.is_empty() {
                        format!("API {}", item.api)
                    } else {
                        "Desktop".to_owned()
                    };
                    ore_ui::button(
                        batch,
                        atlas,
                        btn_x,
                        cy + 16.0_f32,
                        btn_w,
                        22.0_f32,
                        &badge,
                        ore_ui::ButtonVariant::Secondary,
                        false,
                        false,
                        false,
                    );
                } else {
                    let by = cy + 16.0_f32;
                    let bh = in_list && ore_ui::rect_contains(btn_x, by, btn_w, 22.0_f32, cursor.0, cursor.1);
                    ore_ui::button(
                        batch,
                        atlas,
                        btn_x,
                        by,
                        btn_w,
                        22.0_f32,
                        "Install",
                        ore_ui::ButtonVariant::Primary,
                        true,
                        bh,
                        false,
                    );
                }
            }
        }
        batch.clip_since(
            list_start,
            g.px + 2.0_f32,
            g.list_top + 2.0_f32,
            g.px + g.panel_w - 2.0_f32,
            g.list_bottom - 2.0_f32,
        );

        ore_ui::scrollbar(
            batch,
            atlas,
            g.scrollbar_x,
            g.list_top + 2.0_f32,
            g.list_bottom - 2.0_f32,
            g.content_h,
            self.scroll,
            4.0_f32,
        );

        let done_hover = ore_ui::rect_contains(
            g.done_btn[0],
            g.done_btn[1],
            g.done_btn[2],
            g.done_btn[3],
            cursor.0,
            cursor.1,
        );
        ore_ui::button_text(
            batch,
            atlas,
            g.done_btn[0],
            g.done_btn[1],
            g.done_btn[2],
            g.done_btn[3],
            &tr("gui.done"),
            ore_ui::ButtonVariant::Primary,
            true,
            done_hover,
            false,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn click_catalog_desktop(
        &mut self,
        kind: CatalogKind,
        s: &mut Settings,
        atlas: &HudAtlas,
        x: f32,
        y: f32,
        size: (f32, f32),
        framebuffer: [i32; 2],
        drag: bool,
        right: bool,
    ) -> Vec<Event> {
        let g = self.desktop_catalog_geom(kind, size.0, size.1);
        let mut events = Vec::new();
        if drag {
            if let Some(previous_y) = self.scrollbar_drag_y {
                if let Some((_, thumb)) = ui::scrollbar_thumb(
                    g.list_top + 2.0_f32,
                    g.list_bottom - 2.0_f32,
                    g.content_h,
                    self.scroll,
                ) {
                    let max = (g.content_h - (g.list_bottom - g.list_top)).max(0.0_f32);
                    let track = ((g.list_bottom - g.list_top - 4.0_f32) - thumb).max(1.0_f32);
                    self.scroll = (self.scroll + (y - previous_y) * max / track).clamp(0.0_f32, max);
                    self.scrollbar_drag_y = Some(y);
                } else {
                    self.scrollbar_drag_y = None;
                }
            }
            return events;
        }
        if right {
            return events;
        }
        if let Some(idx) =
            ore_ui::tab_strip_hit(g.tabs[0], g.tabs[1], g.tabs[2], g.tabs[3], 3, x, y)
        {
            events.push(Event::ButtonClick);
            self.apply_act(
                Act::CatalogTab(CatalogKind::from_tab_index(idx)),
                s,
                framebuffer,
                false,
                &mut events,
            );
            return events;
        }
        if (self.catalog_search.focused || !self.catalog_search.value.is_empty())
            && ore_ui::search_clear_hit(g.search[0], g.search[1], g.search[2], g.search[3], x, y)
        {
            self.catalog_search.set_value("");
            self.catalog_search.focused = false;
            self.scroll = 0.0_f32;
            events.push(Event::ButtonClick);
            return events;
        }
        let search_hit =
            ore_ui::rect_contains(g.search[0], g.search[1], g.search[2], g.search[3], x, y);
        self.catalog_search.focused = search_hit;
        if search_hit {
            self.catalog_search.click(atlas, x, false, false);
            self.scroll = 0.0_f32;
            return events;
        }
        if !self.catalog.is_loading()
            && ore_ui::rect_contains(g.refresh[0], g.refresh[1], g.refresh[2], g.refresh[3], x, y)
        {
            events.push(Event::ButtonClick);
            self.apply_act(Act::CatalogRefresh, s, framebuffer, false, &mut events);
            return events;
        }
        if ore_ui::rect_contains(
            g.done_btn[0],
            g.done_btn[1],
            g.done_btn[2],
            g.done_btn[3],
            x,
            y,
        ) {
            events.push(Event::ButtonClick);
            events.extend(self.back(s));
            return events;
        }
        if ui::scrollbar_thumb(
            g.list_top + 2.0_f32,
            g.list_bottom - 2.0_f32,
            g.content_h,
            self.scroll,
        )
        .is_some()
            && x >= g.scrollbar_x - 2.0_f32
            && x <= g.scrollbar_x + 8.0_f32
            && y >= g.list_top
            && y < g.list_bottom
        {
            self.scrollbar_drag_y = Some(y);
            return events;
        }
        if y < g.list_top || y >= g.list_bottom {
            return events;
        }
        let card_x = g.px + 4.0_f32;
        let card_w = (g.panel_w - 16.0_f32).max(80.0_f32);
        let btn_w = 56.0_f32;
        let btn_x = card_x + card_w - btn_w - 6.0_f32;
        for (i, item) in g.items.into_iter().enumerate() {
            let cy = g.list_top + 4.0_f32 + i as f32 * 58.0_f32 - self.scroll;
            if cy + 54.0_f32 < g.list_top || cy > g.list_bottom {
                continue;
            }
            let downloading = self
                .catalog
                .active_download()
                .is_some_and(|(id, _, _)| id == item.id);
            if downloading {
                continue;
            }
            let installed = self
                .catalog
                .is_installed_cached(item.kind, &item.filename, &item.id);
            if installed {
                let by = cy + 24.0_f32;
                if ore_ui::rect_contains(btn_x, by, btn_w, 22.0_f32, x, y) {
                    events.push(Event::ButtonClick);
                    self.apply_act(
                        Act::CatalogUninstall(item.kind, item.filename, item.id),
                        s,
                        framebuffer,
                        false,
                        &mut events,
                    );
                    break;
                }
            } else if item.compatible {
                let by = cy + 16.0_f32;
                if ore_ui::rect_contains(btn_x, by, btn_w, 22.0_f32, x, y) {
                    events.push(Event::ButtonClick);
                    self.apply_act(
                        Act::CatalogInstall(item.kind, item.id),
                        s,
                        framebuffer,
                        false,
                        &mut events,
                    );
                    break;
                }
            }
        }
        events
    }

    fn scroll_catalog_desktop(&mut self, kind: CatalogKind, size: (f32, f32), amount: f32) {
        let g = self.desktop_catalog_geom(kind, size.0, size.1);
        let max_c = (g.content_h - (g.list_bottom - g.list_top)).max(0.0_f32);
        self.scroll = (self.scroll - amount * 24.0_f32).clamp(0.0_f32, max_c);
    }
}

struct DesktopCatalogGeom {
    px: f32,
    panel_w: f32,
    tabs: [f32; 4],
    search: [f32; 4],
    refresh: [f32; 4],
    status: Option<[f32; 4]>,
    list_top: f32,
    list_bottom: f32,
    scrollbar_x: f32,
    content_h: f32,
    done_btn: [f32; 4],
    items: Vec<CatalogItem>,
}

const MOBILE_SIDEBAR: &[(&str, Page)] = &[
    ("Touch", Page::Touch),
    ("Mods", Page::Mods),
    ("Shaders", Page::ShaderPacks),
    ("Resource Packs", Page::Packs),
    ("Video", Page::Video),
    ("Audio", Page::Sound),
    ("Controls", Page::Controls),
    ("General", Page::Main),
    ("Chat", Page::Chat),
    ("Accessibility", Page::Accessibility),
    ("Language", Page::Language),
    ("Horizon", Page::Horizon),
];

#[derive(Clone, Copy)]
enum MobileSliderTarget {
    Vanilla(Opt),
    Touch(TouchOpt),
}

enum MobileRow {
    Header(Text),
    Note(String),
    Toggle {
        caption: Text,
        on: bool,
        active: bool,
        act: Act,
    },
    ToggleWithDelete {
        caption: Text,
        on: bool,
        active: bool,
        toggle_act: Act,
        delete_act: Act,
        can_delete: bool,
    },
    Slider {
        caption: Text,
        value_text: Text,
        value: f32,
        active: bool,
        target: MobileSliderTarget,
    },
    HueSlider {
        caption: Text,
        hue: f32,
        active: bool,
    },
    Segmented {
        caption: Text,
        labels: &'static [&'static str],
        active_index: usize,
        opt: TouchOpt,
    },
    Cycle {
        caption: Text,
        value_text: Text,
        active: bool,
        act: Act,
        swatch: Option<u32>,
    },
    Button {
        label: Text,
        active: bool,
        primary: bool,
        act: Act,
    },
    ActionPair {
        left_label: Text,
        left_act: Act,
        left_primary: bool,
        right_label: Text,
        right_act: Act,
        right_primary: bool,
    },
    CatalogCard(CatalogItem),
    KeyBind {
        caption: Text,
        key_label: Text,
        conflict: bool,
        is_default: bool,
        bind_act: Act,
        reset_act: Act,
    },
    LanguageRow {
        label: Text,
        selected: bool,
        code: String,
    },
}

impl MobileRow {
    fn height(&self) -> f32 {
        match self {
            MobileRow::Header(_) => 18.0_f32,
            MobileRow::Note(_) => 16.0_f32,
            MobileRow::Toggle { .. }
            | MobileRow::ToggleWithDelete { .. }
            | MobileRow::Cycle { .. }
            | MobileRow::KeyBind { .. } => 28.0_f32,
            MobileRow::Slider { .. } => 38.0_f32,
            MobileRow::HueSlider { .. } => 42.0_f32,
            MobileRow::Segmented { .. } => 46.0_f32,
            MobileRow::Button { .. } | MobileRow::ActionPair { .. } => 26.0_f32,
            MobileRow::CatalogCard(_) => 54.0_f32,
            MobileRow::LanguageRow { .. } => 24.0_f32,
        }
    }
}

struct MobileEntry {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    row: MobileRow,
}

struct MobileLayout {
    page: Page,
    header: [f32; 4],
    back_btn: Option<[f32; 4]>,
    close_btn: [f32; 4],
    sidebar: [f32; 4],
    sidebar_content_h: f32,
    content: [f32; 4],
    catalog_tabs: Option<[f32; 4]>,
    catalog_refresh_btn: Option<[f32; 4]>,
    catalog_status_rect: Option<[f32; 4]>,
    search_rect: Option<[f32; 4]>,
    list_top: f32,
    list_bottom: f32,
    content_h: f32,
    scrollbar_x: f32,
    entries: Vec<MobileEntry>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accessibility_sliders_and_toggles_survive_options_round_trip() {
        let mut s = Settings::default();
        for opt in [
            Opt::FovEffects,
            Opt::DarknessPulsing,
            Opt::DamageTilt,
            Opt::PanoramaSpeed,
        ] {
            for position in [0.0, 0.5, 1.0] {
                opt.set_slider(&mut s, position);
                let loaded = Settings::parse(&s.serialize());
                assert_eq!(opt.slider_position(&loaded), Some(position));
                let expected = if matches!(opt, Opt::FovEffects | Opt::DarknessPulsing) {
                    f64::from(position).powi(2)
                } else {
                    f64::from(position)
                };
                assert_eq!(loaded.file.double(opt.file_key().unwrap()), expected);
            }
        }
        for opt in [
            Opt::TextBackground,
            Opt::HideLightningFlashes,
            Opt::HideSplashTexts,
        ] {
            let key = opt.file_key().unwrap();
            let before = s.file.bool(key);
            opt.cycle(&mut s, false, [854, 480]);
            assert_eq!(Settings::parse(&s.serialize()).file.bool(key), !before);
        }
        Opt::TextBackground.cycle(&mut s, false, [854, 480]);
        let chat_only = s.text_background(0.0);
        Opt::TextBackground.cycle(&mut s, false, [854, 480]);
        assert_ne!(s.text_background(0.0), chat_only);
    }

    #[test]
    fn mouse_settings_match_java_26_3_option_order() {
        let mut ui = OptionsUi::default();
        ui.show(Page::Mouse);
        let mut options = Vec::new();
        for row in ui.list_rows(&Settings::default()) {
            if let Row::Pair(a, b) = row {
                options.push(a);
                if let Some(b) = b {
                    options.push(b);
                }
            }
        }
        assert_eq!(
            options,
            vec![
                Opt::Sensitivity,
                Opt::WheelSensitivity,
                Opt::DiscreteScroll,
                Opt::InvertX,
                Opt::InvertY,
                Opt::AllowCursorChanges,
            ]
        );
    }

    #[test]
    fn mouse_settings_round_trip_with_java_defaults() {
        let mut settings = Settings::default();
        assert!(!settings.invert_x);
        assert!(settings.allow_cursor_changes);
        Opt::InvertX.cycle(&mut settings, false, [854, 480]);
        Opt::AllowCursorChanges.cycle(&mut settings, false, [854, 480]);
        let loaded = Settings::parse(&settings.serialize());
        assert!(loaded.invert_x);
        assert!(!loaded.allow_cursor_changes);
        assert!(!loaded.file.bool("allowCursorChanges"));
    }

    #[test]
    fn accessibility_has_all_options_and_disabled_placeholders() {
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Accessibility);
        let (widgets, _, _, _) = ui.layout(&s, 480.0, 1200.0);
        let options: Vec<_> = widgets
            .iter()
            .filter_map(|w| match w.kind {
                WKind::Button {
                    act: Act::Cycle(opt),
                    ..
                }
                | WKind::Slider { opt, .. } => Some(opt),
                _ => None,
            })
            .collect();
        assert_eq!(options, ACCESSIBILITY_OPTIONS);
        for &opt in ACCESSIBILITY_OPTIONS {
            let widget = widgets
                .iter()
                .find(|w| match w.kind {
                    WKind::Button {
                        act: Act::Cycle(o), ..
                    }
                    | WKind::Slider { opt: o, .. } => o == opt,
                    _ => false,
                })
                .expect("every accessibility option has a control");
            if !opt.available() {
                assert!(matches!(widget.kind, WKind::Button { active: false, .. }));
                let before = s.serialize();
                opt.cycle(&mut s, false, [854, 480]);
                opt.set_slider(&mut s, 0.0);
                assert_eq!(s.serialize(), before);
            }
        }
        assert!(widgets.iter().any(|w| matches!(
            w.kind,
            WKind::Button {
                act: Act::Push(Page::Controls),
                active: true,
                ..
            }
        )));
    }

    #[test]
    fn render_distance_slider_round_trips_through_extended_options_range() {
        let mut s = Settings::default();
        for (position, distance) in [(0.0, 2), (0.5, 33), (1.0, 64)] {
            set_slider(Opt::RenderDistance, &mut s, position);
            assert_eq!(s.render_distance, distance);
            let reloaded = Settings::parse(&s.serialize());
            assert_eq!(reloaded.render_distance, distance);
            assert_eq!(
                Opt::RenderDistance.slider_position(&reloaded),
                Some(position)
            );
        }
        let mut file = crate::options_file::OptionsFile::default();
        file.set_text("renderDistance", "64").unwrap();
        assert!(file.set_text("renderDistance", "65").is_err());
        assert!(file.set_text("renderDistance", "1").is_err());
        assert_eq!(file.int("renderDistance"), 64);
    }
    fn atlas() -> HudAtlas {
        HudAtlas::build(std::path::Path::new("/nonexistent/horizon-test-assets")).unwrap()
    }

    #[test]
    fn resource_reload_error_blocks_options_until_dismissed() {
        use winit::keyboard::KeyCode;
        let atlas = atlas();
        let mut settings = Settings::default();
        let mut ui = OptionsUi {
            resource_error: Some("broken pack".into()),
            ..Default::default()
        };
        let stack = ui.stack.clone();
        assert!(
            ui.click(
                &mut settings,
                &atlas,
                10.0,
                10.0,
                (480.0, 270.0),
                [960, 540],
                false,
                false
            )
            .is_empty()
        );
        assert!(ui.resource_error.is_some());
        assert!(
            ui.key(&mut settings, &atlas, KeyCode::KeyW, None)
                .is_empty()
        );
        assert!(ui.resource_error.is_some());
        ui.key(&mut settings, &atlas, KeyCode::Escape, None);
        assert!(ui.resource_error.is_none());
        assert_eq!(ui.stack, stack);
        ui.resource_error = Some("broken pack".into());
        assert_eq!(
            ui.click(
                &mut settings,
                &atlas,
                240.0,
                250.0,
                (480.0, 270.0),
                [960, 540],
                false,
                false
            ),
            vec![Event::ButtonClick]
        );
        assert!(ui.resource_error.is_none());
    }

    #[test]
    fn classic_mods_page_toggles_mods_and_keeps_dev_and_invalid_entries_inactive() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        let size = (480.0, 240.0);
        assert!(ui.layout(&s, size.0, size.1).0.iter().any(|w| {
            matches!(
                w.kind,
                WKind::Button {
                    active: true,
                    act: Act::Push(Page::Mods),
                    ..
                }
            )
        }));
        ui.show(Page::Mods);
        let empty = ui.layout(&s, size.0, size.1).0;
        assert!(empty.iter().any(|w| {
            matches!(&w.kind, WKind::Text { text, .. } if text.plain().contains(".hmod"))
        }));
        let open_folder = empty
            .iter()
            .find(|w| {
                matches!(
                    &w.kind,
                    WKind::Button {
                        act: Act::OpenModFolder,
                        ..
                    }
                )
            })
            .expect("Mods page has an Open Mod Folder button");
        assert_eq!(
            ui.click(
                &mut s,
                &atlas,
                open_folder.x + 1.0,
                open_folder.y + 1.0,
                size,
                [480, 240],
                false,
                false,
            ),
            vec![Event::ButtonClick, Event::OpenModFolder]
        );
        for (id, dev) in [("normal", false), ("dev", true), ("", false)] {
            s.mods.installed.push(crate::mod_list::Installed {
                id: id.into(),
                file: if id.is_empty() {
                    "broken.hmod".into()
                } else {
                    format!("{id}.hmod")
                },
                title: id.into(),
                description: "May show HUD panels.".into(),
                problem: id.is_empty().then(|| "Invalid package".into()),
                dev,
                has_settings: false,
            });
        }
        let (widgets, ..) = ui.layout(&s, size.0, size.1);
        let rows: Vec<_> = widgets
            .iter()
            .filter(|w| {
                matches!(
                    w.kind,
                    WKind::Button {
                        act: Act::ToggleMod(_),
                        ..
                    }
                )
            })
            .collect();
        assert_eq!(rows.len(), 3);
        for (i, row) in rows.iter().enumerate() {
            let events = ui.click(
                &mut s,
                &atlas,
                row.x + 1.0,
                row.y + 1.0,
                size,
                [480, 240],
                false,
                false,
            );
            if i == 0 {
                assert!(events.contains(&Event::Changed));
                assert!(events.contains(&Event::ButtonClick));
            } else {
                assert!(events.is_empty());
            }
        }
        assert!(s.mods.is_on(0));
        assert!(s.mods.is_on(1));
        assert!(!s.mods.is_on(2));
        assert_eq!(s.mods.serialize(), "mod.normal:true\n");
        let row = rows[0];
        ui.click(
            &mut s,
            &atlas,
            row.x + 1.0,
            row.y + 1.0,
            size,
            [480, 240],
            false,
            false,
        );
        assert!(!s.mods.is_on(0));
        assert!(!ui.back(&mut s).contains(&Event::Close));
        assert_eq!(ui.page(), Page::Main);
    }

    #[test]
    fn option_tooltip_keys_follow_value_dependent_descriptions() {
        let mut s = Settings::default();
        assert_eq!(
            Opt::InactivityFps.tooltip_key(&s),
            "options.inactivityFpsLimit.afk.tooltip"
        );
        s.inactivity_fps_limit = "minimized".into();
        assert_eq!(
            Opt::InactivityFps.tooltip_key(&s),
            "options.inactivityFpsLimit.minimized.tooltip"
        );
        for (value, name) in ["none", "byPlayer", "nearby"].iter().enumerate() {
            s.prioritize_chunk_updates = value as u8;
            assert_eq!(
                Opt::ChunkBuilder.tooltip_key(&s),
                format!("options.prioritizeChunkUpdates.{name}.tooltip")
            );
        }
        assert_eq!(
            Opt::MenuBlur.tooltip_key(&s),
            "options.accessibility.menu_background_blurriness.tooltip"
        );
    }

    #[test]
    #[ignore = "requires prepared language data in HORIZON_TEST_RESOURCES; run alone"]
    fn classic_hover_draws_the_selected_options_wrapped_tooltip() {
        let root = std::path::PathBuf::from(
            std::env::var_os("HORIZON_TEST_RESOURCES").expect("HORIZON_TEST_RESOURCES"),
        );
        lang::set(lang::Language::load(&[&root], "en_us"));
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Video);
        for mode in ["afk", "minimized"] {
            s.inactivity_fps_limit = mode.into();
            let (widgets, _, _, _) = ui.layout(&s, 480.0, 480.0);
            let option = widgets
                .iter()
                .find(|w| {
                    matches!(
                        w.kind,
                        WKind::Button {
                            act: Act::Cycle(Opt::InactivityFps),
                            ..
                        }
                    )
                })
                .unwrap();
            let cursor = (option.x + 1.0, option.y + 1.0);
            let mut actual = HudBatch::new([480, 480]);
            ui.draw(&s, &mut actual, &atlas, cursor);
            let key = format!("options.inactivityFpsLimit.{mode}.tooltip");
            assert!(lang::has(&key));
            let mut expected = HudBatch::new([480, 480]);
            ui::tooltip(
                &mut expected,
                &atlas,
                &atlas.font.split(&tr(&key), 170.0),
                cursor,
            );
            assert!(!expected.vertices.is_empty());
            let tail = &actual.vertices[actual.vertices.len() - expected.vertices.len()..];
            assert_eq!(
                bytemuck::cast_slice::<_, u8>(tail),
                bytemuck::cast_slice::<_, u8>(&expected.vertices)
            );
        }
    }

    #[test]
    fn classic_video_search_keeps_only_headings_with_matching_options() {
        let mut ui = OptionsUi::default();
        ui.show(Page::Video);
        let settings = Settings::default();
        let headers = |rows: Vec<Row>| {
            rows.into_iter()
                .filter_map(|row| match row {
                    Row::Header(key) => Some(key),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let all_headers = vec![
            "options.video.display.header",
            "options.video.quality.header",
            "options.video.preferences.header",
        ];
        assert_eq!(headers(ui.list_rows(&settings)), all_headers);
        for (opt, header) in [
            (Opt::Fullscreen, all_headers[0]),
            (Opt::RenderDistance, all_headers[1]),
            (Opt::Preset, all_headers[1]),
            (Opt::Autosave, all_headers[2]),
        ] {
            ui.settings_search
                .set_value(&lang::get(opt.caption()).to_uppercase());
            let rows = ui.list_rows(&settings);
            assert_eq!(headers(ui.list_rows(&settings)), vec![header]);
            assert!(rows.iter().any(|row| match row {
                Row::Big(found) => *found == opt,
                Row::Pair(a, b) => *a == opt || *b == Some(opt),
                _ => false,
            }));
            assert!(rows.iter().any(|row| matches!(row, Row::Buttons(..))));
        }
        ui.settings_search.set_value("no matching video setting");
        let rows = ui.list_rows(&settings);
        assert!(headers(ui.list_rows(&settings)).is_empty());
        assert!(rows.iter().all(|row| matches!(row, Row::Buttons(..))));
        ui.settings_search.set_value("");
        assert_eq!(headers(ui.list_rows(&settings)), all_headers);
    }

    #[test]
    fn classic_search_emits_each_matching_heading_once_in_section_order() {
        let mut ui = OptionsUi::default();
        ui.settings_search
            .set_value(&lang::get(Opt::Fullscreen.caption()));
        let rows = ui.filter_option_rows(vec![
            Row::Header("empty"),
            Row::Header("display"),
            Row::Pair(Opt::Fullscreen, Some(Opt::Fullscreen)),
            Row::Big(Opt::Fullscreen),
            Row::Header("quality"),
            Row::Big(Opt::Fullscreen),
            Row::Header("trailing empty"),
        ]);
        assert!(matches!(
            rows.as_slice(),
            [
                Row::Header("display"),
                Row::Pair(Opt::Fullscreen, Some(Opt::Fullscreen)),
                Row::Big(Opt::Fullscreen),
                Row::Header("quality"),
                Row::Big(Opt::Fullscreen),
            ]
        ));
    }

    #[test]
    fn classic_video_gui_scale_cycles_on_press_without_dragging() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Video);
        let size = (480.0, 480.0);
        let (widgets, _, _, _) = ui.layout(&s, size.0, size.1);
        let button = widgets
            .iter()
            .find(|wd| {
                matches!(
                    wd.kind,
                    WKind::Button {
                        active: true,
                        act: Act::Cycle(Opt::GuiScale),
                        ..
                    }
                )
            })
            .expect("GUI Scale must be a cycle button in classic Video Settings");
        let (x, y) = (button.x + 1.0, button.y + 1.0);
        assert!(Opt::GuiScale.slider_position(&s).is_none());
        assert!(
            ui.click(&mut s, &atlas, x, y, size, [854, 480], false, true)
                .is_empty()
        );
        assert_eq!(s.gui_scale, 0);
        for expected in [1, 2, 0] {
            assert_eq!(
                ui.click(&mut s, &atlas, x, y, size, [854, 480], false, false),
                vec![Event::ButtonClick, Event::Changed]
            );
            assert_eq!(s.gui_scale, expected);
            assert!(
                ui.click(&mut s, &atlas, x + 100.0, y, size, [854, 480], true, false)
                    .is_empty()
            );
            assert_eq!(s.gui_scale, expected);
            assert!(ui.release().is_empty());
        }
    }

    #[test]
    fn extras_from_horizon_settings_edit_shared_settings_and_return() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        let size = (480.0, 480.0);
        let click = |ui: &mut OptionsUi, s: &mut Settings, act: Act| {
            let (widgets, _, _, _) = ui.layout(s, size.0, size.1);
            let widget = widgets
                .iter()
                .find(
                    |w| matches!(&w.kind, WKind::Button { act: a, active: true, .. } if *a == act),
                )
                .unwrap();
            ui.click(
                s,
                &atlas,
                widget.x + 1.0,
                widget.y + 1.0,
                size,
                [960, 960],
                false,
                false,
            )
        };
        for page in [Page::Horizon, Page::Extras] {
            assert_eq!(
                click(&mut ui, &mut s, Act::Push(page)),
                vec![Event::ButtonClick]
            );
            assert_eq!(ui.page(), page);
        }
        let (widgets, _, _, _) = ui.layout(&s, size.0, size.1);
        assert_eq!(
            widgets
                .iter()
                .filter(|w| matches!(
                    w.kind,
                    WKind::Button {
                        act: Act::Extra(_),
                        ..
                    }
                ))
                .count(),
            crate::extras::rows().iter().filter(|r| r.is_ok()).count()
        );
        assert_eq!(
            click(&mut ui, &mut s, Act::Extra(crate::extras::Item::Sort)),
            vec![Event::ButtonClick, Event::Changed]
        );
        assert!(s.extras.sort);
        assert_eq!(
            click(&mut ui, &mut s, Act::Extra(crate::extras::Item::SortKey)),
            vec![Event::ButtonClick]
        );
        assert_eq!(ui.selected_key, Some(crate::extras::SORT_KEY));
        assert_eq!(
            ui.key(&mut s, &atlas, winit::keyboard::KeyCode::KeyC, None),
            vec![Event::Changed]
        );
        assert_eq!(s.extras.sort_key, "key.keyboard.c");
        assert_eq!(
            crate::extras::Extras::parse(&s.extras.serialize()),
            s.extras
        );
        // In a window too short for the page, the wheel scrolls to its end.
        let short = (480.0, 180.0);
        ui.scroll(&s, short, -1000.0);
        let (_, top, bottom, content) = ui.layout(&s, short.0, short.1);
        assert!(content > bottom - top);
        assert_eq!(ui.scroll, content - (bottom - top));
        assert_eq!(
            ui.key(&mut s, &atlas, winit::keyboard::KeyCode::Escape, None),
            vec![Event::Changed]
        );
        assert_eq!(ui.page(), Page::Horizon);
    }

    #[test]
    fn classic_graphics_presets_set_the_distances() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Video);
        let size = (480.0, 480.0);
        let (widgets, _, _, _) = ui.layout(&s, size.0, size.1);
        let preset = widgets
            .iter()
            .find(|wd| {
                matches!(
                    wd.kind,
                    WKind::Slider {
                        opt: Opt::Preset,
                        ..
                    }
                )
            })
            .expect("the Graphics preset slider is in classic Video Settings");
        // Dragging the slider across its range (GraphicsPreset.apply on each change).
        let y = preset.y + 1.0;
        let mut seen = Vec::new();
        ui.click(
            &mut s,
            &atlas,
            preset.x + 1.0,
            y,
            size,
            [854, 480],
            false,
            false,
        );
        for step in 0..=20 {
            let x = preset.x + preset.w * step as f32 / 20.0;
            ui.click(&mut s, &atlas, x, y, size, [854, 480], true, false);
            seen.push((
                s.graphics_preset.clone(),
                s.render_distance,
                s.simulation_distance,
                s.cloud_range,
            ));
        }
        ui.release();
        for expected in [
            ("fast", 8, 6, 32),
            ("fancy", 16, 12, 64),
            ("fabulous", 32, 12, 128),
        ] {
            assert!(
                seen.iter()
                    .any(|(p, r, d, c)| (p.as_str(), *r, *d, *c) == expected),
                "{expected:?} in {seen:?}"
            );
        }
    }

    #[test]
    fn gui_scale_cycle_handles_reverse_and_out_of_range_saved_values() {
        for (framebuffer, force_unicode, max) in [
            ([854, 480], false, 2),
            ([1920, 1080], false, 4),
            ([1280, 720], true, 4),
            ([3840, 2160], false, 9),
            ([320, 240], false, 1),
        ] {
            let mut s = Settings {
                force_unicode,
                ..Settings::default()
            };
            for expected in (0..=max).rev() {
                Opt::GuiScale.cycle(&mut s, true, framebuffer);
                assert_eq!(s.gui_scale, expected);
            }
            for expected in (1..=max).chain([0]) {
                Opt::GuiScale.cycle(&mut s, false, framebuffer);
                assert_eq!(s.gui_scale, expected);
            }
            s.gui_scale = u32::MAX;
            Opt::GuiScale.cycle(&mut s, false, framebuffer);
            assert_eq!(s.gui_scale, 0);
            s.gui_scale = u32::MAX;
            Opt::GuiScale.cycle(&mut s, true, framebuffer);
            assert_eq!(s.gui_scale, max - 1);
        }
        let mut s = Settings {
            gui_scale: 4,
            ..Settings::default()
        };
        // A resized window supplies a new maximum on the next interaction.
        Opt::GuiScale.cycle(&mut s, true, [854, 480]);
        assert_eq!(s.gui_scale, 1);
    }

    #[test]
    fn classic_buttons_sound_but_disabled_and_nonprimary_clicks_are_silent() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Mouse);
        let size = (480.0, 320.0);
        let (widgets, _, _, _) = ui.layout(&s, size.0, size.1);
        let button = widgets
            .iter()
            .find(|wd| {
                matches!(
                    wd.kind,
                    WKind::Button {
                        active: true,
                        act: Act::Cycle(_),
                        ..
                    }
                )
            })
            .unwrap();
        let (x, y) = (button.x + 1.0, button.y + 1.0);
        assert!(
            ui.click(&mut s, &atlas, x, y, size, [854, 480], false, true)
                .is_empty()
        );
        assert_eq!(
            ui.click(&mut s, &atlas, x, y, size, [854, 480], false, false),
            vec![Event::ButtonClick, Event::Changed]
        );
        assert!(ui.release().is_empty());
        assert!(
            ui.click(&mut s, &atlas, 0.0, 0.0, size, [854, 480], false, false)
                .is_empty()
        );
        ui.show(Page::KeyBinds);
        let (widgets, _, _, _) = ui.layout(&s, size.0, size.1);
        let disabled = widgets
            .iter()
            .find(|wd| matches!(wd.kind, WKind::Button { active: false, .. }))
            .unwrap();
        assert!(
            ui.click(
                &mut s,
                &atlas,
                disabled.x + 1.0,
                disabled.y + 1.0,
                size,
                [854, 480],
                false,
                false
            )
            .is_empty()
        );
    }

    #[test]
    fn classic_sliders_sound_once_on_release_including_unchanged_values() {
        let atlas = atlas();
        let size = (480.0, 320.0);
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Sound);
        let (widgets, _, _, _) = ui.layout(&s, size.0, size.1);
        let slider = widgets
            .iter()
            .find(|wd| {
                matches!(
                    wd.kind,
                    WKind::Slider {
                        opt: Opt::Volume(0),
                        ..
                    }
                )
            })
            .unwrap();
        let (x, y) = (slider.x + slider.w - 1.0, slider.y + 1.0);
        assert_eq!(
            ui.click(&mut s, &atlas, x, y, size, [854, 480], false, false),
            vec![Event::Changed]
        );
        assert_eq!(s.master_volume, 1.0);
        assert_eq!(ui.release(), vec![Event::ButtonClick]);
        assert!(ui.release().is_empty());
        assert_eq!(
            ui.click(&mut s, &atlas, x, y, size, [854, 480], false, false),
            vec![Event::Changed]
        );
        for cx in [-100.0, 250.0, 1000.0] {
            assert_eq!(
                ui.click(&mut s, &atlas, cx, -100.0, size, [854, 480], true, false),
                vec![Event::Changed]
            );
        }
        assert_eq!(ui.release(), vec![Event::ButtonClick]);
        assert!(
            ui.click(&mut s, &atlas, x, y, size, [854, 480], true, false)
                .is_empty()
        );
    }

    #[test]
    fn classic_sliders_follow_the_pointer_and_snap_on_release() {
        let atlas = atlas();
        let size = (480.0, 320.0);
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Sound);
        let (widgets, _, _, _) = ui.layout(&s, size.0, size.1);
        let slider = widgets
            .iter()
            .find(|wd| {
                matches!(
                    wd.kind,
                    WKind::Slider {
                        opt: Opt::Volume(0),
                        ..
                    }
                )
            })
            .unwrap();
        let (x, y) = (slider.x + 4.0 + (slider.w - 8.0) * 0.3, slider.y + 1.0);
        ui.click(&mut s, &atlas, x, y, size, [854, 480], false, false);
        let raw = ui::slider_value(slider.x, slider.w, x);
        // Held: the handle stays under the pointer whatever the stepped value.
        assert_eq!(ui.slider_shown(Opt::Volume(0), 0.25), raw);
        assert_eq!(ui.slider_shown(Opt::Volume(1), 0.25), 0.25);
        ui.click(
            &mut s,
            &atlas,
            x + 10.0,
            -50.0,
            size,
            [854, 480],
            true,
            false,
        );
        let raw = ui::slider_value(slider.x, slider.w, x + 10.0);
        assert_eq!(ui.slider_shown(Opt::Volume(0), 0.25), raw);
        ui.release();
        assert_eq!(ui.slider_shown(Opt::Volume(0), 0.25), 0.25);
        // Render distance applies late (applyValueImmediately = false) and
        // keeps its position until then, even once released.
        ui.slider_value = Some((Opt::RenderDistance, 0.51, Instant::now()));
        assert_eq!(ui.slider_shown(Opt::RenderDistance, 0.5), 0.51);
        ui.slider_value = Some((
            Opt::RenderDistance,
            0.51,
            Instant::now() - std::time::Duration::from_millis(600),
        ));
        assert_eq!(ui.slider_shown(Opt::RenderDistance, 0.5), 0.5);
    }

    #[test]
    fn classic_language_rows_and_text_fields_are_silent() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi {
            languages: languages(),
            ..Default::default()
        };
        ui.show(Page::Language);
        let size = (480.0, 320.0);
        let (widgets, top, bottom, _) = ui.layout(&s, size.0, size.1);
        let row = widgets
            .iter()
            .find(|wd| {
                matches!(wd.kind, WKind::LanguageRow { .. }) && wd.y >= top && wd.y + wd.h <= bottom
            })
            .unwrap();
        assert!(
            ui.click(
                &mut s,
                &atlas,
                row.x + 1.0,
                row.y + 1.0,
                size,
                [854, 480],
                false,
                false
            )
            .is_empty()
        );
        assert!(ui.release().is_empty());
        let search = ui.language_search.clone();
        assert!(
            ui.click(
                &mut s,
                &atlas,
                search.x + 1.0,
                search.y + 1.0,
                size,
                [854, 480],
                false,
                false
            )
            .is_empty()
        );
    }

    #[test]
    fn language_search_hint_does_not_overlap_the_focused_caret() {
        let atlas = atlas();
        let settings = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Language);
        let draw_hint = |ui: &mut OptionsUi| {
            let mut batch = HudBatch::new([960, 640]);
            ui.draw(&settings, &mut batch, &atlas, (-1.0, -1.0));
            let search = &ui.language_search;
            batch.vertices.iter().any(|v| {
                v.color == rgba(170, 170, 170, 255)
                    && v.pos[0] >= search.text_x()
                    && v.pos[0] < search.x + search.width
                    && v.pos[1] >= search.text_y()
                    && v.pos[1] < search.y + search.height
            })
        };
        ui.language_search.focused = false;
        assert!(draw_hint(&mut ui));
        ui.language_search.focused = true;
        assert!(!draw_hint(&mut ui));
        ui.language_search.focused = false;
        ui.language_search.set_value("english");
        assert!(!draw_hint(&mut ui));
        ui.language_search.set_value("");
        assert!(draw_hint(&mut ui));
    }

    fn languages() -> Vec<LanguageInfo> {
        (0..30)
            .map(|i| LanguageInfo {
                code: format!("language_{i}"),
                name: format!("Language {i}"),
                region: String::new(),
                bidirectional: false,
            })
            .collect()
    }

    #[test]
    fn classic_scroll_stops_at_both_limits_before_layout() {
        let s = Settings::default();
        let size = (480.0, 120.0);
        for page in [Page::KeyBinds, Page::Chat, Page::Sound, Page::Language] {
            let mut ui = OptionsUi {
                languages: languages(),
                ..Default::default()
            };
            ui.show(page);
            let (_, top, bottom, content) = ui.layout(&s, size.0, size.1);
            let max = content - (bottom - top);
            assert!(max > 4.5, "{page:?}");
            for _ in 0..3 {
                ui.scroll_at(&s, size, (240.0, 60.0), 1000.0);
                assert_eq!(ui.scroll, 0.0, "{page:?}");
            }
            for _ in 0..3 {
                ui.scroll_at(&s, size, (240.0, 60.0), -1000.0);
                assert_eq!(ui.scroll, max, "{page:?}");
            }
            ui.scroll_at(&s, size, (240.0, 60.0), 0.25);
            assert_eq!(ui.scroll, max - 4.5, "{page:?}");
            ui.scroll_at(&s, size, (240.0, 60.0), 1000.0);
            ui.scroll_at(&s, size, (240.0, 60.0), -0.25);
            assert_eq!(ui.scroll, 4.5, "{page:?}");
        }
    }

    #[test]
    fn partially_visible_keybind_rows_are_clipped_and_clickable() {
        let mut atlas = atlas();
        let button = crate::hud::Rect {
            u0: 0.25,
            v0: 0.25,
            u1: 0.5,
            v1: 0.5,
            w: 20,
            h: 20,
        };
        for name in ["button", "button_disabled", "button_highlighted"] {
            atlas
                .sprites
                .insert(format!("gui/sprites/widget/{name}"), button);
        }
        for above in [true, false] {
            let mut s = Settings::default();
            let mut ui = OptionsUi::default();
            ui.show(Page::KeyBinds);
            let mut batch = HudBatch::new([480, 240]);
            let size = (batch.width, batch.height);
            let (widgets, top, bottom, _) = ui.layout(&s, size.0, size.1);
            let row = widgets
                .iter()
                .filter(|w| {
                    matches!(
                        w.kind,
                        WKind::Button {
                            act: Act::Key(_),
                            ..
                        }
                    )
                })
                .nth(10)
                .unwrap();
            let WKind::Button {
                act: Act::Key(key), ..
            } = row.kind
            else {
                unreachable!()
            };
            let row_y = if above { top - 5.0 } else { bottom - 16.0 };
            ui.scroll = row.y - row_y;
            let (x, width, height) = (row.x, row.w, row.h);
            ui.draw(&s, &mut batch, &atlas, (-1.0, -1.0));
            let vertices: Vec<_> = batch
                .vertices
                .iter()
                .filter(|v| {
                    (0.25..=0.5).contains(&v.uv[0])
                        && (0.25..=0.5).contains(&v.uv[1])
                        && v.pos[0] >= x
                        && v.pos[0] <= x + width
                        && v.pos[1] >= row_y
                        && v.pos[1] <= row_y + height
                })
                .collect();
            assert!(!vertices.is_empty());
            let lo = vertices
                .iter()
                .map(|v| v.pos[1])
                .fold(f32::INFINITY, f32::min);
            let hi = vertices
                .iter()
                .map(|v| v.pos[1])
                .fold(f32::NEG_INFINITY, f32::max);
            assert_eq!(lo, row_y.max(top));
            assert_eq!(hi, (row_y + height).min(bottom));
            let hidden_y = if above {
                row_y + 1.0
            } else {
                row_y + height - 1.0
            };
            assert!(
                ui.click(
                    &mut s,
                    &atlas,
                    x + 1.0,
                    hidden_y,
                    size,
                    [480, 240],
                    false,
                    false
                )
                .is_empty()
            );
            assert_eq!(ui.selected_key, None);
            assert_eq!(
                ui.click(
                    &mut s,
                    &atlas,
                    x + 1.0,
                    (lo + hi) / 2.0,
                    size,
                    [480, 240],
                    false,
                    false
                ),
                vec![Event::ButtonClick]
            );
            assert_eq!(ui.selected_key, Some(key));
        }
    }

    #[test]
    fn classic_scrollbar_drag_is_bounded_silent_and_stops_on_release() {
        let atlas = atlas();
        let size = (480.0, 160.0);
        for page in [Page::KeyBinds, Page::PadBinds, Page::Language, Page::Chat] {
            let mut s = Settings::default();
            let mut ui = OptionsUi {
                languages: languages(),
                ..Default::default()
            };
            ui.show(page);
            let (_, top, bottom, content) = ui.layout(&s, size.0, size.1);
            let max = content - (bottom - top);
            assert!(max > 0.0, "{page:?}");
            let x = ui.scrollbar_x(size.0) + 2.0;
            let (_, thumb) = ui::scrollbar_thumb(top, bottom, content, ui.scroll).unwrap();
            let y = top + thumb / 2.0;
            assert!(
                ui.click(&mut s, &atlas, x, y, size, [960, 480], false, true)
                    .is_empty()
            );
            assert_eq!(ui.scrollbar_drag_y, None);
            assert!(
                ui.click(&mut s, &atlas, x, y, size, [960, 480], false, false)
                    .is_empty()
            );
            assert_eq!(ui.scrollbar_drag_y, Some(y));
            let delta = 5.0;
            assert!(
                ui.click(
                    &mut s,
                    &atlas,
                    x - 100.0,
                    y + delta,
                    size,
                    [960, 480],
                    true,
                    false
                )
                .is_empty()
            );
            assert!((ui.scroll - delta * max / (bottom - top - thumb)).abs() < 0.001);
            for (y, expected) in [(bottom + 100.0, max), (top - 100.0, 0.0)] {
                assert!(
                    ui.click(&mut s, &atlas, x, y, size, [960, 480], true, false)
                        .is_empty()
                );
                assert!((ui.scroll - expected).abs() < 0.001, "{page:?}");
            }
            assert!(ui.release().is_empty());
            assert_eq!(ui.scrollbar_drag_y, None);
            assert!(
                ui.click(
                    &mut s,
                    &atlas,
                    x,
                    bottom + 100.0,
                    size,
                    [960, 480],
                    true,
                    false
                )
                .is_empty()
            );
            assert_eq!(ui.scroll, 0.0);
            assert_eq!(s.keys, Settings::default().keys);
            ui.click(&mut s, &atlas, x, top + 1.0, size, [960, 480], false, false);
            assert!(ui.scrollbar_drag_y.is_some());
            ui.show(Page::Mouse);
            assert_eq!(ui.scrollbar_drag_y, None);
        }
    }

    #[test]
    fn extras_and_vanilla_bindings_accept_mouse_buttons() {
        use crate::extras::{Extras, SORT_KEY};
        use winit::event::MouseButton;
        for button in [
            MouseButton::Left,
            MouseButton::Right,
            MouseButton::Middle,
            MouseButton::Back,
            MouseButton::Forward,
        ] {
            for name in [SORT_KEY, "key.jump"] {
                let mut ui = OptionsUi::default();
                let mut s = Settings::default();
                ui.selected_key = Some(name);
                assert_eq!(ui.bind_mouse(&mut s, button), vec![Event::Changed]);
                assert_eq!(ui.selected_key, None);
                let value = keybinds::mouse_name(button);
                match name {
                    SORT_KEY => assert_eq!(s.extras.sort_key, value),
                    _ => assert_eq!(s.keys.get(name), value),
                }
                assert_eq!(Extras::parse(&s.extras.serialize()), s.extras);
                if name != "key.jump" {
                    assert_eq!(s.keys, Settings::default().keys);
                }
                assert!(ui.bind_mouse(&mut s, button).is_empty());
            }
        }
    }

    #[test]
    fn horizon_extra_mouse_binding_consumes_the_click() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::Extras);
        for (right, expected) in [(false, "key.mouse.left"), (true, "key.mouse.right")] {
            ui.selected_key = Some(crate::extras::SORT_KEY);
            assert_eq!(
                ui.click(
                    &mut s,
                    &atlas,
                    2.0,
                    2.0,
                    (480.0, 240.0),
                    [960, 480],
                    false,
                    right
                ),
                vec![Event::Changed]
            );
            assert_eq!(s.extras.sort_key, expected);
            assert_eq!(ui.selected_key, None);
            assert_eq!(ui.page(), Page::Extras);
        }
    }

    #[test]
    fn key_rebinding_takes_precedence_over_scrollbar_dragging() {
        let atlas = atlas();
        let mut s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::KeyBinds);
        ui.selected_key = Some("key.jump");
        let x = ui.scrollbar_x(480.0) + 2.0;
        assert_eq!(
            ui.click(
                &mut s,
                &atlas,
                x,
                50.0,
                (480.0, 240.0),
                [960, 480],
                false,
                false
            ),
            vec![Event::Changed]
        );
        assert_eq!(s.keys.get("key.jump"), "key.mouse.left");
        assert_eq!(ui.scrollbar_drag_y, None);
        assert!(ui.release().is_empty());
    }

    #[test]
    fn classic_pages_without_overflow_do_not_scroll() {
        let s = Settings::default();
        for page in [Page::Main, Page::Font, Page::Mouse] {
            let mut ui = OptionsUi::default();
            ui.show(page);
            for amount in [-1000.0, 1000.0, -0.25] {
                ui.scroll(&s, (480.0, 720.0), amount);
                assert_eq!(ui.scroll, 0.0, "{page:?}");
            }
        }
    }

    #[test]
    fn classic_resize_positions_rows_at_the_clamped_offset() {
        let s = Settings::default();
        let mut ui = OptionsUi::default();
        ui.show(Page::KeyBinds);
        ui.scroll(&s, (480.0, 120.0), -1000.0);
        assert!(ui.scroll > 0.0);
        let (widgets, _, _, _) = ui.layout(&s, 480.0, 4000.0);
        assert_eq!(ui.scroll, 0.0);
        let (expected, _, _, _) = ui.layout(&s, 480.0, 4000.0);
        assert_eq!(
            widgets.iter().map(|w| w.y).collect::<Vec<_>>(),
            expected.iter().map(|w| w.y).collect::<Vec<_>>()
        );
    }

    #[test]
    fn language_centering_and_filtering_use_bounded_row_positions() {
        let s = Settings {
            language: "language_29".into(),
            ..Default::default()
        };
        let mut ui = OptionsUi {
            languages: languages(),
            ..Default::default()
        };
        ui.show(Page::Language);
        let (widgets, top, bottom, content) = ui.layout(&s, 480.0, 240.0);
        assert_eq!(ui.scroll, content - (bottom - top));
        let (expected, _, _, _) = ui.layout(&s, 480.0, 240.0);
        assert_eq!(
            widgets.iter().map(|w| w.y).collect::<Vec<_>>(),
            expected.iter().map(|w| w.y).collect::<Vec<_>>()
        );
        ui.language_search.set_value("language_29");
        let (widgets, top, _, _) = ui.layout(&s, 480.0, 240.0);
        assert_eq!(ui.scroll, 0.0);
        assert_eq!(widgets.iter().find(|w| w.list).unwrap().y, top + 2.0);
    }

    #[test]
    fn title_shortcuts_initialize_pages_and_return_directly_to_the_title() {
        let mut ui = OptionsUi::default();
        let mut s = Settings::default();
        for page in [Page::Accessibility, Page::Language] {
            ui.language_choice = Some("de_de".into());
            ui.language_search.set_value("old query");
            ui.open_at(false, page);
            assert_eq!(ui.page(), page);
            assert!(!ui.in_world);
            if page == Page::Language {
                assert_eq!(ui.language_choice, None);
                assert!(ui.language_search.value.is_empty());
                assert!(ui.center_language);
            }
            assert!(ui.back(&mut s).contains(&Event::Close));
            assert_eq!(s.language, "en_us");
            ui.open(false);
            ui.show(page);
            assert!(!ui.back(&mut s).contains(&Event::Close));
            assert_eq!(ui.page(), Page::Main);
        }
        ui.open_at(false, Page::Language);
        ui.language_choice = Some("de_de".into());
        let events = ui.back(&mut s);
        assert!(events.contains(&Event::Language("de_de".into())));
        assert!(events.contains(&Event::Close));
        assert_eq!(s.language, "de_de");
    }

    #[test]
    fn horizon_settings_hang_off_options_and_reach_every_horizon_page() {
        let s = Settings::default();
        let mut ui = OptionsUi::default();
        let pushes = |ui: &mut OptionsUi| -> Vec<Page> {
            let (widgets, _, _, _) = ui.layout(&s, 427.0, 240.0);
            widgets
                .iter()
                .filter_map(|w| match &w.kind {
                    WKind::Button {
                        act: Act::Push(page),
                        active: true,
                        ..
                    } => Some(*page),
                    _ => None,
                })
                .collect()
        };
        // Vanilla's Options buttons, Horizon's two in the Telemetry and Credits slots, then
        // Credits & Attribution (WinScreen's credits).
        let main = pushes(&mut ui);
        assert_eq!(
            &main[main.len() - 4..],
            [Page::Mods, Page::ShaderPacks, Page::Horizon, Page::Credits]
        );
        ui.push(Page::Horizon);
        assert_eq!(
            pushes(&mut ui),
            [
                Page::Graphics,
                Page::GraphicsAdvanced,
                Page::Controller,
                Page::Extras,
                Page::Agent,
            ]
        );
        // No AI hides the AI Agent page.
        let mut no_ai = Settings::default();
        no_ai.extras.no_ai = true;
        let (widgets, _, _, _) = ui.layout(&no_ai, 427.0, 240.0);
        assert!(!widgets.iter().any(|w| matches!(
            &w.kind,
            WKind::Button {
                act: Act::Push(Page::Agent),
                ..
            }
        )));
        // The AI Agent page: the switch, Copy and the status the game sets.
        ui.push(Page::Agent);
        ui.agent_status = vec!["Waiting for an agent.".into()];
        let (widgets, _, _, _) = ui.layout(&s, 427.0, 240.0);
        let acts: Vec<&Act> = widgets
            .iter()
            .filter_map(|w| match &w.kind {
                WKind::Button { act, .. } => Some(act),
                _ => None,
            })
            .collect();
        assert!(acts.contains(&&Act::Extra(crate::extras::Item::AgentControl)));
        assert!(acts.contains(&&Act::CopyAgentDetails));
        // Vanilla's own pages keep the Horizon pages they had.
        ui.stack = vec![Page::Main, Page::Video];
        let video = pushes(&mut ui);
        for page in [Page::Graphics, Page::GraphicsAdvanced] {
            assert!(video.contains(&page), "{page:?}");
        }
        ui.stack = vec![Page::Main, Page::Controls];
        assert!(pushes(&mut ui).contains(&Page::Controller));
        assert!(pushes(&mut ui).contains(&Page::Touch));
    }

    #[test]
    fn touch_tab_wires_all_settings_and_syncs_ui_profile_and_accent() {
        let mut s = Settings::default();
        assert_eq!(TouchOpt::ALL.len(), 13);

        // Scheme cycles through all 3 modes.
        TouchOpt::Scheme.set_choice(&mut s, 0);
        assert_eq!(s.touch_scheme, 0);
        assert_eq!(TouchOpt::Scheme.value_string(&s), "Joystick + Aim");
        TouchOpt::Scheme.cycle(&mut s, false);
        assert_eq!(s.touch_scheme, 1);
        assert_eq!(TouchOpt::Scheme.value_string(&s), "Joystick + Tap");
        TouchOpt::Scheme.cycle(&mut s, false);
        assert_eq!(s.touch_scheme, 2);
        assert_eq!(TouchOpt::Scheme.value_string(&s), "D-Pad + Tap");

        // Sliders round-trip and stay clamped to settings.rs ranges.
        TouchOpt::ButtonScale.set_slider(&mut s, 1.0_f32);
        assert_eq!(s.touch_button_scale, 1.5_f32);
        TouchOpt::Opacity.set_slider(&mut s, 0.0_f32);
        assert_eq!(s.touch_opacity, 0.2_f32);
        TouchOpt::Sensitivity.set_slider(&mut s, 1.0_f32);
        assert_eq!(s.touch_sensitivity, 2.5_f32);

        // Toggles flip all 3 touch booleans.
        TouchOpt::Haptics.cycle(&mut s, false);
        TouchOpt::LeftHanded.cycle(&mut s, false);
        TouchOpt::SwapJumpSneak.cycle(&mut s, false);
        assert!(!s.touch_haptics);
        assert!(s.touch_left_handed);
        assert!(s.touch_swap_jump_sneak);

        // UI Profile updates settings and syncs ore_ui::ui_profile().
        let saved_profile = ore_ui::ui_profile();
        TouchOpt::UiProfile.set_choice(&mut s, 0);
        assert_eq!(s.ui_profile, 0);
        assert_eq!(ore_ui::ui_profile(), 0);
        TouchOpt::UiProfile.set_choice(&mut s, 1);
        assert_eq!(s.ui_profile, 1);
        assert_eq!(ore_ui::ui_profile(), 1);
        ore_ui::set_ui_profile(saved_profile);

        // Monet toggle + rainbow hue slider sync ore_ui live; dragging hue disables Monet.
        let saved_monet = ore_ui::accent_monet();
        let saved_hue = ore_ui::accent_hue();
        assert!(!s.accent_monet);
        TouchOpt::AccentMonet.cycle(&mut s, false);
        assert!(s.accent_monet);
        assert!(ore_ui::accent_monet());
        assert_eq!(TouchOpt::AccentMonet.value_string(&s), "On");

        TouchOpt::set_hue(&mut s, 210.0_f32);
        assert!(!s.accent_monet);
        assert!(!ore_ui::accent_monet());
        assert_eq!(s.accent_hue, 210.0_f32);
        assert_eq!(ore_ui::accent_hue(), 210.0_f32);
        assert_eq!(TouchOpt::AccentHue.value_string(&s), "210°");

        TouchOpt::AccentHue.set_slider(&mut s, 0.5_f32);
        assert_eq!(s.accent_hue, 180.0_f32);
        assert_eq!(ore_ui::accent_hue(), 180.0_f32);
        ore_ui::set_accent_monet(saved_monet);
        ore_ui::set_accent_hue(saved_hue);

        // Mobile sidebar places Touch, Mods, Shaders, Resource Packs at the top.
        assert_eq!(MOBILE_SIDEBAR[0], ("Touch", Page::Touch));
        assert_eq!(MOBILE_SIDEBAR[1], ("Mods", Page::Mods));
        assert_eq!(MOBILE_SIDEBAR[2], ("Shaders", Page::ShaderPacks));
        assert_eq!(MOBILE_SIDEBAR[3], ("Resource Packs", Page::Packs));

        // CustomizeTouch triggers the one-shot editor request flag.
        let _ = ore_ui::take_touch_editor_request();
        let mut ui = OptionsUi::default();
        ui.open_at(true, Page::Touch);
        let mut events = Vec::new();
        ui.apply_act(Act::CustomizeTouch, &mut s, [854, 480], false, &mut events);
        assert!(ore_ui::take_touch_editor_request());
        assert!(!ore_ui::take_touch_editor_request());
    }
}
