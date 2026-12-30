# MoltenCraft Rebase onto Horizon Nightly `fbf1ec3` (`26.4.1`)

- **Upstream base:** `horizon-rust/horizon` @ `fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6` (Minecraft `26.4.1`, 93 crates)
- **Stable MoltenCraft `main` (untouched):** `5a1f1f78` (Minecraft `26.3`, `0.1.3` — built-in Mojang downloader, pinned raw `26.3.json`, 20x parallel assets, GitHub Release publishing)

## Completed / Verified on `rebase/horizon-26.4.1`
- [x] Full upstream `fbf1ec3` 93-crate workspace and `26.4.1` engine updates (`#30864`, `#30762`, `#30669`, `#30871`, `#30742`, `#30954`, `#30451`, `#30690`, `#31043`, `#31068`, `#31010`, `#22313`, `#25407`).
- [x] `android/` launcher suite (`HorizonActivity.java`, `OreUiOverlay.java`, `OreUiStyle.java`, `AndroidManifest.xml`, `build-apk.sh`, `env.sh`, `java-launcher/`).
- [x] Relotus app icon suite (legacy `mdpi`–`xxxhdpi` mipmaps, adaptive foreground, Android 13+ Monet monochrome layer, `ic_launcher.xml`).
- [x] `crates/horizon-client-render/src/ore_ui.rs` ported under `#![forbid(unsafe_code)]`, including centered square `X` `search_clear_rect` / `search_clear_hit` / `draw_search_clear`.
- [x] `crates/horizon-client-render/src/online_catalog.rs` and `crates/horizon-client-render/src/mod_converter.rs` ported cleanly (including `zip 9.1.3` `entry.name()` fix in `4f460ed7`; CI run `52676237817` passed!).
- [x] `TooltipDisplay` verified natively present in upstream `26.4.1` (`crates/horizon-items/src/properties/tooltip_display.rs` and `crates/horizon-mod-vocab/src/item/item_tooltip.rs`).
- [x] World Select search inline `X` clear/dismiss button ported into `crates/horizon-client/src/title/draw.rs` and `crates/horizon-client/src/title.rs` (early return avoids double-fire with `#30451`/`#30690` virtual mouse).
- [x] `MobileChrome` / `CreativeMobileChrome` helpers wired into `inventory_slots.rs` (`mobile_container_origin`) and `creative_screen.rs` (`creative::mobile_origin` + inline `X` search clear button).
- [x] Async local resourcepack reload verified **natively present** in upstream `crates/horizon-client/src/game/world/packs/mod.rs` (`spawn_pack_reload(ReloadKind::Selection)` under `LoadingOverlay`).
- [x] `research-lock.json` and `README.md` aligned to Minecraft `26.4.1` (offline login preserved; Microsoft/Azure auth deferred).
- [x] `.github/workflows/android-build.yml` runs pinned Rust `1.99.1` `cargo check --locked --target aarch64-linux-android --no-default-features` with `Swatinem/rust-cache@v2`.

## Remaining Work for Multi-Version `libhorizon-26.4.1.so` & Dynamic Launcher
1. **Standalone `cdylib` Engine Crate (`libhorizon-26.4.1.so`):** Upstream `fbf1ec3` does not ship `crates/horizon-android/`; port `crates/horizon-android/Cargo.toml` + `android_main` JNI entrypoint reconciled against upstream `crates/horizon-client-render/src/android_runtime.rs` and `android_gamepad.rs`, then add a parallel CI job uploading `libhorizon-26.4.1.so`.
2. **Dynamic Launcher Engine Switcher (`main`):** Once both `libhorizon-26.3.so` and `libhorizon-26.4.1.so` build green, update `HorizonActivity.java` to load the matching engine `.so` via `System.load()` based on the user's selected version in `MojangDownloader`.
3. **Full Mobile Chrome Action Bar Rendering:** Call `container_screen::draw_mobile_chrome_*` / `hit_mobile_chrome` in the container screen draw/click loop when `ore_ui::mobile_ui_active()` is true.
4. **Large Custom UI Modules (Optional):** Port `options_ui.rs` (+4,632 lines) and `pack_screen.rs` (+860 lines) into `crates/horizon-client-render/src/` if desired.
5. **Custom Touch Controls & Layout Editor:** Reconcile custom D-pad / sprint / layout editor onto upstream `crates/horizon-client/src/game/interface/android_touch.rs` (preserving `#30954` short-jump tap fix and `#30451`/`#30690` virtual mouse hitboxes).
