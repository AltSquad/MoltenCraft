package cat.narezany.horizon;

import android.content.Context;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Locale;

/**
 * Manages versioned native engine libraries ({@code libhorizon.so}) for MoltenCraft.
 *
 * <p>The APK bundles the verified {@code 26.3} engine as {@code libhorizon.so} (loaded by
 * {@link android.app.NativeActivity} via {@code android.app.lib_name}). Future versioned engines
 * (such as {@code 26.4.1}) are downloaded into {@code getFilesDir()/engines/<version>/libhorizon.so}
 * with ELF magic and SHA-256 verification before being marked ready.
 *
 * <p>Note: {@code 26.4.1} is currently marked {@code ENGINE PENDING} because upstream Horizon
 * {@code fbf1ec3} has not yet wired {@code with_android_app} / {@code wgpu} into the standalone
 * Android {@code cdylib}.
 */
final class EngineManager {
    static final String BUNDLED_VERSION = "26.3";
    static final String PENDING_VERSION = "26.4.1";

    private static final int CONNECT_TIMEOUT_MS = 15_000;
    private static final int READ_TIMEOUT_MS = 30_000;
    private static final long MIN_VALID_ENGINE_BYTES = 16L * 1024L * 1024L;
    private static final String USER_AGENT = "MoltenCraft-Android/0.1.5";

    private final Context appContext;

    EngineManager(Context context) {
        this.appContext = context.getApplicationContext();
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

    boolean isBundled(String version) {
        return BUNDLED_VERSION.equals(version);
    }

    /**
     * Returns whether a version has a verified, loadable engine binary available on this device.
     * For the bundled {@code 26.3} engine, this is always {@code true}. For downloaded engines,
     * checks existence, minimum sanity size, and ELF magic header.
     */
    boolean hasVerifiedEngine(String version) {
        if (isBundled(version)) {
            return true;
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
        if (engineReady) {
            return "ENGINE READY";
        }
        if (PENDING_VERSION.equals(version)) {
            return "ENGINE PENDING";
        }
        return "UNSUPPORTED";
    }

    /**
     * Downloads a versioned engine {@code .so} into {@code getFilesDir()/engines/<version>/libhorizon.so},
     * verifying both ELF magic bytes and the expected SHA-256 hex digest before promoting it.
     */
    File downloadEngine(String version, String urlStr, String expectedSha256)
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
            if (code < 200 || code >= 300) {
                throw new IOException("HTTP " + code + " downloading engine " + version);
            }
            MessageDigest sha256 = MessageDigest.getInstance("SHA-256");
            long total = 0L;
            try (InputStream in = conn.getInputStream();
                 FileOutputStream out = new FileOutputStream(part)) {
                byte[] buf = new byte[32_768];
                int n;
                while ((n = in.read(buf)) != -1) {
                    if (n > 0) {
                        out.write(buf, 0, n);
                        sha256.update(buf, 0, n);
                        total += n;
                    }
                }
                out.flush();
            }
            if (total < MIN_VALID_ENGINE_BYTES || !hasElfHeader(part)) {
                part.delete();
                throw new IOException("Downloaded engine for " + version + " is incomplete or invalid.");
            }
            if (expectedSha256 != null && !expectedSha256.trim().isEmpty()) {
                String actual = bytesToHex(sha256.digest());
                if (!expectedSha256.trim().toLowerCase(Locale.US).equals(actual)) {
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
            return dest;
        } finally {
            if (conn != null) {
                conn.disconnect();
            }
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
