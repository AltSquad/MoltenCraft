# MoltenCraft Rebase onto Horizon Nightly `fbf1ec3` (`26.4.1`)

- **Upstream base:** `horizon-rust/horizon` @ `fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6` (Minecraft `26.4.1`, 93 crates)
- **Stable MoltenCraft `main` (untouched):** `5a1f1f78` (Minecraft `26.3`, `0.1.3`)

## Completed / Verified on `rebase/horizon-26.4.1`
- [x] Full upstream `fbf1ec3` 93-crate workspace and `26.4.1` engine updates (`#30864`, `#30762`, `#30669`, `#30871`, `#30742`, `#30954`, `#30451`, `#30690`, `#31043`, `#31068`, `#31010`, `#22313`, `#25407`).
- [x] `android/` launcher suite and Relotus adaptive + Monet monochrome icon suite.
- [x] `crates/horizon-client-render/src/ore_ui.rs`, `online_catalog.rs`, and `mod_converter.rs` ported cleanly (CI runs `52676237817` and `52685516347` passed!).
- [x] `TooltipDisplay` verified natively present in upstream `26.4.1`.
- [x] World Select & Creative search inline `X` clear buttons wired cleanly (reconciled with `#30451`/`#30690` virtual mouse).
- [x] `mobile_container_origin` (`inventory_slots.rs`) and `creative::mobile_origin` (`creative_screen.rs`) wired cleanly.
- [x] Async local resourcepack reload verified natively present (`spawn_pack_reload(ReloadKind::Selection)`).
- [x] `crates/horizon-android/` (`cdylib` + `android_main` JNI entrypoint bridging `HorizonActivity` to upstream `ore_ui`, `android_runtime`, `android_gamepad`, and `horizon_game::main()`).
- [x] `.github/workflows/android-build.yml` runs parallel `check-android-arm64` and `build-engine-26-4-1` jobs using `Swatinem/rust-cache@v2`, uploading `libhorizon-26.4.1.so` as artifact `MoltenCraft-engine-26.4.1-arm64-v8a`.

## Remaining Work
1. **Dynamic Launcher Engine Switcher (`main`):** Once `libhorizon-26.4.1.so` builds green, update `HorizonActivity.java` to load the matching engine `.so` (`libhorizon-26.3.so` vs `libhorizon-26.4.1.so`) via `System.load()` for the user's selected version in `MojangDownloader`.
2. **Full Native Bridge Wiring (Post-First-Link):** Forward `nativeText` / `nativeKey` / `nativeSkin` / `nativeChoice` / `nativeName` / `nativeImportResult` into `26.4.1`'s event/input queue once `libhorizon-26.4.1.so` links and boots on-device.
3. **Full Mobile Chrome Action Bar Rendering:** Call `container_screen::draw_mobile_chrome_*` / `hit_mobile_chrome` when `ore_ui::mobile_ui_active()` is true.
4. **Optional Large UI Ports:** `options_ui.rs` / `pack_screen.rs` and custom D-pad / layout editor on `android_touch.rs`.
