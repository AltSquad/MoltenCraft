package cat.narezany.horizon;

import android.content.Context;
import android.content.SharedPreferences;
import android.net.ConnectivityManager;
import android.net.Network;
import android.net.NetworkCapabilities;
import android.os.Handler;
import android.os.Looper;
import java.io.ByteArrayOutputStream;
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
import java.util.ArrayList;
import java.util.HashSet;
import java.util.Iterator;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Built-in official Mojang version manifest fetcher and downloader for MoltenCraft on Android.
 *
 * <p>No Mojang game files are bundled in the APK or repository. Downloads go straight from
 * Mojang's official servers ({@code piston-meta.mojang.com} and
 * {@code resources.download.minecraft.net}) into {@code getFilesDir()/minecraft/}, matching the
 * exact directory layout expected by {@code crates/horizon-client/src/android_setup.rs}.
 */
final class MojangDownloader {
    static final String SUPPORTED_VERSION = "26.3";
    static final String MANIFEST_URL =
        "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
    private static final String OBJECTS_BASE_URL = "https://resources.download.minecraft.net";
    private static final String PREFS_NAME = "moltencraft_launcher";
    private static final String PREF_SELECTED_VERSION = "selected_version";
    private static final String PREF_SOURCE_MODE = "source_mode";
    static final String SOURCE_ONLINE = "online";
    static final String SOURCE_LOCAL = "local";
    private static final String USER_AGENT = "MoltenCraft-Android/0.1.11";

    private static final int CONNECT_TIMEOUT_MS = 15_000;
    private static final int READ_TIMEOUT_MS = 30_000;
    private static final int MAX_RETRIES = 3;
    private static final String PINNED_26_3_MANIFEST_SHA1 =
        "11f1aefe473eefba0af62e3286c33b692807b2eb";
    private static final String PINNED_26_3_MANIFEST_URL =
        "https://piston-meta.mojang.com/v1/packages/"
            + PINNED_26_3_MANIFEST_SHA1 + "/26.3.json";
    private static final String PINNED_26_4_1_MANIFEST_SHA1 =
        "2e78ccd27d8b41f8450ba452a9d47689ee544578";
    private static final String PINNED_26_4_1_MANIFEST_URL =
        "https://piston-meta.mojang.com/v1/packages/"
            + PINNED_26_4_1_MANIFEST_SHA1 + "/26.4.1.json";

    private static final int LIB_THREADS = 8;
    private static final int ASSET_THREADS = 20;
    private static final long PROGRESS_THROTTLE_MS = 100L;

    static {
        try {
            System.setProperty("http.keepAlive", "true");
            System.setProperty("http.maxConnections", "24");
        } catch (SecurityException ignored) {
            // Keep platform defaults.
        }
    }

    static final class VersionEntry {
        final String id;
        final String type;
        final String url;
        final String sha1;
        final String releaseDate;
        final boolean compatible;

        VersionEntry(
            String id,
            String type,
            String url,
            String sha1,
            String releaseDate,
            boolean compatible
        ) {
            this.id = id;
            this.type = type != null ? type : "release";
            this.url = url;
            this.sha1 = sha1 != null ? sha1.toLowerCase(Locale.US) : "";
            this.releaseDate = releaseDate != null ? releaseDate : "";
            this.compatible = compatible;
        }
    }

    static final class ManifestResult {
        final String latestRelease;
        final String latestSnapshot;
        final List<VersionEntry> versions;

        ManifestResult(
            String latestRelease,
            String latestSnapshot,
            List<VersionEntry> versions
        ) {
            this.latestRelease = latestRelease;
            this.latestSnapshot = latestSnapshot;
            this.versions = versions;
        }
    }

    static final class Progress {
        final String stage;
        final int doneFiles;
        final int totalFiles;
        final long doneBytes;
        final long totalBytes;
        final long bytesPerSec;
        final String currentFile;
        final boolean finished;
        final boolean cancelled;
        final String error;
        final int overallPercent;

        Progress(
            String stage,
            int doneFiles,
            int totalFiles,
            long doneBytes,
            long totalBytes,
            long bytesPerSec,
            String currentFile,
            boolean finished,
            boolean cancelled,
            String error
        ) {
            this(stage, doneFiles, totalFiles, doneBytes, totalBytes, bytesPerSec,
                currentFile, finished, cancelled, error, -1);
        }

        Progress(
            String stage,
            int doneFiles,
            int totalFiles,
            long doneBytes,
            long totalBytes,
            long bytesPerSec,
            String currentFile,
            boolean finished,
            boolean cancelled,
            String error,
            int overallPercent
        ) {
            this.stage = stage != null ? stage : "";
            this.doneFiles = Math.max(0, doneFiles);
            this.totalFiles = Math.max(0, totalFiles);
            this.doneBytes = Math.max(0L, doneBytes);
            this.totalBytes = Math.max(0L, totalBytes);
            this.bytesPerSec = Math.max(0L, bytesPerSec);
            this.currentFile = currentFile != null ? currentFile : "";
            this.finished = finished;
            this.cancelled = cancelled;
            this.error = error;
            this.overallPercent = overallPercent;
        }
    }

    interface ManifestCallback {
        void onResult(ManifestResult manifest);
        void onError(String errorMessage);
    }

    interface DownloadCallback {
        void onProgress(Progress progress);
    }

    private static final class DownloadItem {
        final String url;
        final String sha1;
        final long size;
        final File target;
        final String label;

        DownloadItem(String url, String sha1, long size, File target, String label) {
            this.url = url;
            this.sha1 = sha1 != null ? sha1.toLowerCase(Locale.US) : "";
            this.size = size;
            this.target = target;
            this.label = label;
        }
    }

    private final Context appContext;
    private final Handler mainHandler = new Handler(Looper.getMainLooper());
    private final AtomicBoolean cancelled = new AtomicBoolean(false);
    private volatile boolean running;
    private volatile ManifestResult cachedManifest;
    private Thread activeThread;
    private volatile ExecutorService activePool;

    MojangDownloader(Context context) {
        this.appContext = context.getApplicationContext();
    }

    File getMinecraftDir() {
        return new File(appContext.getFilesDir(), "minecraft");
    }

    String getSelectedVersion() {
        SharedPreferences prefs = appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
        String saved = prefs.getString(PREF_SELECTED_VERSION, SUPPORTED_VERSION);
        return (saved != null && !saved.trim().isEmpty()) ? saved.trim() : SUPPORTED_VERSION;
    }

    void setSelectedVersion(String versionId) {
        if (versionId == null || versionId.trim().isEmpty()) {
            return;
        }
        SharedPreferences prefs = appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
        String clean = versionId.trim();
        prefs.edit().putString(PREF_SELECTED_VERSION, clean).apply();
        new EngineManager(appContext).writeSelectedVersion(clean);
    }

    String getSourceMode() {
        SharedPreferences prefs = appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
        String saved = prefs.getString(PREF_SOURCE_MODE, SOURCE_ONLINE);
        return SOURCE_LOCAL.equals(saved) ? SOURCE_LOCAL : SOURCE_ONLINE;
    }

    boolean isLocalMode() {
        return SOURCE_LOCAL.equals(getSourceMode());
    }

    void setSourceMode(String mode) {
        String clean = SOURCE_LOCAL.equals(mode) ? SOURCE_LOCAL : SOURCE_ONLINE;
        SharedPreferences prefs = appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
        prefs.edit().putString(PREF_SOURCE_MODE, clean).apply();
    }

    private final AtomicInteger lastOverallPercent = new AtomicInteger(0);

    private int mapOverallPercent(Progress p) {
        if (p.finished) {
            lastOverallPercent.set(100);
            return 100;
        }
        if (p.cancelled || (p.error != null && !p.error.isEmpty())) {
            return lastOverallPercent.get();
        }
        float stageFrac = 0f;
        if (p.totalBytes > 0L) {
            stageFrac = Math.min(1f, Math.max(0f, (float) p.doneBytes / (float) p.totalBytes));
        } else if (p.totalFiles > 0) {
            stageFrac = Math.min(1f, Math.max(0f, (float) p.doneFiles / (float) p.totalFiles));
        }
        float start;
        float end;
        if ("Engine".equals(p.stage)) {
            start = 0f; end = 25f;
        } else if ("Manifest".equals(p.stage)) {
            start = 25f; end = 26f;
        } else if ("Client JAR".equals(p.stage)) {
            start = 26f; end = 38f;
        } else if ("Libraries".equals(p.stage)) {
            start = 38f; end = 48f;
        } else if ("Asset Index".equals(p.stage)) {
            start = 48f; end = 49f;
        } else if ("Assets".equals(p.stage)) {
            start = 49f; end = 99f;
        } else if ("Verifying".equals(p.stage)) {
            start = 99f; end = 100f;
        } else if ("Complete".equals(p.stage)) {
            start = 100f; end = 100f;
        } else {
            return lastOverallPercent.get();
        }
        int computed = Math.min(100, Math.max(0, Math.round(start + (end - start) * stageFrac)));
        while (true) {
            int cur = lastOverallPercent.get();
            if (computed <= cur) {
                return cur;
            }
            if (lastOverallPercent.compareAndSet(cur, computed)) {
                return computed;
            }
        }
    }

    boolean hasVersionFiles(String versionId) {
        if (versionId == null || versionId.trim().isEmpty()) {
            return false;
        }
        File versionDir = new File(new File(getMinecraftDir(), "versions"), versionId);
        File jsonFile = new File(versionDir, versionId + ".json");
        File jarFile = new File(versionDir, versionId + ".jar");
        return jsonFile.isFile() && jsonFile.length() > 0 && jarFile.isFile() && jarFile.length() > 0;
    }

    boolean isRunning() {
        return running;
    }

    void cancel() {
        cancelled.set(true);
        ExecutorService pool = activePool;
        if (pool != null) {
            pool.shutdownNow();
        }
        Thread t = activeThread;
        if (t != null) {
            t.interrupt();
        }
    }

    void fetchManifestAsync(final ManifestCallback callback) {
        ManifestResult cached = cachedManifest;
        if (cached != null) {
            mainHandler.post(() -> callback.onResult(cached));
            return;
        }
        Thread worker = new Thread(() -> {
            if (!isNetworkAvailable()) {
                postManifestError(callback, "No internet connection. Connect to Wi-Fi or mobile data and try again.");
                return;
            }
            try {
                byte[] body = httpGetBytesWithRetry(MANIFEST_URL, new AtomicBoolean(false));
                ManifestResult parsed = parseManifest(new String(body, StandardCharsets.UTF_8));
                cachedManifest = parsed;
                mainHandler.post(() -> callback.onResult(parsed));
            } catch (Exception e) {
                postManifestError(callback, friendlyError("Could not load Mojang version list", e));
            }
        }, "mojang-manifest");
        worker.start();
    }

    void startDownloadAsync(final VersionEntry selectedEntry, final String versionId, final DownloadCallback callback) {
        if (running) {
            return;
        }
        final String targetVersion = (versionId != null && !versionId.trim().isEmpty())
            ? versionId.trim()
            : SUPPORTED_VERSION;
        if (!EngineManager.isSupportedVersion(targetVersion)) {
            emitFinal(callback, "Error", 0, 0, 0L, 0L, "", false,
                "Minecraft " + targetVersion + " is not supported by MoltenCraft.");
            return;
        }
        cancelled.set(false);
        lastOverallPercent.set(0);
        running = true;

        final AtomicLong lastEmitMs = new AtomicLong(0L);
        activeThread = new Thread(() -> {
            try {
                if (!isNetworkAvailable()) {
                    emitFinal(callback, "Error", 0, 0, 0L, 0L, "", false,
                        "No internet connection. Check your network and tap Retry.");
                    return;
                }
                runDownload(selectedEntry, targetVersion, callback, lastEmitMs);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                emitFinal(callback, "Cancelled", 0, 0, 0L, 0L, "", true, null);
            } catch (Exception e) {
                if (cancelled.get()) {
                    emitFinal(callback, "Cancelled", 0, 0, 0L, 0L, "", true, null);
                } else {
                    emitFinal(callback, "Error", 0, 0, 0L, 0L, "", false,
                        friendlyError("Download failed", e));
                }
            } finally {
                activePool = null;
                activeThread = null;
                running = false;
            }
        }, "mojang-download");
        activeThread.start();
    }

    private void runDownload(
        VersionEntry entryArg,
        String versionId,
        DownloadCallback callback,
        AtomicLong lastEmitMs
    ) throws Exception {
        File mcDir = getMinecraftDir();
        if (!mcDir.exists() && !mcDir.mkdirs() && !mcDir.isDirectory()) {
            throw new IOException("Could not create Minecraft storage folder.");
        }

        // Stage 0: Download versioned native engine if required (e.g. 26.4.1)
        EngineManager engineManager = new EngineManager(appContext);
        if (!engineManager.hasVerifiedEngine(versionId)) {
            String engineUrl = EngineManager.getReleaseUrl(versionId);
            if (engineUrl == null) {
                throw new IOException("No engine download URL configured for " + versionId + ".");
            }
            emitThrottled(callback, lastEmitMs, true,
                new Progress("Engine", 0, 100, 0L, 0L, 0L, "libhorizon-" + versionId + ".so", false, false, null));
            try {
                engineManager.downloadEngine(versionId, engineUrl, null, (done, total, finished, err) -> {
                    if (err != null) {
                        return;
                    }
                    int pct = (total > 0L) ? (int) Math.min(100L, (done * 100L) / total) : 0;
                    emitThrottled(callback, lastEmitMs, finished,
                        new Progress("Engine", pct, 100, done, Math.max(0L, total), 0L,
                            "libhorizon-" + versionId + ".so", false, false, null));
                });
            } catch (java.security.NoSuchAlgorithmException e) {
                throw new IOException("SHA-256 algorithm unavailable.", e);
            }
            checkCancelled();
        }

        // Stage 1: Manifest
        emitThrottled(callback, lastEmitMs, true,
            new Progress("Manifest", 0, 0, 0L, 0L, 0L, "version_manifest_v2.json", false, false, null));

        VersionEntry entry = entryArg;
        if (entry == null || !versionId.equals(entry.id) || entry.url == null || entry.url.isEmpty()) {
            ManifestResult manifest = cachedManifest;
            if (manifest == null) {
                byte[] manifestBytes = httpGetBytesWithRetry(MANIFEST_URL, cancelled);
                manifest = parseManifest(new String(manifestBytes, StandardCharsets.UTF_8));
                cachedManifest = manifest;
            }
            for (VersionEntry v : manifest.versions) {
                if (versionId.equals(v.id)) {
                    entry = v;
                    break;
                }
            }
        }
        checkCancelled();
        if (entry == null || entry.url == null || entry.url.isEmpty()) {
            throw new IOException("Version " + versionId + " was not found in Mojang's manifest.");
        }

        // Stage 2: Version JSON (always raw untouched bytes; pin 26.3 to Horizon's known sha1)
        File versionDir = new File(new File(mcDir, "versions"), versionId);
        File versionJsonFile = new File(versionDir, versionId + ".json");
        boolean isPinned263 = SUPPORTED_VERSION.equals(versionId);
        boolean isPinned2641 = EngineManager.ENGINE_26_4_1_VERSION.equals(versionId);
        String targetJsonUrl = isPinned263
            ? PINNED_26_3_MANIFEST_URL
            : (isPinned2641 ? PINNED_26_4_1_MANIFEST_URL : entry.url);
        String targetJsonSha1 = isPinned263
            ? PINNED_26_3_MANIFEST_SHA1
            : (isPinned2641 ? PINNED_26_4_1_MANIFEST_SHA1 : entry.sha1);
        emitThrottled(callback, lastEmitMs, true,
            new Progress("Manifest", 0, 1, 0L, 0L, 0L, versionId + ".json", false, false, null));

        byte[] rawVersionJsonBytes;
        if (!isValidFile(versionJsonFile, -1L, targetJsonSha1)) {
            rawVersionJsonBytes = httpGetBytesWithRetry(targetJsonUrl, cancelled);
            if (!targetJsonSha1.isEmpty()) {
                String actual = sha1Hex(rawVersionJsonBytes);
                if (!targetJsonSha1.equals(actual)) {
                    throw new IOException("Version JSON checksum mismatch for " + versionId);
                }
            }
            writeAtomic(versionJsonFile, rawVersionJsonBytes);
        } else {
            rawVersionJsonBytes = readFileBytes(versionJsonFile);
        }
        // Also mirror identical raw bytes to .local/minecraft/<version>/manifest.json for horizon_prepare.
        File localManifestFile = new File(
            new File(new File(appContext.getFilesDir(), ".local"), "minecraft/" + versionId),
            "manifest.json"
        );
        if (!isValidFile(localManifestFile, rawVersionJsonBytes.length, targetJsonSha1)) {
            writeAtomic(localManifestFile, rawVersionJsonBytes);
        }
        checkCancelled();

        JSONObject versionJson = new JSONObject(readFileString(versionJsonFile));
        JSONObject downloadsObj = versionJson.optJSONObject("downloads");
        if (downloadsObj == null) {
            throw new IOException("Version JSON has no downloads section.");
        }

        // Stage 3: Client JAR (+ Server JAR when present for resource export)
        JSONObject clientDl = downloadsObj.optJSONObject("client");
        if (clientDl == null) {
            throw new IOException("Version JSON has no client JAR entry.");
        }
        List<DownloadItem> jarItems = new ArrayList<>();
        File clientJar = new File(versionDir, versionId + ".jar");
        jarItems.add(new DownloadItem(
            clientDl.getString("url"),
            clientDl.optString("sha1", ""),
            clientDl.optLong("size", -1L),
            clientJar,
            versionId + ".jar"
        ));
        JSONObject serverDl = downloadsObj.optJSONObject("server");
        if (serverDl != null && serverDl.has("url")) {
            jarItems.add(new DownloadItem(
                serverDl.getString("url"),
                serverDl.optString("sha1", ""),
                serverDl.optLong("size", -1L),
                new File(mcDir, "server.jar"),
                "server.jar"
            ));
        }
        downloadBatch("Client JAR", jarItems, Math.min(2, jarItems.size()), callback, lastEmitMs);
        checkCancelled();

        // Stage 4: Libraries (Linux/Android rules evaluated)
        JSONArray libraries = versionJson.optJSONArray("libraries");
        List<DownloadItem> libItems = new ArrayList<>();
        File libsRoot = new File(mcDir, "libraries");
        if (libraries != null) {
            for (int i = 0; i < libraries.length(); i++) {
                JSONObject lib = libraries.optJSONObject(i);
                if (lib == null || !isLibraryAllowedForLinux(lib)) {
                    continue;
                }
                JSONObject libDownloads = lib.optJSONObject("downloads");
                if (libDownloads == null) {
                    continue;
                }
                JSONObject artifact = libDownloads.optJSONObject("artifact");
                if (artifact == null || !artifact.has("url") || !artifact.has("path")) {
                    continue;
                }
                String relPath = sanitizeRelativePath(artifact.getString("path"));
                if (relPath == null) {
                    continue;
                }
                File target = new File(libsRoot, relPath);
                libItems.add(new DownloadItem(
                    artifact.getString("url"),
                    artifact.optString("sha1", ""),
                    artifact.optLong("size", -1L),
                    target,
                    fileNameOnly(relPath)
                ));
            }
        }
        if (!libItems.isEmpty()) {
            downloadBatch("Libraries", libItems, LIB_THREADS, callback, lastEmitMs);
            checkCancelled();
        }

        // Stage 5: Asset Index
        JSONObject assetIndexObj = versionJson.optJSONObject("assetIndex");
        if (assetIndexObj != null && assetIndexObj.has("url") && assetIndexObj.has("id")) {
            String indexId = sanitizeRelativePath(assetIndexObj.getString("id") + ".json");
            if (indexId == null) {
                throw new IOException("Unsafe asset index id in version JSON.");
            }
            File indexFile = new File(new File(new File(mcDir, "assets"), "indexes"), indexId);
            List<DownloadItem> indexList = new ArrayList<>();
            indexList.add(new DownloadItem(
                assetIndexObj.getString("url"),
                assetIndexObj.optString("sha1", ""),
                assetIndexObj.optLong("size", -1L),
                indexFile,
                indexId
            ));
            downloadBatch("Asset Index", indexList, 1, callback, lastEmitMs);
            checkCancelled();

            // Stage 6: Assets from resources.download.minecraft.net/<hash[:2]>/<hash>
            JSONObject indexJson = new JSONObject(readFileString(indexFile));
            JSONObject objectsObj = indexJson.optJSONObject("objects");
            if (objectsObj != null) {
                File objectsRoot = new File(new File(mcDir, "assets"), "objects");
                List<DownloadItem> assetItems = new ArrayList<>();
                Set<String> seenHashes = new HashSet<>();
                Iterator<String> keys = objectsObj.keys();
                while (keys.hasNext()) {
                    String key = keys.next();
                    JSONObject obj = objectsObj.optJSONObject(key);
                    if (obj == null) {
                        continue;
                    }
                    String hash = obj.optString("hash", "").toLowerCase(Locale.US);
                    if (!isValidSha1Hex(hash) || !seenHashes.add(hash)) {
                        continue;
                    }
                    long size = obj.optLong("size", -1L);
                    String prefix = hash.substring(0, 2);
                    String rel = prefix + "/" + hash;
                    File target = new File(objectsRoot, rel);
                    assetItems.add(new DownloadItem(
                        OBJECTS_BASE_URL + "/" + rel,
                        hash,
                        size,
                        target,
                        fileNameOnly(key)
                    ));
                }
                if (!assetItems.isEmpty()) {
                    downloadBatch("Assets", assetItems, ASSET_THREADS, callback, lastEmitMs);
                    checkCancelled();
                }
            }
        }

        // Stage 7: Final quick check
        emitThrottled(callback, lastEmitMs, true,
            new Progress("Verifying", 1, 1, 0L, 0L, 0L, versionId + ".jar", false, false, null));
        if (!hasVersionFiles(versionId)) {
            throw new IOException("Downloaded files failed final verification.");
        }
        emitFinal(callback, "Complete", 1, 1, 0L, 0L, versionId, false, null);
    }

    private void downloadBatch(
        final String stage,
        final List<DownloadItem> items,
        int threads,
        final DownloadCallback callback,
        final AtomicLong lastEmitMs
    ) throws Exception {
        final int totalFiles = items.size();
        long knownTotalBytes = 0L;
        for (DownloadItem item : items) {
            if (item.size > 0L) {
                knownTotalBytes += item.size;
            }
        }
        final long totalBytes = knownTotalBytes;
        final AtomicInteger doneFiles = new AtomicInteger(0);
        final AtomicLong doneBytes = new AtomicLong(0L);
        final AtomicLong networkBytes = new AtomicLong(0L);
        final long batchStartMs = System.currentTimeMillis();
        final AtomicBoolean failed = new AtomicBoolean(false);
        final java.util.concurrent.atomic.AtomicReference<Exception> firstError =
            new java.util.concurrent.atomic.AtomicReference<>();

        emitThrottled(callback, lastEmitMs, true,
            new Progress(stage, 0, totalFiles, 0L, totalBytes, 0L,
                items.get(0).label, false, false, null));

        int poolSize = Math.max(1, Math.min(threads, totalFiles));
        ExecutorService pool = Executors.newFixedThreadPool(poolSize);
        activePool = pool;
        List<Future<?>> futures = new ArrayList<>(totalFiles);
        try {
            for (final DownloadItem item : items) {
                futures.add(pool.submit(() -> {
                    if (cancelled.get() || failed.get()) {
                        return;
                    }
                    try {
                        boolean alreadyValid = ("Assets".equals(stage) && item.size > 0L)
                            ? (item.target.isFile() && item.target.length() == item.size)
                            : isValidFile(item.target, item.size, item.sha1);
                        if (alreadyValid) {
                            long skippedSize = item.size > 0L ? item.size : item.target.length();
                            long curBytes = doneBytes.addAndGet(skippedSize);
                            int curFiles = doneFiles.incrementAndGet();
                            long bps = computeSpeed(networkBytes.get(), batchStartMs);
                            emitThrottled(callback, lastEmitMs, false,
                                new Progress(stage, curFiles, totalFiles, curBytes, totalBytes, bps,
                                    item.label, false, false, null));
                            return;
                        }
                        downloadFileWithRetry(item, stage, totalFiles, totalBytes, doneFiles, doneBytes,
                            networkBytes, batchStartMs, callback, lastEmitMs);
                    } catch (Exception e) {
                        if (!cancelled.get()) {
                            firstError.compareAndSet(null, e);
                            failed.set(true);
                        }
                    }
                }));
            }
            for (Future<?> f : futures) {
                if (cancelled.get()) {
                    throw new InterruptedException("Cancelled");
                }
                try {
                    f.get();
                } catch (java.util.concurrent.ExecutionException ee) {
                    Throwable cause = ee.getCause();
                    if (cause instanceof Exception) {
                        firstError.compareAndSet(null, (Exception) cause);
                    } else {
                        firstError.compareAndSet(null, new IOException(String.valueOf(cause)));
                    }
                    failed.set(true);
                }
            }
        } finally {
            pool.shutdownNow();
            try {
                pool.awaitTermination(2, TimeUnit.SECONDS);
            } catch (InterruptedException ignored) {
                Thread.currentThread().interrupt();
            }
            activePool = null;
        }
        checkCancelled();
        Exception err = firstError.get();
        if (err != null) {
            throw err;
        }
        emitThrottled(callback, lastEmitMs, true,
            new Progress(stage, totalFiles, totalFiles, Math.max(doneBytes.get(), totalBytes), totalBytes,
                computeSpeed(networkBytes.get(), batchStartMs), "", false, false, null));
    }

    private void downloadFileWithRetry(
        DownloadItem item,
        String stage,
        int totalFiles,
        long totalBytes,
        AtomicInteger doneFiles,
        AtomicLong doneBytes,
        AtomicLong networkBytes,
        long batchStartMs,
        DownloadCallback callback,
        AtomicLong lastEmitMs
    ) throws Exception {
        File parent = item.target.getParentFile();
        if (parent != null && !parent.exists() && !parent.mkdirs() && !parent.isDirectory()) {
            throw new IOException("Could not create folder: " + parent.getName());
        }
        File partFile = new File(item.target.getParentFile(), item.target.getName() + ".partial");
        Exception lastErr = null;
        for (int attempt = 1; attempt <= MAX_RETRIES; attempt++) {
            checkCancelled();
            long attemptBytes = 0L;
            HttpURLConnection conn = null;
            try {
                conn = openGet(item.url);
                int code = conn.getResponseCode();
                if (code < 200 || code >= 300) {
                    throw new IOException("HTTP " + code + " downloading " + item.label);
                }
                MessageDigest digest = MessageDigest.getInstance("SHA-1");
                try (InputStream in = conn.getInputStream();
                     FileOutputStream out = new FileOutputStream(partFile)) {
                    byte[] buffer = new byte[32_768];
                    int n;
                    while ((n = in.read(buffer)) != -1) {
                        checkCancelled();
                        if (n > 0) {
                            out.write(buffer, 0, n);
                            digest.update(buffer, 0, n);
                            attemptBytes += n;
                            long curDoneBytes = doneBytes.addAndGet(n);
                            long curNetBytes = networkBytes.addAndGet(n);
                            long bps = computeSpeed(curNetBytes, batchStartMs);
                            emitThrottled(callback, lastEmitMs, false,
                                new Progress(stage, doneFiles.get(), totalFiles, curDoneBytes,
                                    totalBytes, bps, item.label, false, false, null));
                        }
                    }
                    out.flush();
                }
                if (item.size > 0L && partFile.length() != item.size) {
                    throw new IOException("Size mismatch for " + item.label);
                }
                if (!item.sha1.isEmpty()) {
                    String actual = bytesToHex(digest.digest());
                    if (!item.sha1.equals(actual)) {
                        throw new IOException("SHA-1 checksum mismatch for " + item.label);
                    }
                }
                replaceFile(partFile, item.target);
                int curFiles = doneFiles.incrementAndGet();
                emitThrottled(callback, lastEmitMs, false,
                    new Progress(stage, curFiles, totalFiles, doneBytes.get(), totalBytes,
                        computeSpeed(networkBytes.get(), batchStartMs),
                        item.label, false, false, null));
                return;
            } catch (InterruptedException ie) {
                partFile.delete();
                throw ie;
            } catch (Exception e) {
                if (attemptBytes > 0L) {
                    doneBytes.addAndGet(-attemptBytes);
                    networkBytes.addAndGet(-attemptBytes);
                }
                partFile.delete();
                lastErr = e;
                if (cancelled.get()) {
                    throw new InterruptedException("Cancelled");
                }
                if (attempt < MAX_RETRIES) {
                    long backoffMs = attempt == 1 ? 400L : (attempt == 2 ? 1000L : 2000L);
                    Thread.sleep(backoffMs);
                }
            } finally {
                if (conn != null) {
                    conn.disconnect();
                }
            }
        }
        throw lastErr != null ? lastErr : new IOException("Failed to download " + item.label);
    }

    private void checkCancelled() throws InterruptedException {
        if (cancelled.get() || Thread.currentThread().isInterrupted()) {
            throw new InterruptedException("Cancelled");
        }
    }

    private static long computeSpeed(long netBytes, long startMs) {
        long elapsedMs = Math.max(250L, System.currentTimeMillis() - startMs);
        return (netBytes * 1000L) / elapsedMs;
    }

    private void emitThrottled(
        DownloadCallback callback,
        AtomicLong lastEmitMs,
        boolean force,
        Progress progress
    ) {
        long now = System.currentTimeMillis();
        long prev = lastEmitMs.get();
        if (!force && (now - prev) < PROGRESS_THROTTLE_MS) {
            return;
        }
        if (force || lastEmitMs.compareAndSet(prev, now)) {
            int overall = mapOverallPercent(progress);
            final Progress unified = new Progress(
                progress.stage,
                progress.doneFiles,
                progress.totalFiles,
                progress.doneBytes,
                progress.totalBytes,
                progress.bytesPerSec,
                progress.currentFile,
                progress.finished,
                progress.cancelled,
                progress.error,
                overall
            );
            mainHandler.post(() -> callback.onProgress(unified));
        }
    }

    private void emitFinal(
        DownloadCallback callback,
        String stage,
        int doneFiles,
        int totalFiles,
        long doneBytes,
        long totalBytes,
        String currentFile,
        boolean wasCancelled,
        String error
    ) {
        int overall = (!wasCancelled && error == null) ? 100 : lastOverallPercent.get();
        Progress p = new Progress(stage, doneFiles, totalFiles, doneBytes, totalBytes, 0L,
            currentFile, !wasCancelled && error == null, wasCancelled, error, overall);
        mainHandler.post(() -> callback.onProgress(p));
    }

    private void postManifestError(ManifestCallback callback, String msg) {
        mainHandler.post(() -> callback.onError(msg));
    }

    private boolean isNetworkAvailable() {
        try {
            ConnectivityManager cm = (ConnectivityManager) appContext
                .getSystemService(Context.CONNECTIVITY_SERVICE);
            if (cm == null) {
                return true;
            }
            Network net = cm.getActiveNetwork();
            if (net == null) {
                return false;
            }
            NetworkCapabilities caps = cm.getNetworkCapabilities(net);
            return caps != null && caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET);
        } catch (RuntimeException e) {
            return true;
        }
    }

    static ManifestResult parseManifest(String jsonText) throws JSONException {
        JSONObject root = new JSONObject(jsonText);
        JSONObject latest = root.optJSONObject("latest");
        String latestRelease = latest != null ? latest.optString("release", SUPPORTED_VERSION) : SUPPORTED_VERSION;
        String latestSnapshot = latest != null ? latest.optString("snapshot", SUPPORTED_VERSION) : SUPPORTED_VERSION;
        JSONArray arr = root.getJSONArray("versions");
        List<VersionEntry> versions = new ArrayList<>(arr.length());
        for (int i = 0; i < arr.length(); i++) {
            JSONObject v = arr.optJSONObject(i);
            if (v == null) {
                continue;
            }
            String id = v.optString("id", "");
            String url = v.optString("url", "");
            if (id.isEmpty() || url.isEmpty()) {
                continue;
            }
            String type = v.optString("type", "release");
            String sha1 = v.optString("sha1", "");
            String releaseTime = v.optString("releaseTime", "");
            String releaseDate = releaseTime.length() >= 10 ? releaseTime.substring(0, 10) : releaseTime;
            boolean compatible = SUPPORTED_VERSION.equals(id);
            versions.add(new VersionEntry(id, type, url, sha1, releaseDate, compatible));
        }
        return new ManifestResult(latestRelease, latestSnapshot, versions);
    }

    /**
     * Evaluates Mojang library {@code rules} for Linux (Android runs the Linux Java libraries).
     * Mirrors {@code crates/horizon-client/src/android_download.rs#allowed}: last matching rule wins.
     */
    static boolean isLibraryAllowedForLinux(JSONObject library) {
        JSONArray rules = library.optJSONArray("rules");
        if (rules == null || rules.length() == 0) {
            return true;
        }
        String lastAction = null;
        for (int i = 0; i < rules.length(); i++) {
            JSONObject rule = rules.optJSONObject(i);
            if (rule == null) {
                continue;
            }
            JSONObject os = rule.optJSONObject("os");
            String osName = os != null ? os.optString("name", "") : "";
            if (osName.isEmpty() || "linux".equals(osName)) {
                lastAction = rule.optString("action", "");
            }
        }
        return "allow".equals(lastAction);
    }

    static String sanitizeRelativePath(String path) {
        if (path == null || path.isEmpty() || path.contains("\\") || path.startsWith("/")) {
            return null;
        }
        String[] parts = path.split("/");
        StringBuilder sb = new StringBuilder(path.length());
        for (String part : parts) {
            if (part.isEmpty() || ".".equals(part) || "..".equals(part)) {
                return null;
            }
            if (sb.length() > 0) {
                sb.append('/');
            }
            sb.append(part);
        }
        return sb.length() > 0 ? sb.toString() : null;
    }

    private static String fileNameOnly(String path) {
        if (path == null) {
            return "";
        }
        int slash = path.lastIndexOf('/');
        return slash >= 0 ? path.substring(slash + 1) : path;
    }

    private static boolean isValidSha1Hex(String value) {
        if (value == null || value.length() != 40) {
            return false;
        }
        for (int i = 0; i < 40; i++) {
            char c = value.charAt(i);
            boolean hex = (c >= '0' && c <= '9') || (c >= 'a' && c <= 'f');
            if (!hex) {
                return false;
            }
        }
        return true;
    }

    private static boolean isValidFile(File file, long expectedSize, String expectedSha1) {
        if (file == null || !file.isFile()) {
            return false;
        }
        if (expectedSize > 0L && file.length() != expectedSize) {
            return false;
        }
        if (expectedSha1 == null || expectedSha1.isEmpty()) {
            return file.length() > 0L;
        }
        String actual = sha1File(file);
        return expectedSha1.equalsIgnoreCase(actual);
    }

    private static HttpURLConnection openGet(String urlStr) throws IOException {
        HttpURLConnection conn = (HttpURLConnection) new URL(urlStr).openConnection();
        conn.setRequestMethod("GET");
        conn.setConnectTimeout(CONNECT_TIMEOUT_MS);
        conn.setReadTimeout(READ_TIMEOUT_MS);
        conn.setInstanceFollowRedirects(true);
        conn.setRequestProperty("User-Agent", USER_AGENT);
        conn.setRequestProperty("Connection", "keep-alive");
        return conn;
    }

    private static byte[] httpGetBytesWithRetry(String urlStr, AtomicBoolean cancelFlag)
        throws IOException, InterruptedException {
        IOException last = null;
        for (int attempt = 1; attempt <= MAX_RETRIES; attempt++) {
            if (cancelFlag.get() || Thread.currentThread().isInterrupted()) {
                throw new InterruptedException("Cancelled");
            }
            HttpURLConnection conn = null;
            try {
                conn = openGet(urlStr);
                int code = conn.getResponseCode();
                if (code < 200 || code >= 300) {
                    throw new IOException("HTTP " + code + " from " + urlStr);
                }
                try (InputStream in = conn.getInputStream();
                     ByteArrayOutputStream out = new ByteArrayOutputStream()) {
                    byte[] buf = new byte[32_768];
                    int n;
                    while ((n = in.read(buf)) != -1) {
                        if (cancelFlag.get()) {
                            throw new InterruptedException("Cancelled");
                        }
                        out.write(buf, 0, n);
                    }
                    return out.toByteArray();
                }
            } catch (IOException e) {
                last = e;
                if (attempt < MAX_RETRIES) {
                    Thread.sleep(attempt == 1 ? 400L : 1000L);
                }
            } finally {
                if (conn != null) {
                    conn.disconnect();
                }
            }
        }
        throw last != null ? last : new IOException("Network request failed");
    }

    private static void writeAtomic(File target, byte[] data) throws IOException {
        File parent = target.getParentFile();
        if (parent != null && !parent.exists() && !parent.mkdirs() && !parent.isDirectory()) {
            throw new IOException("Could not create folder: " + parent.getName());
        }
        File part = new File(parent, target.getName() + ".partial");
        try (FileOutputStream out = new FileOutputStream(part)) {
            out.write(data);
            out.flush();
        }
        replaceFile(part, target);
    }

    private static void replaceFile(File src, File dst) throws IOException {
        if (src.renameTo(dst)) {
            return;
        }
        if (dst.exists() && dst.isFile() && !dst.delete()) {
            throw new IOException("Could not replace " + dst.getName());
        }
        if (!src.renameTo(dst)) {
            src.delete();
            throw new IOException("Could not save " + dst.getName());
        }
    }

    private static byte[] readFileBytes(File file) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream((int) Math.min(file.length(), 262_144L));
        try (FileInputStream in = new FileInputStream(file)) {
            byte[] buf = new byte[32_768];
            int n;
            while ((n = in.read(buf)) != -1) {
                out.write(buf, 0, n);
            }
        }
        return out.toByteArray();
    }

    private static String readFileString(File file) throws IOException {
        return new String(readFileBytes(file), StandardCharsets.UTF_8);
    }

    private static String sha1File(File file) {
        try {
            MessageDigest digest = MessageDigest.getInstance("SHA-1");
            try (FileInputStream in = new FileInputStream(file)) {
                byte[] buf = new byte[32_768];
                int n;
                while ((n = in.read(buf)) != -1) {
                    digest.update(buf, 0, n);
                }
            }
            return bytesToHex(digest.digest());
        } catch (IOException | NoSuchAlgorithmException e) {
            return "";
        }
    }

    private static String sha1Hex(byte[] data) throws NoSuchAlgorithmException {
        MessageDigest digest = MessageDigest.getInstance("SHA-1");
        return bytesToHex(digest.digest(data));
    }

    private static String bytesToHex(byte[] bytes) {
        char[] hexChars = "0123456789abcdef".toCharArray();
        char[] out = new char[bytes.length * 2];
        for (int i = 0; i < bytes.length; i++) {
            int v = bytes[i] & 0xFF;
            out[i * 2] = hexChars[v >>> 4];
            out[i * 2 + 1] = hexChars[v & 0x0F];
        }
        return new String(out);
    }

    static String formatBytes(long bytes) {
        if (bytes < 1024L) {
            return bytes + " B";
        }
        double kb = bytes / 1024.0;
        if (kb < 1024.0) {
            return String.format(Locale.US, "%.1f KB", kb);
        }
        double mb = kb / 1024.0;
        if (mb < 1024.0) {
            return String.format(Locale.US, "%.1f MB", mb);
        }
        return String.format(Locale.US, "%.2f GB", mb / 1024.0);
    }

    private static String friendlyError(String prefix, Exception e) {
        String msg = e.getMessage();
        if (msg == null || msg.trim().isEmpty()) {
            return prefix + " (" + e.getClass().getSimpleName() + ").";
        }
        if (e instanceof java.net.UnknownHostException) {
            return prefix + ": could not reach Mojang servers. Check your internet or DNS.";
        }
        if (e instanceof java.net.SocketTimeoutException) {
            return prefix + ": connection timed out. Tap Retry to resume.";
        }
        return prefix + ": " + msg;
    }
}
