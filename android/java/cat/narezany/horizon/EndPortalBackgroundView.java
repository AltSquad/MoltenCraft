package cat.narezany.horizon;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.BitmapShader;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.PorterDuff;
import android.graphics.PorterDuffColorFilter;
import android.graphics.Shader;
import android.os.Environment;
import android.os.SystemClock;
import android.view.View;
import java.io.File;
import java.io.InputStream;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

/**
 * Animated End Portal background loaded directly from the user's downloaded official Minecraft
 * client JAR ({@code assets/minecraft/textures/entity/end_sky.png} and {@code end_portal.png}).
 *
 * <p>Zero copyrighted Mojang textures are bundled in the APK or repository. When no official
 * client JAR is available on disk yet, renders a clean solid dark {@code #0B0B10} surface.
 */
final class EndPortalBackgroundView extends View {
    private static final int FALLBACK_BG = 0xFF0B0B10;
    private static final int SCRIM_COLOR = 0x8C0B0B10;
    private static final String ENTRY_END_SKY = "assets/minecraft/textures/entity/end_sky.png";
    private static final String ENTRY_END_PORTAL = "assets/minecraft/textures/entity/end_portal.png";

    private static final int[] LAYER_TINTS = new int[] {
        0xFF283A63,
        0xFF3E6A85,
        0xFF5D4696,
        0xFF2D8C85
    };
    private static final float[] LAYER_SCALES = new float[] { 2.6f, 2.0f, 1.65f, 1.35f };
    private static final float[] LAYER_SPEED_X = new float[] { 9f, -13f, 18f, -22f };
    private static final float[] LAYER_SPEED_Y = new float[] { 5f, 11f, -14f, 17f };
    private static final int[] LAYER_ALPHAS = new int[] { 92, 74, 58, 46 };

    private final Paint skyPaint = new Paint(Paint.FILTER_BITMAP_FLAG);
    private final Paint[] layerPaints = new Paint[LAYER_TINTS.length];
    private final Matrix matrix = new Matrix();

    private Bitmap skyBitmap;
    private Bitmap portalBitmap;
    private String loadedJarPath = "";
    private long startMs = SystemClock.uptimeMillis();
    private boolean hasTextures;

    EndPortalBackgroundView(Context context) {
        super(context);
        for (int i = 0; i < LAYER_TINTS.length; i++) {
            Paint p = new Paint(Paint.FILTER_BITMAP_FLAG);
            p.setColorFilter(new PorterDuffColorFilter(LAYER_TINTS[i], PorterDuff.Mode.MULTIPLY));
            p.setAlpha(LAYER_ALPHAS[i]);
            layerPaints[i] = p;
        }
        skyPaint.setAlpha(155);
        reloadForVersion(context, null);
    }

    boolean hasTextures() {
        return hasTextures;
    }

    void reloadForVersion(Context context, String preferredVersion) {
        if (context == null) {
            return;
        }
        File jar = findClientJar(context, preferredVersion);
        String newPath = jar != null ? jar.getAbsolutePath() : "";
        if (newPath.equals(loadedJarPath) && (hasTextures || jar == null)) {
            return;
        }
        loadedJarPath = newPath;
        releaseBitmaps();
        if (jar == null) {
            hasTextures = false;
            invalidate();
            return;
        }
        ZipFile zip = null;
        try {
            zip = new ZipFile(jar);
            skyBitmap = decodeEntry(zip, ENTRY_END_SKY);
            portalBitmap = decodeEntry(zip, ENTRY_END_PORTAL);
            if (skyBitmap != null) {
                skyPaint.setShader(new BitmapShader(skyBitmap, Shader.TileMode.REPEAT, Shader.TileMode.REPEAT));
            } else {
                skyPaint.setShader(null);
            }
            if (portalBitmap != null) {
                BitmapShader shader = new BitmapShader(portalBitmap, Shader.TileMode.REPEAT, Shader.TileMode.REPEAT);
                for (Paint p : layerPaints) {
                    p.setShader(shader);
                }
            } else {
                for (Paint p : layerPaints) {
                    p.setShader(null);
                }
            }
            hasTextures = (skyBitmap != null || portalBitmap != null);
        } catch (Throwable ignored) {
            hasTextures = false;
            releaseBitmaps();
        } finally {
            if (zip != null) {
                try {
                    zip.close();
                } catch (Throwable ignored) {
                    // Best effort close.
                }
            }
        }
        invalidate();
    }

    private static Bitmap decodeEntry(ZipFile zip, String entryName) {
        ZipEntry entry = zip.getEntry(entryName);
        if (entry == null) {
            return null;
        }
        try (InputStream in = zip.getInputStream(entry)) {
            return BitmapFactory.decodeStream(in);
        } catch (Throwable ignored) {
            return null;
        }
    }

    private static File findClientJar(Context context, String preferredVersion) {
        File internalVersions = new File(new File(context.getFilesDir(), "minecraft"), "versions");
        File found = checkVersionDir(internalVersions, preferredVersion);
        if (found != null) {
            return found;
        }
        try {
            File ext = Environment.getExternalStorageDirectory();
            if (ext != null) {
                found = checkVersionDir(new File(ext, "MoltenCraft/minecraft/versions"), preferredVersion);
                if (found != null) {
                    return found;
                }
                found = checkVersionDir(new File(ext, "MargyMC/minecraft/versions"), preferredVersion);
                if (found != null) {
                    return found;
                }
            }
        } catch (Throwable ignored) {
            // External storage may not be accessible yet.
        }
        return null;
    }

    private static File checkVersionDir(File versionsRoot, String preferredVersion) {
        if (versionsRoot == null || !versionsRoot.isDirectory()) {
            return null;
        }
        if (preferredVersion != null && !preferredVersion.isEmpty()) {
            File f = new File(new File(versionsRoot, preferredVersion), preferredVersion + ".jar");
            if (f.isFile() && f.length() > 0L) {
                return f;
            }
        }
        File[] children = versionsRoot.listFiles();
        if (children != null) {
            for (File dir : children) {
                if (!dir.isDirectory()) {
                    continue;
                }
                File f = new File(dir, dir.getName() + ".jar");
                if (f.isFile() && f.length() > 0L) {
                    return f;
                }
            }
        }
        return null;
    }

    private void releaseBitmaps() {
        skyPaint.setShader(null);
        for (Paint p : layerPaints) {
            p.setShader(null);
        }
        if (skyBitmap != null) {
            skyBitmap.recycle();
            skyBitmap = null;
        }
        if (portalBitmap != null) {
            portalBitmap.recycle();
            portalBitmap = null;
        }
    }

    @Override
    protected void onDetachedFromWindow() {
        releaseBitmaps();
        loadedJarPath = "";
        hasTextures = false;
        super.onDetachedFromWindow();
    }

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        int w = getWidth();
        int h = getHeight();
        if (w <= 0 || h <= 0) {
            return;
        }

        canvas.drawColor(FALLBACK_BG);
        if (!hasTextures) {
            return;
        }

        float t = (SystemClock.uptimeMillis() - startMs) / 1000f;

        if (skyBitmap != null && skyPaint.getShader() != null) {
            matrix.reset();
            matrix.setScale(2.2f, 2.2f);
            matrix.postTranslate((t * 4f) % (skyBitmap.getWidth() * 2.2f), (t * 2f) % (skyBitmap.getHeight() * 2.2f));
            skyPaint.getShader().setLocalMatrix(matrix);
            canvas.drawRect(0, 0, w, h, skyPaint);
        }

        if (portalBitmap != null) {
            int pw = portalBitmap.getWidth();
            int ph = portalBitmap.getHeight();
            for (int i = 0; i < layerPaints.length; i++) {
                Shader shader = layerPaints[i].getShader();
                if (shader == null) {
                    continue;
                }
                float scale = LAYER_SCALES[i];
                float dx = (t * LAYER_SPEED_X[i]) % (pw * scale);
                float dy = (t * LAYER_SPEED_Y[i]) % (ph * scale);
                matrix.reset();
                matrix.setScale(scale, scale);
                matrix.postTranslate(dx, dy);
                shader.setLocalMatrix(matrix);
                canvas.drawRect(0, 0, w, h, layerPaints[i]);
            }
        }

        canvas.drawColor(SCRIM_COLOR);

        if (isShown() && getVisibility() == VISIBLE) {
            postInvalidateOnAnimation();
        }
    }
}
