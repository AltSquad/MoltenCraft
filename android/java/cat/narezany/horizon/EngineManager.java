package cat.narezany.horizon;

import android.content.Context;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Locale;

/**
 * Manages versioned native engine libraries ({@code libhorizon.so}) for MoltenCraft.
 *
 * <p>The APK bundles the verified {@code 26.3} engine as {@code libhorizon.so} (loaded by
 * {@link android.app.NativeActivity} via {@code android.app.lib_name}). Additional supported
 * engines (such as {@code 26.4.1}) are downloaded on demand from GitHub Releases into
 * {@code getFilesDir()/engines/<version>/libhorizon.so} with atomic {@code .partial} writes,
 * ELF magic verification, and SHA-256 recording.
 */
final class EngineManager {
    private static final String TAG = "MoltenCraft";
    static final String BUNDLED_VERSION = "26.3";
    static final String ENGINE_26_4_1_VERSION = "26.4.1";
    static final String PENDING_VERSION = ENGINE_26_4_1_VERSION;
    static final String ENGINE_26_4_1_URL =
        "https://github.com/AltSquad/MoltenCraft/releases/download/engine-26.4.1/libhorizon-26.4.1.so";

    private static final int CONNECT_TIMEOUT_MS = 15_000;
    private static final int READ_TIMEOUT_MS = 30_000;
    private static final long MIN_VALID_ENGINE_BYTES = 16L * 1024L * 1024L;
    private static final long PROGRESS_THROTTLE_MS = 120L;
    private static final String USER_AGENT = "MoltenCraft-Android/0.1.11";

    interface ProgressCallback {
        void onProgress(long downloadedBytes, long totalBytes, boolean finished, String error);
    }

    private final Context appContext;
    private final Handler mainHandler = new Handler(Looper.getMainLooper());

    EngineManager(Context context) {
        this.appContext = context.getApplicationContext();
    }

    static boolean isSupportedVersion(String version) {
        return BUNDLED_VERSION.equals(version);
    }

    static String getReleaseUrl(String version) {
        if (isSupportedVersion(version) && ENGINE_26_4_1_VERSION.equals(version)) {
            return ENGINE_26_4_1_URL;
        }
        return null;
    }

    File getEnginesRoot() {
        return new File(appContext.getFilesDir(), "engines");
    }

    File getEngineFile(String version) {
        if (version == null || version.trim().isEmpty()) {
            return null;
        }
        return new File(new File(getEnginesRoot(), version.trim()), "libhorizon.so");
    }

    File getSelectedVersionFile() {
        return new File(getEnginesRoot(), "selected_version.txt");
    }

    File getLoaderStatusFile() {
        return new File(getEnginesRoot(), "loader_status.txt");
    }

    String readLoaderStatus() {
        File f = getLoaderStatusFile();
        if (!f.isFile()) {
            return "";
        }
        try (FileInputStream in = new FileInputStream(f)) {
            byte[] buf = new byte[Math.min((int) f.length(), 2048)];
            int n = in.read(buf);
            if (n <= 0) {
                return "";
            }
            return new String(buf, 0, n, StandardCharsets.UTF_8).trim();
        } catch (IOException e) {
            return "";
        }
    }

    void ensureReadOnlyExecutable(String version) {
        if (isBundled(version)) {
            return;
        }
        File file = getEngineFile(version);
        if (file == null || !file.isFile()) {
            return;
        }
        File parent = file.getParentFile();
        if (parent != null) {
            parent.setReadable(true, false);
            parent.setExecutable(true, false);
        }
        file.setReadOnly();
        try {
            android.system.Os.chmod(file.getAbsolutePath(), 0555);
        } catch (Throwable ignored) {
            file.setReadable(true, false);
            file.setExecutable(true, false);
        }
    }

    void writeSelectedVersion(String version) {
        String clean = (version != null) ? version.trim() : "";
        if (clean.isEmpty() || !isSupportedVersion(clean)) {
            clean = BUNDLED_VERSION;
        }
        File root = getEnginesRoot();
        if (!root.exists() && !root.mkdirs() && !root.isDirectory()) {
            Log.w(TAG, "Could not create engines directory for selected_version.txt");
            return;
        }
        root.setReadable(true, false);
        root.setExecutable(true, false);
        File marker = getSelectedVersionFile();
        File tmp = new File(root, "selected_version.txt.tmp");
        try (FileOutputStream out = new FileOutputStream(tmp)) {
            out.write((clean + "\n").getBytes(StandardCharsets.UTF_8));
            out.flush();
        } catch (IOException e) {
            Log.w(TAG, "Could not write selected_version.txt: " + e.getMessage());
            tmp.delete();
            return;
        }
        if (marker.exists()) {
            marker.delete();
        }
        if (!tmp.renameTo(marker)) {
            tmp.delete();
        }
    }

    File getEngineSha256File(String version) {
        if (version == null || version.trim().isEmpty()) {
            return null;
        }
        return new File(new File(getEnginesRoot(), version.trim()), "libhorizon.so.sha256");
    }

    boolean isBundled(String version) {
        return BUNDLED_VERSION.equals(version);
    }

    /**
     * Returns whether prepared Horizon resources exist on this device for {@code version}.
     */
    boolean hasPreparedResources(String version) {
        if (version == null || version.trim().isEmpty()) {
            return false;
        }
        File resDir = new File(
            new File(new File(appContext.getFilesDir(), ".local"), "horizon-client"),
            version.trim()
        );
        return new File(resDir, "horizon-resources.json").isFile();
    }

    /**
     * Returns whether a version has a verified, loadable engine binary available on this device.
     * For the bundled {@code 26.3} engine, this is always {@code true}. For downloaded engines,
     * requires the version to be supported, have prepared resources, meet minimum size, and have
     * a valid ELF magic header so the loader never boots into a raw "No prepared game files" dead-end.
     */
    boolean hasVerifiedEngine(String version) {
        if (isBundled(version)) {
            return true;
        }
        if (!isSupportedVersion(version) || !hasPreparedResources(version)) {
            return false;
        }
        File file = getEngineFile(version);
        return file != null
            && file.isFile()
            && file.length() >= MIN_VALID_ENGINE_BYTES
            && hasElfHeader(file);
    }

    /** Returns the short status badge shown in the version picker modal. */
    static String getBadgeLabel(String version, boolean engineReady) {
        if (BUNDLED_VERSION.equals(version)) {
            return "COMPATIBLE";
        }
        if (engineReady && isSupportedVersion(version)) {
            return "ENGINE READY";
        }
        return "UNSUPPORTED";
    }

    void downloadEngineAsync(final String version, final ProgressCallback callback) {
        final String urlStr = getReleaseUrl(version);
        if (urlStr == null) {
            if (callback != null) {
                mainHandler.post(() -> callback.onProgress(0L, 0L, true,
                    "No downloadable engine is configured for Minecraft " + version + "."));
            }
            return;
        }
        Thread worker = new Thread(() -> {
            try {
                downloadEngine(version, urlStr, null, (done, total, finished, error) -> {
                    if (callback != null) {
                        mainHandler.post(() -> callback.onProgress(done, total, finished, error));
                    }
                });
            } catch (Exception e) {
                final String msg = (e.getMessage() != null && !e.getMessage().trim().isEmpty())
                    ? e.getMessage().trim()
                    : e.getClass().getSimpleName();
                Log.w(TAG, "Engine download failed for " + version + ": " + msg);
                if (callback != null) {
                    mainHandler.post(() -> callback.onProgress(0L, 0L, true, msg));
                }
            }
        }, "engine-download-" + version);
        worker.start();
    }

    File downloadEngine(String version, String urlStr, String expectedSha256)
        throws IOException, NoSuchAlgorithmException {
        return downloadEngine(version, urlStr, expectedSha256, null);
    }

    /**
     * Downloads a versioned engine {@code .so} into {@code getFilesDir()/engines/<version>/libhorizon.so},
     * verifying both ELF magic bytes and optional expected SHA-256 hex digest before promoting it.
     */
    File downloadEngine(String version, String urlStr, String expectedSha256, ProgressCallback callback)
        throws IOException, NoSuchAlgorithmException {
        if (version == null || version.trim().isEmpty()) {
            throw new IOException("Invalid engine version.");
        }
        File dest = getEngineFile(version);
        File parent = dest.getParentFile();
        if (parent != null && !parent.exists() && !parent.mkdirs() && !parent.isDirectory()) {
            throw new IOException("Could not create engine directory.");
        }
        File part = new File(parent, "libhorizon.so.partial");
        HttpURLConnection conn = null;
        try {
            conn = (HttpURLConnection) new URL(urlStr).openConnection();
            conn.setRequestMethod("GET");
            conn.setConnectTimeout(CONNECT_TIMEOUT_MS);
            conn.setReadTimeout(READ_TIMEOUT_MS);
            conn.setInstanceFollowRedirects(true);
            conn.setRequestProperty("User-Agent", USER_AGENT);
            int code = conn.getResponseCode();
            if (code == 404) {
                throw new IOException("Engine " + version + " release is not published yet (HTTP 404).");
            }
            if (code < 200 || code >= 300) {
                throw new IOException("HTTP " + code + " downloading engine " + version);
            }
            long contentLength = conn.getContentLengthLong();
            MessageDigest sha256 = MessageDigest.getInstance("SHA-256");
            long total = 0L;
            long lastEmit = 0L;
            try (InputStream in = conn.getInputStream();
                 FileOutputStream out = new FileOutputStream(part)) {
                byte[] buf = new byte[32_768];
                int n;
                while ((n = in.read(buf)) != -1) {
                    if (n > 0) {
                        out.write(buf, 0, n);
                        sha256.update(buf, 0, n);
                        total += n;
                        long now = System.currentTimeMillis();
                        if (callback != null && (now - lastEmit >= PROGRESS_THROTTLE_MS)) {
                            lastEmit = now;
                            callback.onProgress(total, contentLength, false, null);
                        }
                    }
                }
                out.flush();
            }
            if (total < MIN_VALID_ENGINE_BYTES || !hasElfHeader(part)) {
                part.delete();
                throw new IOException("Downloaded engine for " + version + " is incomplete or invalid.");
            }
            String actualSha256 = bytesToHex(sha256.digest());
            if (expectedSha256 != null && !expectedSha256.trim().isEmpty()) {
                if (!expectedSha256.trim().toLowerCase(Locale.US).equals(actualSha256)) {
                    part.delete();
                    throw new IOException("SHA-256 mismatch for engine " + version + ".");
                }
            }
            if (dest.exists() && !dest.delete()) {
                part.delete();
                throw new IOException("Could not replace existing engine for " + version + ".");
            }
            if (!part.renameTo(dest)) {
                part.delete();
                throw new IOException("Could not finalize engine for " + version + ".");
            }
            ensureReadOnlyExecutable(version);
            saveSha256(version, actualSha256);
            writeSelectedVersion(version);
            Log.i(TAG, "Downloaded engine " + version + " (" + total + " bytes, sha256=" + actualSha256 + ")");
            if (callback != null) {
                callback.onProgress(total, total, true, null);
            }
            return dest;
        } finally {
            if (conn != null) {
                conn.disconnect();
            }
        }
    }

    private void saveSha256(String version, String sha256Hex) {
        File shaFile = getEngineSha256File(version);
        if (shaFile == null) {
            return;
        }
        try (FileOutputStream out = new FileOutputStream(shaFile)) {
            out.write((sha256Hex + "\n").getBytes(StandardCharsets.UTF_8));
            out.flush();
        } catch (IOException e) {
            Log.w(TAG, "Could not save engine sha256 for " + version + ": " + e.getMessage());
        }
    }

    private static boolean hasElfHeader(File file) {
        byte[] magic = new byte[4];
        try (FileInputStream in = new FileInputStream(file)) {
            int n = in.read(magic);
            return n == 4
                && magic[0] == 0x7F
                && magic[1] == 'E'
                && magic[2] == 'L'
                && magic[3] == 'F';
        } catch (IOException e) {
            return false;
        }
    }

    private static String bytesToHex(byte[] bytes) {
        char[] hex = "0123456789abcdef".toCharArray();
        char[] out = new char[bytes.length * 2];
        for (int i = 0; i < bytes.length; i++) {
            int v = bytes[i] & 0xFF;
            out[i * 2] = hex[v >>> 4];
            out[i * 2 + 1] = hex[v & 0x0F];
        }
        return new String(out);
    }
}
