# MoltenCraft Rebase onto Horizon Nightly `fbf1ec3` (`26.4.1`)

- **Upstream base:** `horizon-rust/horizon` @ `fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6` (Minecraft `26.4.1`, 93 crates)
- **Previous stable MoltenCraft `main`:** `7efa089cb050ceee8fae39257c38bbbdc6e3e965` (Minecraft `26.3`, 31 crates — CI passing)

## Completed / Verified on `rebase/horizon-26.4.1`
- [x] Full upstream `fbf1ec3` 93-crate workspace and `26.4.1` engine updates (`#30864`, `#30762`, `#30669`, `#30871`, `#30742`, `#30954`, `#30451`, `#30690`, `#31043`, `#31068`, `#31010`, `#22313`, `#25407`).
- [x] `android/` launcher suite (`HorizonActivity.java`, `OreUiOverlay.java` with `askName` close button, `OreUiStyle.java`, `AndroidManifest.xml`, `build-apk.sh`, `env.sh`, `java-launcher/`).
- [x] Relotus app icon suite (legacy `mdpi`–`xxxhdpi` mipmaps, adaptive foreground, Android 13+ Monet monochrome layer, `ic_launcher.xml`).
- [x] `crates/horizon-client-render/src/ore_ui.rs` ported under `#![forbid(unsafe_code)]`, including centered square `X` `search_clear_rect` / `search_clear_hit` / `draw_search_clear`.
- [x] `crates/horizon-client-render/src/online_catalog.rs` and `crates/horizon-client-render/src/mod_converter.rs` ported cleanly (reusing upstream `serde_json`, `sha2`, `ureq`, and `zip 9.1.3` with zero new Cargo dependencies).
- [x] World Select search inline `X` clear/dismiss button ported into `crates/horizon-client/src/title/draw.rs` and `crates/horizon-client/src/title.rs` (early return before focus/drag avoids double-fire with `#30451`/`#30690` virtual mouse).
- [x] Shared mobile Ore UI `MobileChrome` (widened `Quick Move` / `Drop` / `Drop 1`) and `CreativeMobileChrome` helpers ported into `crates/horizon-client/src/container_screen.rs` and `crates/horizon-client/src/creative.rs`.
- [x] Async local resourcepack reload verified **natively present** in upstream `crates/horizon-client/src/game/world/packs/mod.rs` (`spawn_pack_reload(ReloadKind::Selection)` under `LoadingOverlay`).
- [x] `research-lock.json` and `README.md` aligned to Minecraft `26.4.1` (offline login preserved; Microsoft/Azure auth deferred).
- [x] `.github/workflows/android-build.yml` runs pinned Rust `1.99.1` `cargo check --locked --target aarch64-linux-android --no-default-features` on `rebase/**` (run `52668036085` passed!).

## Remaining Rust Porting Work
1. **Wire `MobileChrome` / `CreativeMobileChrome` into `game.rs` Draw & Hit Paths:** Replace desktop inventory/container origin & draw calls on mobile mode with `container_screen::mobile_container_origin` / `draw_mobile_chrome_*` and `creative::mobile_origin` / `mobile_chrome_layout` (reconciling `#30451` / `#30690` virtual mouse hitboxes).
2. **Large Custom UI Modules:** Port `options_ui.rs` (+4,632 lines) and `pack_screen.rs` (+860 lines) into `crates/horizon-client-render/src/`, plus `item_tooltip.rs`. (Requires care due to upstream `horizon-client-render` refactors.)
3. **Touch Controls & Layout Editor:** Port custom D-pad / sprint / layout editor onto upstream `crates/horizon-client/src/game/interface/android_touch.rs` (reconciling `#30451` / `#30690` virtual mouse hitboxes).
4. **Android JNI / APK Packaging:** Reconcile `android/` Java `native*` calls and `build-apk.sh` with upstream `crates/horizon-client-render/src/android_runtime.rs` and `android_gamepad.rs` (upstream does not ship `crates/horizon-android`).
5. **Minor `26.3` Reference Check:** `crates/horizon-prepare/src/artifacts.rs:2651` still contains `"26.3"` (appears to be a unit test fixture).
