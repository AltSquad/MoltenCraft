# MoltenCraft Rebase onto Horizon Nightly `fbf1ec3` (`26.4.1`)

- **Upstream base:** `horizon-rust/horizon` @ `fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6` (Minecraft `26.4.1`, 93 crates)
- **Previous stable MoltenCraft `main`:** `7efa089cb050ceee8fae39257c38bbbdc6e3e965` (Minecraft `26.3`, 31 crates — CI passing)

## Completed / Verified on `rebase/horizon-26.4.1`
- [x] Full upstream `fbf1ec3` 93-crate workspace and `26.4.1` engine updates (`#30864`, `#30762`, `#30669`, `#30871`, `#30742`, `#30954`, `#30451`, `#30690`, `#31043`, `#31068`, `#31010`, `#22313`, `#25407`).
- [x] `android/` launcher suite (`HorizonActivity.java`, `OreUiOverlay.java` with `askName` close button, `OreUiStyle.java`, `AndroidManifest.xml`, `build-apk.sh`, `env.sh`, `java-launcher/`).
- [x] Relotus app icon suite (legacy `mdpi`–`xxxhdpi` mipmaps, adaptive foreground, Android 13+ Monet monochrome layer, `ic_launcher.xml`).
- [x] `crates/horizon-client-render/src/ore_ui.rs` ported with `#![forbid(unsafe_code)]` compliance, including centered square `X` `search_clear_rect` / `search_clear_hit` / `draw_search_clear`.
- [x] World Select search inline `X` clear/dismiss button ported into `crates/horizon-client/src/title/draw.rs` and `crates/horizon-client/src/title.rs` (early return before focus/drag avoids double-fire with `#30451`/`#30690` virtual mouse).
- [x] Async local resourcepack reload verified **natively present** in upstream `crates/horizon-client/src/game/world/packs/mod.rs` (`spawn_pack_reload(ReloadKind::Selection)` under `LoadingOverlay`).
- [x] `research-lock.json` and `README.md` aligned to Minecraft `26.4.1` (offline login preserved; Microsoft/Azure auth deferred).
- [x] `.github/workflows/android-build.yml` updated to trigger on `rebase/**`, pin `tools/ci/rust-version` (`1.99.1`), and run `cargo check --locked --target aarch64-linux-android --no-default-features` mirroring upstream `android-arm64.yml`.

## Remaining Rust Porting Work
1. **Android JNI / Launcher APK Wiring:** Reconcile `android/` Java `native*` JNI calls and `build-apk.sh` with upstream `crates/horizon-client-render/src/android_runtime.rs` and `android_gamepad.rs` (upstream does not have `crates/horizon-android`).
2. **Large Custom UI Modules:** Port `options_ui.rs` (+4,632 lines) and `pack_screen.rs` (+860 lines) into `crates/horizon-client-render/src/`, plus `item_tooltip.rs`, `online_catalog.rs`, and `mod_converter.rs`.
3. **Inventory / Creative / Container Ore UI Chrome:** Port mobile `Quick Move` / `Drop` / `Drop 1` widened buttons and symmetric inset wells onto upstream `crates/horizon-client/src/creative.rs`, `crates/horizon-client/src/container_screen.rs`, and `game.rs`.
4. **Touch Controls & Layout Editor:** Port custom D-pad / sprint / layout editor onto upstream `crates/horizon-client/src/game/interface/android_touch.rs` (reconciling `#30451` / `#30690` virtual mouse hitboxes).
5. **Hardcoded `26.3` Test Fixture Check:** Verify `crates/horizon-prepare/src/artifacts.rs:2651` (only `"26.3"` string found — likely a unit test).
