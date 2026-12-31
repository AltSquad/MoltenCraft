package cat.narezany.horizon;

import android.app.NativeActivity;
import android.app.WallpaperColors;
import android.app.WallpaperManager;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.database.Cursor;
import android.graphics.Insets;
import android.graphics.Rect;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.os.VibratorManager;
import android.provider.OpenableColumns;
import android.text.InputType;
import android.util.DisplayMetrics;
import android.view.DisplayCutout;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewTreeObserver;
import android.view.WindowInsets;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.ExtractedText;
import android.view.inputmethod.ExtractedTextRequest;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

/**
 * The game's NativeActivity with the device's own keyboard, Bedrock Ore UI overlays,
 * window insets/cutout/IME forwarding, system clipboard bridge, and haptics.
 */
public class HorizonActivity extends NativeActivity {
    static {
        // The game's own natives resolve through this class loader.
        System.loadLibrary("molten_loader");
    }

    static native void nativeText(String text);

    /** The bytes of the image the skin picker returned. */
    static native void nativeSkin(byte[] image);

    /** Button index from {@link #showChoice(String)}. */
    static native void nativeChoice(int choice);

    /** Player name submitted from {@link #askName(String)}. */
    static native void nativeName(String name);

    /** An Android key code: KEYCODE_DEL or KEYCODE_ENTER. */
    static native void nativeKey(int code);

    /** Safe-area insets (system bars + cutout) and IME bottom height in physical pixels. */
    static native void nativeInsets(int left, int top, int right, int bottom, int imeBottom);

    /** Logical display DPI (e.g., 160, 320, 480). */
    static native void nativeDensity(float dpi);

    /** System Monet / wallpaper accent color in opaque ARGB (0xFFRRGGBB). */
    static native void nativeMonetColor(int argb);

    /** Action from setup overlay buttons: 0 = cancel, 1 = retry, 2 = toggle fast load, 3 = start setup. */
    static native void nativeSetupAction(int action);

    /** Outcome of importing a mod, shader pack, or resource pack via {@link #importFile(int, String)}. */
    static native void nativeImportResult(int kind, String filename, boolean ok, String error);

    private static final int PICK_SKIN = 42;
    private static final int PICK_IMPORT = 43;
    private static final String CLIPBOARD_LABEL = "MoltenCraft";

    private final OreUiOverlay overlay = new OreUiOverlay(this);
    private MojangDownloader mojangDownloader;
    private MojangDownloader.VersionEntry selectedVersionEntry;
    private String lastSetupText = "";
    private boolean lastSetupFastLoad = false;
    private int lastSetupAutoLanes = 0;
    private TextView input;
    private ViewTreeObserver.OnGlobalLayoutListener layoutListener;

    private int pendingImportKind = -1;
    private String pendingImportDir = null;

    private int lastLeft = -1;
    private int lastTop = -1;
    private int lastRight = -1;
    private int lastBottom = -1;
    private int lastIme = -1;
    private float lastDpi = -1f;
    private int lastMonet = 0;

    /** Called by the game: the device's picker for a skin image. */
    public void pickSkin() {
        runOnUiThread(() -> {
            Intent pick = new Intent(Intent.ACTION_GET_CONTENT);
            pick.setType("image/png");
            pick.addCategory(Intent.CATEGORY_OPENABLE);
            try {
                startActivityForResult(Intent.createChooser(pick, "Skin"), PICK_SKIN);
            } catch (RuntimeException e) {
                // No picker on this device.
            }
        });
    }

    /** Called by the game: opens the device's file picker to import a mod, shader, or resource pack. */
    public void importFile(final int kind, final String destDir) {
        runOnUiThread(() -> {
            pendingImportKind = kind;
            pendingImportDir = destDir;
            Intent open = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            open.addCategory(Intent.CATEGORY_OPENABLE);
            open.setType("*/*");
            try {
                startActivityForResult(Intent.createChooser(open, "Import"), PICK_IMPORT);
            } catch (ActivityNotFoundException e) {
                launchFallbackImportPicker(kind);
            } catch (RuntimeException e) {
                launchFallbackImportPicker(kind);
            }
        });
    }

    private void launchFallbackImportPicker(final int kind) {
        Intent fallback = new Intent(Intent.ACTION_GET_CONTENT);
        fallback.addCategory(Intent.CATEGORY_OPENABLE);
        fallback.setType("*/*");
        try {
            startActivityForResult(Intent.createChooser(fallback, "Import"), PICK_IMPORT);
        } catch (RuntimeException e) {
            pendingImportKind = -1;
            pendingImportDir = null;
            nativeImportResult(kind, "", false, "No file picker available");
        }
    }

    /** Called by the first start's preparing: its step, in an Ore UI card over the window. */
    public void showStatus(final String text) {
        overlay.showStatus(text);
    }

    /**
     * Called by preparing: Ore UI status card with progress bar and optional Cancel/Retry buttons.
     * {@code total > 0} renders a determinate bar with percentage; {@code total <= 0} hides it or
     * shows subtle indeterminate activity while working.
     */
    public void showProgress(
        final String text,
        final int done,
        final int total,
        final boolean showCancel,
        final boolean showRetry
    ) {
        overlay.showProgress(
            text,
            done,
            total,
            showCancel,
            showRetry,
            showCancel ? () -> nativeSetupAction(0) : null,
            showRetry ? () -> nativeSetupAction(1) : null
        );
    }

    /**
     * Extended setup card with auto-detected parallel Fast Load toggle and arrow-switched task logs.
     */
    private MojangDownloader getDownloader() {
        if (mojangDownloader == null) {
            mojangDownloader = new MojangDownloader(this);
        }
        return mojangDownloader;
    }

    private String resolveActiveVersion() {
        MojangDownloader dl = getDownloader();
        String ver = dl.getSelectedVersion();
        if (!EngineManager.isSupportedVersion(ver)) {
            ver = EngineManager.BUNDLED_VERSION;
            dl.setSelectedVersion(ver);
        }
        return ver;
    }

    private void syncVersionStateToOverlay() {
        MojangDownloader dl = getDownloader();
        String ver = resolveActiveVersion();
        boolean ready = dl.hasVersionFiles(ver);
        boolean compatible = EngineManager.isSupportedVersion(ver);
        overlay.setVersionState(ver, ready, compatible);
        overlay.setSourceMode(dl.getSourceMode());
    }

    private static boolean isLoaderProblem(String status) {
        if (status == null || status.isEmpty()) {
            return false;
        }
        String upper = status.toUpperCase(java.util.Locale.US);
        if (upper.contains("LOADED OK") && !upper.contains("FALLBACK")
            && !upper.contains("ERROR") && !upper.contains("FAIL")) {
            return false;
        }
        return upper.contains("FALLBACK")
            || upper.contains("FAIL")
            || upper.contains("ERROR")
            || upper.contains("DLOPEN")
            || upper.contains("REJECT")
            || upper.contains("MISSING");
    }

    private String formatSetupTextForSelectedVersion(String rawText) {
        MojangDownloader dl = getDownloader();
        String ver = resolveActiveVersion();
        boolean localMode = dl.isLocalMode();
        String text;
        if (localMode) {
            text = "Local files mode for Minecraft " + ver
                + ".\n\nPlace your Minecraft " + ver
                + " files in /sdcard/MoltenCraft/minecraft (or /sdcard/MargyMC/minecraft), then tap Start Setup.";
        } else if (dl.hasVersionFiles(ver)) {
            text = "Minecraft " + ver
                + " files are ready.\n\nChoose loading mode below, then tap Start Setup.";
        } else if (rawText != null && !rawText.trim().isEmpty()) {
            text = rawText.trim();
        } else {
            text = "MoltenCraft prepares Minecraft " + ver
                + " data once on this device.\n\nChoose loading mode below, then tap Start Setup.";
        }
        if (!EngineManager.BUNDLED_VERSION.equals(ver)) {
            String status = new EngineManager(this).readLoaderStatus().trim();
            if (isLoaderProblem(status)
                && !text.contains("[Engine loader]")
                && !text.contains(status)) {
                text = text + "\n\n[Engine loader] " + status;
            }
        }
        return text;
    }

    private void openVersionPicker() {
        final MojangDownloader dl = getDownloader();
        final String current = resolveActiveVersion();
        overlay.showVersionPicker(
            current,
            dl,
            entry -> {
                if (entry != null && EngineManager.isSupportedVersion(entry.id)) {
                    selectedVersionEntry = entry;
                    dl.setSelectedVersion(entry.id);
                } else {
                    dl.setSelectedVersion(EngineManager.BUNDLED_VERSION);
                }
                syncVersionStateToOverlay();
                reopenPreLaunchCard();
            },
            this::reopenPreLaunchCard
        );
    }

    private void startMojangDownload() {
        final MojangDownloader dl = getDownloader();
        final String ver = resolveActiveVersion();
        final MojangDownloader.VersionEntry entry = selectedVersionEntry;
        final Runnable retry = this::startMojangDownload;
        final Runnable cancelOrBack = () -> {
            if (dl.isRunning()) {
                dl.cancel();
            } else {
                syncVersionStateToOverlay();
                reopenPreLaunchCard();
            }
        };
        final Runnable startSetupAfter = EngineManager.isSupportedVersion(ver)
            ? () -> {
                syncVersionStateToOverlay();
                reopenPreLaunchCard();
                nativeSetupAction(3);
            }
            : null;
        dl.startDownloadAsync(entry, ver, progress -> {
            if (progress.finished) {
                syncVersionStateToOverlay();
            }
            overlay.showDownloadProgress(ver, progress, cancelOrBack, retry, startSetupAfter);
        });
    }

    private void wirePreLaunchActions() {
        syncVersionStateToOverlay();
        overlay.setSetupExtraActions(this::openVersionPicker, this::startMojangDownload);
        overlay.setSourceModeListener(mode -> {
            getDownloader().setSourceMode(mode);
            syncVersionStateToOverlay();
            reopenPreLaunchCard();
        });
    }

    private void reopenPreLaunchCard() {
        wirePreLaunchActions();
        overlay.showProgressExt(
            formatSetupTextForSelectedVersion(lastSetupText),
            -1,
            -1,
            true,
            false,
            lastSetupFastLoad,
            lastSetupAutoLanes,
            "",
            () -> nativeSetupAction(0),
            null,
            () -> nativeSetupAction(2),
            () -> nativeSetupAction(3)
        );
    }

    public void showProgressExt(
        final String text,
        final int done,
        final int total,
        final boolean showCancel,
        final boolean showRetry,
        final boolean fastLoad,
        final int autoLanes,
        final String tasksPayload
    ) {
        final boolean preLaunch = done < 0 && total < 0;
        String displayText = text;
        if (preLaunch) {
            lastSetupText = text != null ? text : "";
            lastSetupFastLoad = fastLoad;
            lastSetupAutoLanes = autoLanes;
            displayText = formatSetupTextForSelectedVersion(lastSetupText);
            if (getDownloader().isRunning()) {
                return;
            }
            wirePreLaunchActions();
        }
        overlay.showProgressExt(
            displayText,
            done,
            total,
            showCancel,
            showRetry,
            fastLoad,
            autoLanes,
            tasksPayload,
            showCancel ? () -> nativeSetupAction(0) : null,
            showRetry ? () -> nativeSetupAction(1) : null,
            () -> nativeSetupAction(2),
            preLaunch ? () -> nativeSetupAction(3) : null
        );
    }

    /** Called by the wardrobe: the player's name, edited in an Ore UI modal with the keyboard. */
    public void askName(final String current) {
        overlay.askName(current, HorizonActivity::nativeName);
    }

    /** Called by preparing: a question with two answers ("message\u001ffirst\u001fsecond"). */
    public void showChoice(final String text) {
        final String[] parts = (text != null ? text : "").split("\u001f", 3);
        final String message = parts.length > 0 ? parts[0] : "";
        final String first = parts.length > 1 ? parts[1] : "OK";
        final String second = parts.length > 2 ? parts[2] : "Cancel";
        overlay.showChoice(message, first, second, HorizonActivity::nativeChoice);
    }

    /** Whether the app may read the phone's storage (/sdcard/MoltenCraft or legacy /sdcard/MargyMC). */
    public boolean allFilesAccess() {
        return Build.VERSION.SDK_INT < 30
            || android.os.Environment.isExternalStorageManager();
    }

    /** Android's page that grants it. */
    public void askAllFilesAccess() {
        runOnUiThread(() -> {
            try {
                startActivity(new Intent(
                    android.provider.Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                    android.net.Uri.parse("package:" + getPackageName())));
            } catch (RuntimeException e) {
                try {
                    startActivity(new Intent(
                        android.provider.Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION));
                } catch (RuntimeException ignored) {
                    // Settings activity unavailable on this device.
                }
            }
        });
    }

    /** Called once preparing is done: the app starts again, now with its resources. */
    public void restart() {
        runOnUiThread(() -> {
            overlay.dismiss();
            Intent again = getPackageManager().getLaunchIntentForPackage(getPackageName());
            if (again != null) {
                again.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK);
                startActivity(again);
            }
            finishAffinity();
            new Handler(Looper.getMainLooper()).postDelayed(
                () -> android.os.Process.killProcess(android.os.Process.myPid()), 300);
        });
    }

    /** Alias used by downloadable engine builds to restart the activity cleanly. */
    public void restartApp() {
        restart();
    }

    /** Called by the engine to dismiss any active setup/status overlay. */
    public void dismissOverlay() {
        runOnUiThread(overlay::dismiss);
    }

    /** Called by the game: a page in the browser (the Microsoft sign-in). */
    public void openUrl(final String url) {
        runOnUiThread(() -> {
            try {
                startActivity(new Intent(Intent.ACTION_VIEW, android.net.Uri.parse(url)));
            } catch (RuntimeException e) {
                // No browser.
            }
        });
    }

    /** Legacy alias kept for compatibility: writes text to the system clipboard. */
    public void copyText(final String text) {
        setClipboardText(text);
    }

    /** Called by the game: writes text to the system clipboard with label "MoltenCraft". */
    public void setClipboardText(final String text) {
        final String safe = text != null ? text : "";
        runOnUiThread(() -> {
            try {
                ClipboardManager clipboard =
                    (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
                if (clipboard != null) {
                    clipboard.setPrimaryClip(ClipData.newPlainText(CLIPBOARD_LABEL, safe));
                }
            } catch (RuntimeException e) {
                // Clipboard unavailable or restricted.
            }
        });
    }

    /** Called by the game: reads text from the system clipboard (empty string when unavailable). */
    public String getClipboardText() {
        if (Looper.myLooper() == Looper.getMainLooper()) {
            return readClipboardOnMain();
        }
        final String[] result = new String[] { "" };
        final CountDownLatch latch = new CountDownLatch(1);
        runOnUiThread(() -> {
            try {
                result[0] = readClipboardOnMain();
            } finally {
                latch.countDown();
            }
        });
        try {
            latch.await(250, TimeUnit.MILLISECONDS);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        return result[0] != null ? result[0] : "";
    }

    private String readClipboardOnMain() {
        try {
            ClipboardManager clipboard =
                (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
            if (clipboard == null || !clipboard.hasPrimaryClip()) {
                return "";
            }
            ClipData clip = clipboard.getPrimaryClip();
            if (clip == null || clip.getItemCount() == 0) {
                return "";
            }
            CharSequence value = clip.getItemAt(0).coerceToText(this);
            return value != null ? value.toString() : "";
        } catch (RuntimeException e) {
            return "";
        }
    }

    /** Called by the game: short haptic pulse in milliseconds. */
    @SuppressWarnings("deprecation")
    public void vibrate(final int ms) {
        final int duration = Math.max(1, Math.min(5000, ms));
        runOnUiThread(() -> {
            try {
                Vibrator vibrator = null;
                if (Build.VERSION.SDK_INT >= 31) {
                    VibratorManager manager =
                        (VibratorManager) getSystemService(Context.VIBRATOR_MANAGER_SERVICE);
                    if (manager != null) {
                        vibrator = manager.getDefaultVibrator();
                    }
                } else {
                    vibrator = (Vibrator) getSystemService(Context.VIBRATOR_SERVICE);
                }
                if (vibrator == null || !vibrator.hasVibrator()) {
                    return;
                }
                if (Build.VERSION.SDK_INT >= 26) {
                    vibrator.vibrate(VibrationEffect.createOneShot(
                        duration, VibrationEffect.DEFAULT_AMPLITUDE));
                } else {
                    vibrator.vibrate((long) duration);
                }
            } catch (SecurityException e) {
                // VIBRATE permission missing or denied.
            } catch (RuntimeException e) {
                // Vibrator service unavailable.
            }
        });
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request == PICK_IMPORT) {
            final int kind = pendingImportKind;
            final String destDir = pendingImportDir;
            pendingImportKind = -1;
            pendingImportDir = null;
            if (result != RESULT_OK || data == null || data.getData() == null) {
                return;
            }
            if (kind < 0 || destDir == null || destDir.isEmpty()) {
                nativeImportResult(Math.max(0, kind), "", false, "Invalid import destination");
                return;
            }
            final Uri uri = data.getData();
            Thread worker = new Thread(
                () -> copyImportedFile(uri, kind, destDir),
                "horizon-import"
            );
            worker.start();
            return;
        }
        if (request != PICK_SKIN || result != RESULT_OK || data == null || data.getData() == null) {
            return;
        }
        try (InputStream in = getContentResolver().openInputStream(data.getData())) {
            if (in == null) {
                return;
            }
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buffer = new byte[8192];
            int n;
            while ((n = in.read(buffer)) > 0 && out.size() < 1 << 20) {
                out.write(buffer, 0, n);
            }
            nativeSkin(out.toByteArray());
        } catch (Exception e) {
            // Unreadable: nothing changes.
        }
    }

    private String resolveImportFilename(Uri uri, int kind) {
        String raw = null;
        Cursor cursor = null;
        try {
            cursor = getContentResolver().query(
                uri,
                new String[] { OpenableColumns.DISPLAY_NAME },
                null,
                null,
                null
            );
            if (cursor != null && cursor.moveToFirst()) {
                int idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                if (idx >= 0) {
                    raw = cursor.getString(idx);
                }
            }
        } catch (RuntimeException ignored) {
            raw = null;
        } finally {
            if (cursor != null) {
                cursor.close();
            }
        }
        if (raw == null || raw.trim().isEmpty()) {
            raw = uri.getLastPathSegment();
        }
        String sanitized = sanitizeImportFilename(raw);
        if (sanitized.isEmpty()) {
            return defaultImportFilename(kind);
        }
        if (sanitized.indexOf('.') <= 0) {
            return sanitized + defaultImportExtension(kind);
        }
        return sanitized;
    }

    private static String sanitizeImportFilename(String raw) {
        if (raw == null) {
            return "";
        }
        int slash = Math.max(raw.lastIndexOf('/'), raw.lastIndexOf('\\'));
        String base = slash >= 0 ? raw.substring(slash + 1) : raw;
        StringBuilder sb = new StringBuilder(base.length());
        for (int i = 0; i < base.length(); i++) {
            char c = base.charAt(i);
            if (c == '/' || c == '\\' || c == '\0' || c < 32 || c == 127) {
                continue;
            }
            if (c == ':' || c == '*' || c == '?' || c == '"' || c == '<' || c == '>' || c == '|') {
                sb.append('_');
            } else {
                sb.append(c);
            }
        }
        String out = sb.toString();
        while (out.contains("..")) {
            out = out.replace("..", "_");
        }
        out = out.trim();
        while (out.startsWith(".")) {
            out = out.substring(1).trim();
        }
        if (out.equals(".") || out.equals("..")) {
            return "";
        }
        return out;
    }

    private static String defaultImportFilename(int kind) {
        if (kind == 0) {
            return "imported_mod.hmod";
        }
        if (kind == 1) {
            return "imported_shader.zip";
        }
        return "imported_pack.zip";
    }

    private static String defaultImportExtension(int kind) {
        return kind == 0 ? ".hmod" : ".zip";
    }

    private void copyImportedFile(Uri uri, int kind, String destDir) {
        String safeName = resolveImportFilename(uri, kind);
        File dir = new File(destDir);
        if (!dir.exists() && !dir.mkdirs() && !dir.isDirectory()) {
            nativeImportResult(kind, safeName, false, "Could not create destination folder");
            return;
        }
        File destFile = new File(dir, safeName);
        if (destFile.isDirectory()) {
            nativeImportResult(kind, safeName, false, "A folder with that name already exists");
            return;
        }
        File partFile = new File(dir, safeName + ".part");
        try {
            try (InputStream in = getContentResolver().openInputStream(uri)) {
                if (in == null) {
                    nativeImportResult(kind, safeName, false, "Could not open selected file");
                    return;
                }
                try (OutputStream out = new FileOutputStream(partFile)) {
                    byte[] buffer = new byte[32768];
                    int n;
                    while ((n = in.read(buffer)) != -1) {
                        if (n > 0) {
                            out.write(buffer, 0, n);
                        }
                    }
                    out.flush();
                }
            }
            if (!partFile.renameTo(destFile)) {
                if (destFile.exists() && destFile.isFile()) {
                    destFile.delete();
                }
                if (!partFile.renameTo(destFile)) {
                    partFile.delete();
                    nativeImportResult(kind, safeName, false, "Could not save imported file");
                    return;
                }
            }
            nativeImportResult(kind, safeName, true, "");
        } catch (IOException e) {
            partFile.delete();
            String msg = e.getMessage();
            nativeImportResult(
                kind,
                safeName,
                false,
                (msg != null && !msg.isEmpty()) ? msg : "I/O error while importing file"
            );
        } catch (SecurityException e) {
            partFile.delete();
            nativeImportResult(kind, safeName, false, "Permission denied reading file");
        } catch (RuntimeException e) {
            partFile.delete();
            String msg = e.getMessage();
            nativeImportResult(
                kind,
                safeName,
                false,
                (msg != null && !msg.isEmpty()) ? msg : "Failed to import file"
            );
        }
    }

    @Override
    protected void onCreate(Bundle state) {
        // Must run BEFORE super.onCreate() invokes native ANativeActivity_onCreate!
        try {
            String activeVer = resolveActiveVersion();
            EngineManager em = new EngineManager(this);
            em.writeSelectedVersion(activeVer);
            if (!em.isBundled(activeVer) && em.hasVerifiedEngine(activeVer)) {
                em.ensureReadOnlyExecutable(activeVer);
            }
        } catch (Throwable t) {
            android.util.Log.w("MoltenCraft", "Could not sync selected_version.txt before onCreate: " + t.getMessage());
        }
        super.onCreate(state);
        input = new TextView(this);
        addContentView(input, new ViewGroup.LayoutParams(1, 1));
        reportDensity();
        reportMonetColor();
        installInsetsListener();
    }

    @Override
    protected void onResume() {
        super.onResume();
        reportDensity();
        reportMonetColor();
        View decor = getWindow() != null ? getWindow().getDecorView() : null;
        if (decor != null) {
            decor.requestApplyInsets();
        }
    }

    @Override
    public void onConfigurationChanged(android.content.res.Configuration newConfig) {
        super.onConfigurationChanged(newConfig);
        reportDensity();
        reportMonetColor();
        View decor = getWindow() != null ? getWindow().getDecorView() : null;
        if (decor != null) {
            decor.requestApplyInsets();
        }
    }

    @Override
    protected void onDestroy() {
        View decor = getWindow() != null ? getWindow().getDecorView() : null;
        if (decor != null && layoutListener != null) {
            decor.getViewTreeObserver().removeOnGlobalLayoutListener(layoutListener);
            layoutListener = null;
        }
        if (mojangDownloader != null) {
            mojangDownloader.cancel();
        }
        overlay.destroy();
        super.onDestroy();
    }

    private void reportDensity() {
        DisplayMetrics metrics = getResources().getDisplayMetrics();
        if (metrics == null) {
            return;
        }
        float dpi = metrics.densityDpi > 0 ? (float) metrics.densityDpi : metrics.density * 160f;
        if (dpi > 0f && dpi != lastDpi) {
            lastDpi = dpi;
            nativeDensity(dpi);
        }
    }

    private void reportMonetColor() {
        int color = 0;
        if (Build.VERSION.SDK_INT >= 31) {
            try {
                color = getColor(android.R.color.system_accent1_500);
            } catch (RuntimeException ignored) {
                color = 0;
            }
        } else if (Build.VERSION.SDK_INT >= 29) {
            try {
                WallpaperManager wm = WallpaperManager.getInstance(this);
                if (wm != null) {
                    WallpaperColors colors = wm.getWallpaperColors(WallpaperManager.FLAG_SYSTEM);
                    if (colors != null && colors.getPrimaryColor() != null) {
                        color = colors.getPrimaryColor().toArgb();
                    }
                }
            } catch (SecurityException ignored) {
                color = 0;
            } catch (RuntimeException ignored) {
                color = 0;
            }
        }
        if (color == 0) {
            return;
        }
        int argb = 0xFF000000 | (color & 0x00FFFFFF);
        if (argb != lastMonet) {
            lastMonet = argb;
            OreUiStyle.setAccentColor(argb);
            nativeMonetColor(argb);
        }
    }

    @SuppressWarnings("deprecation")
    private void installInsetsListener() {
        final View decor = getWindow() != null ? getWindow().getDecorView() : null;
        if (decor == null) {
            return;
        }
        decor.setOnApplyWindowInsetsListener((view, insets) -> {
            int left = 0;
            int top = 0;
            int right = 0;
            int bottom = 0;
            int imeBottom = 0;

            if (Build.VERSION.SDK_INT >= 30) {
                Insets safe = insets.getInsets(
                    WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                Insets ime = insets.getInsets(WindowInsets.Type.ime());
                left = safe.left;
                top = safe.top;
                right = safe.right;
                bottom = safe.bottom;
                imeBottom = ime.bottom;
            } else {
                left = insets.getSystemWindowInsetLeft();
                top = insets.getSystemWindowInsetTop();
                right = insets.getSystemWindowInsetRight();
                bottom = insets.getSystemWindowInsetBottom();
                DisplayCutout cutout = insets.getDisplayCutout();
                if (cutout != null) {
                    left = Math.max(left, cutout.getSafeInsetLeft());
                    top = Math.max(top, cutout.getSafeInsetTop());
                    right = Math.max(right, cutout.getSafeInsetRight());
                    bottom = Math.max(bottom, cutout.getSafeInsetBottom());
                }
                imeBottom = estimateImeBottomLegacy(decor, bottom);
            }

            dispatchInsets(left, top, right, bottom, imeBottom);
            return view.onApplyWindowInsets(insets);
        });

        if (Build.VERSION.SDK_INT < 30) {
            layoutListener = () -> {
                WindowInsets insets = decor.getRootWindowInsets();
                if (insets == null) {
                    return;
                }
                int left = insets.getSystemWindowInsetLeft();
                int top = insets.getSystemWindowInsetTop();
                int right = insets.getSystemWindowInsetRight();
                int bottom = insets.getSystemWindowInsetBottom();
                DisplayCutout cutout = insets.getDisplayCutout();
                if (cutout != null) {
                    left = Math.max(left, cutout.getSafeInsetLeft());
                    top = Math.max(top, cutout.getSafeInsetTop());
                    right = Math.max(right, cutout.getSafeInsetRight());
                    bottom = Math.max(bottom, cutout.getSafeInsetBottom());
                }
                int imeBottom = estimateImeBottomLegacy(decor, bottom);
                dispatchInsets(left, top, right, bottom, imeBottom);
            };
            decor.getViewTreeObserver().addOnGlobalLayoutListener(layoutListener);
        }

        decor.requestApplyInsets();
    }

    private int estimateImeBottomLegacy(View decor, int systemBottom) {
        Rect visible = new Rect();
        decor.getWindowVisibleDisplayFrame(visible);
        int rootHeight = decor.getRootView().getHeight();
        if (rootHeight <= 0 || visible.bottom <= 0) {
            return 0;
        }
        int covered = Math.max(0, rootHeight - visible.bottom);
        int threshold = OreUiStyle.dp(this, 80f);
        return covered > threshold ? Math.max(0, covered - systemBottom) : 0;
    }

    private void dispatchInsets(int left, int top, int right, int bottom, int imeBottom) {
        if (left == lastLeft && top == lastTop && right == lastRight
            && bottom == lastBottom && imeBottom == lastIme) {
            return;
        }
        lastLeft = left;
        lastTop = top;
        lastRight = right;
        lastBottom = bottom;
        lastIme = imeBottom;
        overlay.applyInsets(left, top, right, bottom, imeBottom);
        nativeInsets(left, top, right, bottom, imeBottom);
    }

    /** Called by the game when a text field gains or loses focus. */
    public void setKeyboard(final boolean show) {
        runOnUiThread(() -> {
            InputMethodManager imm =
                (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
            if (imm == null || input == null) {
                return;
            }
            if (show) {
                input.reset();
                input.setFocusable(true);
                input.setFocusableInTouchMode(true);
                input.requestFocus();
                imm.restartInput(input);
                imm.showSoftInput(input, InputMethodManager.SHOW_IMPLICIT);
            } else {
                imm.hideSoftInputFromWindow(input.getWindowToken(), 0);
                input.clearFocus();
                input.setFocusable(false);
            }
        });
    }

    /** Takes the keyboard's edits and sends the game what changed. */
    static final class TextView extends View {
        private Connection connection;

        TextView(Context context) {
            super(context);
        }

        void reset() {
            if (connection != null) {
                connection.reset();
            }
        }

        @Override
        public boolean onCheckIsTextEditor() {
            return true;
        }

        @Override
        public InputConnection onCreateInputConnection(EditorInfo info) {
            info.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
            // Never cover the landscape game surface with Android's white extract editor.
            info.imeOptions = EditorInfo.IME_ACTION_DONE
                | EditorInfo.IME_FLAG_NO_EXTRACT_UI
                | EditorInfo.IME_FLAG_NO_FULLSCREEN;
            connection = new Connection(this);
            return connection;
        }
    }

    /** The keyboard's editor: its text since the field gained focus, mirrored as edits. */
    static final class Connection extends BaseInputConnection {
        private final View view;
        private String sent = "";
        /** Follows extracted text when the IME requests monitoring. */
        private int monitor = -1;

        Connection(View view) {
            super(view, true);
            this.view = view;
        }

        /** The field took the text (Enter) or changed: the keyboard starts over. */
        void reset() {
            getEditable().clear();
            sent = "";
            monitor = -1;
            InputMethodManager imm = (InputMethodManager) view.getContext()
                .getSystemService(Context.INPUT_METHOD_SERVICE);
            if (imm != null) {
                imm.restartInput(view);
            }
        }

        private ExtractedText extracted() {
            android.text.Editable editable = getEditable();
            ExtractedText text = new ExtractedText();
            text.text = editable.toString();
            text.startOffset = 0;
            text.selectionStart = Math.max(0, android.text.Selection.getSelectionStart(editable));
            text.selectionEnd = Math.max(0, android.text.Selection.getSelectionEnd(editable));
            return text;
        }

        private void report() {
            InputMethodManager imm = (InputMethodManager) view.getContext()
                .getSystemService(Context.INPUT_METHOD_SERVICE);
            if (imm == null) {
                return;
            }
            android.text.Editable editable = getEditable();
            int start = android.text.Selection.getSelectionStart(editable);
            int end = android.text.Selection.getSelectionEnd(editable);
            imm.updateSelection(view, start, end, getComposingSpanStart(editable),
                getComposingSpanEnd(editable));
            if (monitor >= 0) {
                imm.updateExtractedText(view, monitor, extracted());
            }
        }

        @Override
        public ExtractedText getExtractedText(ExtractedTextRequest request, int flags) {
            if ((flags & GET_EXTRACTED_TEXT_MONITOR) != 0 && request != null) {
                monitor = request.token;
            }
            return extracted();
        }

        /** Backspaces to the common start, then the rest of the new text. */
        private void sync() {
            String now = getEditable().toString();
            int common = 0;
            int max = Math.min(now.length(), sent.length());
            while (common < max && now.charAt(common) == sent.charAt(common)) {
                common++;
            }
            int deleted = sent.codePointCount(common, sent.length());
            for (int i = 0; i < deleted; i++) {
                nativeKey(KeyEvent.KEYCODE_DEL);
            }
            if (common < now.length()) {
                nativeText(now.substring(common));
            }
            sent = now;
            report();
        }

        @Override
        public boolean commitText(CharSequence text, int position) {
            boolean done = super.commitText(text, position);
            sync();
            return done;
        }

        @Override
        public boolean setComposingText(CharSequence text, int position) {
            boolean done = super.setComposingText(text, position);
            sync();
            return done;
        }

        @Override
        public boolean finishComposingText() {
            boolean done = super.finishComposingText();
            sync();
            return done;
        }

        @Override
        public boolean deleteSurroundingText(int before, int after) {
            if (before > 0 && getEditable().length() == 0) {
                for (int i = 0; i < before; i++) {
                    nativeKey(KeyEvent.KEYCODE_DEL);
                }
                return true;
            }
            boolean done = super.deleteSurroundingText(before, after);
            sync();
            return done;
        }

        @Override
        public boolean sendKeyEvent(KeyEvent event) {
            if (event.getAction() == KeyEvent.ACTION_DOWN) {
                int code = event.getKeyCode();
                if (code == KeyEvent.KEYCODE_DEL) {
                    if (getEditable().length() > 0) {
                        int end = getEditable().length();
                        getEditable().delete(end - 1, end);
                        sync();
                    } else {
                        nativeKey(KeyEvent.KEYCODE_DEL);
                    }
                    return true;
                }
                if (code == KeyEvent.KEYCODE_ENTER) {
                    nativeKey(KeyEvent.KEYCODE_ENTER);
                    reset();
                    return true;
                }
                int unicode = event.getUnicodeChar();
                if (unicode != 0) {
                    getEditable().append(new String(Character.toChars(unicode)));
                    sync();
                    return true;
                }
            }
            return event.getAction() == KeyEvent.ACTION_UP || super.sendKeyEvent(event);
        }

        @Override
        public boolean performEditorAction(int action) {
            nativeKey(KeyEvent.KEYCODE_ENTER);
            reset();
            return true;
        }
    }
}
