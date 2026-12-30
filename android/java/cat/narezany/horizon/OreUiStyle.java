package cat.narezany.horizon;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.text.InputFilter;
import android.text.InputType;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.widget.Button;
import android.widget.EditText;
import android.widget.TextView;

/**
 * Unified Bedrock Ore UI palette and pure Android SDK 35 (Java 8) drawables/widgets.
 * Mirrors {@code crates/horizon-client/src/ore_ui.rs}: 0dp corners, crisp 2dp outer frames,
 * 1dp top inner highlights, 3dp bottom button lips that depress on touch.
 */
final class OreUiStyle {
    // Surfaces
    static final int BG_SCREEN_DIM = 0xCC141417;
    static final int BG_SCREEN_SOLID = 0xFF1E1E22;
    static final int BG_PANEL = 0xFF313233;
    static final int BG_PANEL_ELEVATED = 0xFF48494A;
    static final int BG_PANEL_DARK = 0xFF212224;
    static final int BG_HEADER = 0xFF3C3D3F;
    static final int HEADER_SHADOW = 0xFF1E1E1F;
    static final int HEADER_HIGHLIGHT = 0xFF5A5B5E;

    // Borders and bevels
    static final int BORDER_OUTER = 0xFF1E1E1F;
    static final int BORDER_BEVEL_LIGHT = 0xFF6B6D70;
    static final int BORDER_BEVEL_DARK = 0xFF262729;

    // Button variants
    static final int BTN_PRIMARY_FACE = 0xFF3C8527;
    static final int BTN_PRIMARY_ACTIVE = 0xFF49A030;
    static final int BTN_PRIMARY_TOP = 0xFF63B947;
    static final int BTN_PRIMARY_LIP = 0xFF2A641C;

    static final int BTN_SECONDARY_FACE = 0xFF48494A;
    static final int BTN_SECONDARY_ACTIVE = 0xFF5A5B5E;
    static final int BTN_SECONDARY_TOP = 0xFF6B6D70;
    static final int BTN_SECONDARY_LIP = 0xFF2E2F31;

    static final int BTN_LIGHT_FACE = 0xFFD0D1D4;
    static final int BTN_LIGHT_ACTIVE = 0xFFE4E5E8;
    static final int BTN_LIGHT_TOP = 0xFFFFFFFF;
    static final int BTN_LIGHT_LIP = 0xFF8C8D90;
    static final int BTN_LIGHT_TEXT = 0xFF1E1E1F;

    static final int BTN_DANGER_FACE = 0xFFCA3636;
    static final int BTN_DANGER_ACTIVE = 0xFFDE4B4B;
    static final int BTN_DANGER_TOP = 0xFFE56B6B;
    static final int BTN_DANGER_LIP = 0xFF8F1F1F;

    // Accents
    static final int ACCENT_GREEN = 0xFF3C8527;
    static final int ACCENT_GREEN_BRIGHT = 0xFF52A535;

    // Text
    static final int TEXT_PRIMARY = 0xFFFFFFFF;
    static final int TEXT_SECONDARY = 0xFFB4B6BA;
    static final int TEXT_MUTED = 0xFF83858A;
    static final int TEXT_WARNING = 0xFFFFD54F;
    static final int TEXT_DANGER = 0xFFFF6B6B;

    // Dynamic accent palette (updated from Android Monet / wallpaper)
    private static volatile int dynamicAccentFace = BTN_PRIMARY_FACE;
    private static volatile int dynamicAccentActive = BTN_PRIMARY_ACTIVE;
    private static volatile int dynamicAccentTop = BTN_PRIMARY_TOP;
    private static volatile int dynamicAccentLip = BTN_PRIMARY_LIP;
    private static volatile int dynamicAccentBright = ACCENT_GREEN_BRIGHT;
    private static volatile int dynamicAccentText = TEXT_PRIMARY;

    private static final int GRID_LINE = 0x16FFFFFF;
    private static final int GRID_ALT_TILE = 0x12000000;
    private static final int FIELD_INNER_SHADOW = 0xFF141416;
    private static final int FIELD_INNER_LIGHT = 0xFF3E3F42;
    private static final int BTN_DISABLED_FACE = 0xFF2A2B2D;
    private static final int BTN_DISABLED_LIP = 0xFF1E1E1F;
    private static final int BTN_DISABLED_TOP = 0xFF3B3C3F;

    enum ButtonVariant {
        PRIMARY,
        SECONDARY,
        LIGHT,
        DANGER
    }

    private OreUiStyle() {
    }

    static void setAccentColor(int argb) {
        int face = 0xFF000000 | (argb & 0x00FFFFFF);
        if (face == ACCENT_GREEN) {
            dynamicAccentFace = BTN_PRIMARY_FACE;
            dynamicAccentActive = BTN_PRIMARY_ACTIVE;
            dynamicAccentTop = BTN_PRIMARY_TOP;
            dynamicAccentLip = BTN_PRIMARY_LIP;
            dynamicAccentBright = ACCENT_GREEN_BRIGHT;
            dynamicAccentText = TEXT_PRIMARY;
            return;
        }
        dynamicAccentFace = face;
        dynamicAccentActive = mixRgb(face, 255, 255, 255, 0.14f);
        dynamicAccentTop = mixRgb(face, 255, 255, 255, 0.30f);
        dynamicAccentLip = scaleRgb(face, 0.68f);
        dynamicAccentBright = mixRgb(face, 255, 255, 255, 0.18f);
        dynamicAccentText = argbLuma(face) > 0.62f ? BTN_LIGHT_TEXT : TEXT_PRIMARY;
    }

    static int accentFace() {
        return dynamicAccentFace;
    }

    static int accentActive() {
        return dynamicAccentActive;
    }

    static int accentTop() {
        return dynamicAccentTop;
    }

    static int accentLip() {
        return dynamicAccentLip;
    }

    static int accentBright() {
        return dynamicAccentBright;
    }

    static int accentText() {
        return dynamicAccentText;
    }

    private static int mixRgb(int argb, int tr, int tg, int tb, float amount) {
        int r = (argb >> 16) & 0xFF;
        int g = (argb >> 8) & 0xFF;
        int b = argb & 0xFF;
        float t = Math.max(0f, Math.min(1f, amount));
        int nr = Math.max(0, Math.min(255, Math.round(r + (tr - r) * t)));
        int ng = Math.max(0, Math.min(255, Math.round(g + (tg - g) * t)));
        int nb = Math.max(0, Math.min(255, Math.round(b + (tb - b) * t)));
        return 0xFF000000 | (nr << 16) | (ng << 8) | nb;
    }

    private static int scaleRgb(int argb, float factor) {
        int r = (argb >> 16) & 0xFF;
        int g = (argb >> 8) & 0xFF;
        int b = argb & 0xFF;
        int nr = Math.max(0, Math.min(255, Math.round(r * factor)));
        int ng = Math.max(0, Math.min(255, Math.round(g * factor)));
        int nb = Math.max(0, Math.min(255, Math.round(b * factor)));
        return 0xFF000000 | (nr << 16) | (ng << 8) | nb;
    }

    private static float argbLuma(int argb) {
        int r = (argb >> 16) & 0xFF;
        int g = (argb >> 8) & 0xFF;
        int b = argb & 0xFF;
        return (0.2126f * r + 0.7152f * g + 0.0722f * b) / 255f;
    }

    static int dp(Context context, float value) {
        return Math.max(1, Math.round(value * context.getResources().getDisplayMetrics().density));
    }

    static int dpZeroOk(Context context, float value) {
        return Math.round(value * context.getResources().getDisplayMetrics().density);
    }

    static TextView makeTitle(Context context, String text) {
        TextView view = new TextView(context);
        view.setText(text);
        view.setTextColor(TEXT_PRIMARY);
        view.setTextSize(TypedValue.COMPLEX_UNIT_SP, 15f);
        view.setTypeface(Typeface.DEFAULT_BOLD);
        view.setAllCaps(false);
        view.setSingleLine(true);
        view.setShadowLayer(0.1f, dp(context, 1f), dp(context, 1f), 0xCC000000);
        return view;
    }

    static TextView makeBody(Context context, String text, int color, float sp) {
        TextView view = new TextView(context);
        view.setText(text);
        view.setTextColor(color);
        view.setTextSize(TypedValue.COMPLEX_UNIT_SP, sp);
        view.setLineSpacing(dp(context, 2f), 1.0f);
        view.setShadowLayer(0.1f, dp(context, 1f), dp(context, 1f), 0x99000000);
        return view;
    }

    static EditText makeEditText(Context context, String initial, String hint, int maxLength) {
        EditText field = new EditText(context);
        int padH = dp(context, 10f);
        int padV = dp(context, 8f);
        field.setBackground(new RecessedFieldDrawable(context));
        field.setPadding(padH, padV, padH, padV);
        field.setTextColor(TEXT_PRIMARY);
        field.setHintTextColor(TEXT_MUTED);
        field.setTextSize(TypedValue.COMPLEX_UNIT_SP, 15f);
        field.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        field.setSingleLine(true);
        field.setHint(hint);
        field.setText(initial != null ? initial : "");
        field.setSelection(field.getText().length());
        field.setInputType(InputType.TYPE_CLASS_TEXT
            | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            | InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD);
        field.setImeOptions(EditorInfo.IME_ACTION_DONE
            | EditorInfo.IME_FLAG_NO_EXTRACT_UI
            | EditorInfo.IME_FLAG_NO_FULLSCREEN);
        if (maxLength > 0) {
            field.setFilters(new InputFilter[] { new InputFilter.LengthFilter(maxLength) });
        }
        return field;
    }

    static OreButton makeButton(
        Context context,
        String label,
        ButtonVariant variant,
        View.OnClickListener listener
    ) {
        OreButton button = new OreButton(context, variant);
        button.setText(label);
        button.setOnClickListener(listener);
        return button;
    }

    /** Crisp 0dp button whose label physically depresses by 2dp while pressed. */
    static final class OreButton extends Button {
        private final ButtonVariant variant;
        private final int padH;
        private final int basePadTop;
        private final int basePadBottom;
        private final int pressShift;
        private boolean visualPressed;

        OreButton(Context context, ButtonVariant variant) {
            super(context);
            this.variant = variant;
            this.padH = dp(context, 14f);
            this.pressShift = dp(context, 2f);
            this.basePadTop = dp(context, 8f);
            this.basePadBottom = dp(context, 11f); // extra 3dp accounts for bottom lip

            setAllCaps(false);
            setSingleLine(true);
            setGravity(Gravity.CENTER);
            setTypeface(Typeface.DEFAULT_BOLD);
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f);
            setMinimumHeight(dp(context, 40f));
            setMinimumWidth(dp(context, 88f));
            setStateListAnimator(null);
            setElevation(0f);
            setBackground(new BevelButtonDrawable(context, variant));
            int fg = resolveTextColor();
            setTextColor(fg);
            if (fg != BTN_LIGHT_TEXT) {
                setShadowLayer(0.1f, dp(context, 1f), dp(context, 1f), 0xCC000000);
            }
            applyTextPadding(false);
            setOnTouchListener((v, event) -> {
                if (!isEnabled()) {
                    setVisualPressed(false);
                    return false;
                }
                int action = event.getActionMasked();
                if (action == MotionEvent.ACTION_DOWN) {
                    setVisualPressed(true);
                } else if (action == MotionEvent.ACTION_UP
                    || action == MotionEvent.ACTION_CANCEL) {
                    setVisualPressed(false);
                }
                return false;
            });
        }

        private int resolveTextColor() {
            if (variant == ButtonVariant.LIGHT) {
                return BTN_LIGHT_TEXT;
            }
            if (variant == ButtonVariant.PRIMARY) {
                return dynamicAccentText;
            }
            return TEXT_PRIMARY;
        }

        private void setVisualPressed(boolean pressed) {
            if (visualPressed != pressed) {
                visualPressed = pressed;
                applyTextPadding(pressed);
            }
        }

        private void applyTextPadding(boolean pressed) {
            if (pressed) {
                setPadding(padH, basePadTop + pressShift, padH, basePadBottom - pressShift);
            } else {
                setPadding(padH, basePadTop, padH, basePadBottom);
            }
        }

        @Override
        protected void drawableStateChanged() {
            super.drawableStateChanged();
            setVisualPressed(isPressed() && isEnabled());
            setTextColor(isEnabled() ? resolveTextColor() : TEXT_MUTED);
        }
    }

    /** Subtle dark stone-grid backdrop for Ore UI overlays. */
    static final class StoneBackdropDrawable extends Drawable {
        private final int baseColor;
        private final int tileSize;
        private final Paint paint = new Paint();

        StoneBackdropDrawable(Context context, boolean dim) {
            this.baseColor = dim ? BG_SCREEN_DIM : BG_SCREEN_SOLID;
            this.tileSize = dp(context, 24f);
            this.paint.setAntiAlias(false);
        }

        @Override
        public void draw(Canvas canvas) {
            Rect b = getBounds();
            paint.setColor(baseColor);
            canvas.drawRect(b, paint);

            int step = Math.max(8, tileSize);
            paint.setColor(GRID_ALT_TILE);
            for (int y = b.top, row = 0; y < b.bottom; y += step, row++) {
                int startX = b.left + ((row & 1) == 0 ? 0 : step);
                for (int x = startX; x < b.right; x += step * 2) {
                    canvas.drawRect(x, y, Math.min(x + step, b.right),
                        Math.min(y + step, b.bottom), paint);
                }
            }

            paint.setColor(GRID_LINE);
            for (int x = b.left; x < b.right; x += step) {
                canvas.drawRect(x, b.top, x + 1, b.bottom, paint);
            }
            for (int y = b.top; y < b.bottom; y += step) {
                canvas.drawRect(b.left, y, b.right, y + 1, paint);
            }
        }

        @Override
        public void setAlpha(int alpha) {
            paint.setAlpha(alpha);
        }

        @Override
        public void setColorFilter(ColorFilter colorFilter) {
            paint.setColorFilter(colorFilter);
        }

        @Override
        public int getOpacity() {
            return (baseColor >>> 24) == 255 ? PixelFormat.OPAQUE : PixelFormat.TRANSLUCENT;
        }
    }

    /** Crisp 0dp panel card with 2dp outer black border and 1dp bevel highlight/shadow. */
    static final class PanelDrawable extends Drawable {
        private final int fillColor;
        private final int border;
        private final int bevel;
        private final Paint paint = new Paint();

        PanelDrawable(Context context, int fillColor) {
            this.fillColor = fillColor;
            this.border = dp(context, 2f);
            this.bevel = dp(context, 1f);
            this.paint.setAntiAlias(false);
        }

        @Override
        public void draw(Canvas canvas) {
            Rect b = getBounds();
            if (b.isEmpty()) {
                return;
            }
            paint.setColor(BORDER_OUTER);
            canvas.drawRect(b, paint);

            int l = b.left + border;
            int t = b.top + border;
            int r = b.right - border;
            int bt = b.bottom - border;
            if (r <= l || bt <= t) {
                return;
            }

            paint.setColor(fillColor);
            canvas.drawRect(l, t, r, bt, paint);

            // Inner 1dp light top/left highlight
            paint.setColor(BORDER_BEVEL_LIGHT);
            canvas.drawRect(l, t, r, t + bevel, paint);
            canvas.drawRect(l, t, l + bevel, bt, paint);

            // Inner 1dp dark bottom/right shadow
            paint.setColor(BORDER_BEVEL_DARK);
            canvas.drawRect(l, bt - bevel, r, bt, paint);
            canvas.drawRect(r - bevel, t, r, bt, paint);
        }

        @Override
        public void setAlpha(int alpha) {
            paint.setAlpha(alpha);
        }

        @Override
        public void setColorFilter(ColorFilter colorFilter) {
            paint.setColorFilter(colorFilter);
        }

        @Override
        public int getOpacity() {
            return PixelFormat.OPAQUE;
        }
    }

    /** Panel header bar with 1dp top highlight and 2dp dark bottom divider. */
    static final class HeaderDrawable extends Drawable {
        private final int topHighlight;
        private final int bottomShadow;
        private final Paint paint = new Paint();

        HeaderDrawable(Context context) {
            this.topHighlight = dp(context, 1f);
            this.bottomShadow = dp(context, 2f);
            this.paint.setAntiAlias(false);
        }

        @Override
        public void draw(Canvas canvas) {
            Rect b = getBounds();
            if (b.isEmpty()) {
                return;
            }
            paint.setColor(BG_HEADER);
            canvas.drawRect(b, paint);

            paint.setColor(HEADER_HIGHLIGHT);
            canvas.drawRect(b.left, b.top, b.right, b.top + topHighlight, paint);

            paint.setColor(HEADER_SHADOW);
            canvas.drawRect(b.left, b.bottom - bottomShadow, b.right, b.bottom, paint);
        }

        @Override
        public void setAlpha(int alpha) {
            paint.setAlpha(alpha);
        }

        @Override
        public void setColorFilter(ColorFilter colorFilter) {
            paint.setColorFilter(colorFilter);
        }

        @Override
        public int getOpacity() {
            return PixelFormat.OPAQUE;
        }
    }

    /** Crisp 0dp button with 2dp outer border, 1dp top bevel, and 3dp tactile bottom lip. */
    static final class BevelButtonDrawable extends Drawable {
        private final ButtonVariant variant;
        private final int faceNormal;
        private final int faceActive;
        private final int topColor;
        private final int lipColor;
        private final int border;
        private final int bevel;
        private final int lip;
        private final int shift;
        private final Paint paint = new Paint();
        private boolean pressed;
        private boolean focused;
        private boolean enabled = true;

        BevelButtonDrawable(Context context, ButtonVariant variant) {
            this.variant = variant;
            this.border = dp(context, 2f);
            this.bevel = dp(context, 1f);
            this.lip = dp(context, 3f);
            this.shift = dp(context, 2f);
            this.paint.setAntiAlias(false);
            switch (variant) {
                case PRIMARY:
                    faceNormal = BTN_PRIMARY_FACE;
                    faceActive = BTN_PRIMARY_ACTIVE;
                    topColor = BTN_PRIMARY_TOP;
                    lipColor = BTN_PRIMARY_LIP;
                    break;
                case LIGHT:
                    faceNormal = BTN_LIGHT_FACE;
                    faceActive = BTN_LIGHT_ACTIVE;
                    topColor = BTN_LIGHT_TOP;
                    lipColor = BTN_LIGHT_LIP;
                    break;
                case DANGER:
                    faceNormal = BTN_DANGER_FACE;
                    faceActive = BTN_DANGER_ACTIVE;
                    topColor = BTN_DANGER_TOP;
                    lipColor = BTN_DANGER_LIP;
                    break;
                case SECONDARY:
                default:
                    faceNormal = BTN_SECONDARY_FACE;
                    faceActive = BTN_SECONDARY_ACTIVE;
                    topColor = BTN_SECONDARY_TOP;
                    lipColor = BTN_SECONDARY_LIP;
                    break;
            }
        }

        @Override
        public boolean isStateful() {
            return true;
        }

        @Override
        protected boolean onStateChange(int[] state) {
            boolean newPressed = false;
            boolean newFocused = false;
            boolean newEnabled = false;
            for (int s : state) {
                if (s == android.R.attr.state_pressed) {
                    newPressed = true;
                } else if (s == android.R.attr.state_focused) {
                    newFocused = true;
                } else if (s == android.R.attr.state_enabled) {
                    newEnabled = true;
                }
            }
            if (newPressed != pressed || newFocused != focused || newEnabled != enabled) {
                pressed = newPressed;
                focused = newFocused;
                enabled = newEnabled;
                invalidateSelf();
                return true;
            }
            return false;
        }

        @Override
        public void draw(Canvas canvas) {
            Rect b = getBounds();
            if (b.isEmpty()) {
                return;
            }
            int outer = focused && enabled ? 0xFFFFFFFF : BORDER_OUTER;
            paint.setColor(outer);
            canvas.drawRect(b, paint);

            int l = b.left + border;
            int t = b.top + border;
            int r = b.right - border;
            int bt = b.bottom - border;
            if (r <= l || bt <= t) {
                return;
            }

            if (!enabled) {
                paint.setColor(BTN_DISABLED_LIP);
                canvas.drawRect(l, t, r, bt, paint);
                paint.setColor(BTN_DISABLED_FACE);
                canvas.drawRect(l, t, r, Math.max(t, bt - lip), paint);
                paint.setColor(BTN_DISABLED_TOP);
                canvas.drawRect(l, t, r, Math.min(bt, t + bevel), paint);
                return;
            }

            int currentLip = pressed ? Math.max(bevel, lip - shift) : lip;
            int faceTop = pressed ? Math.min(bt - currentLip, t + shift) : t;
            int faceBottom = Math.max(faceTop, bt - currentLip);

            // Outer top recessed gap when depressed
            if (pressed) {
                paint.setColor(BORDER_OUTER);
                canvas.drawRect(l, t, r, faceTop, paint);
            }

            int normal = variant == ButtonVariant.PRIMARY ? dynamicAccentFace : faceNormal;
            int active = variant == ButtonVariant.PRIMARY ? dynamicAccentActive : faceActive;
            int top = variant == ButtonVariant.PRIMARY ? dynamicAccentTop : topColor;
            int lipCol = variant == ButtonVariant.PRIMARY ? dynamicAccentLip : lipColor;

            // Bottom lip
            paint.setColor(lipCol);
            canvas.drawRect(l, faceBottom, r, bt, paint);

            // Main face
            paint.setColor(pressed ? active : normal);
            canvas.drawRect(l, faceTop, r, faceBottom, paint);

            // 1dp top inner highlight and subtle side highlight
            paint.setColor(top);
            canvas.drawRect(l, faceTop, r, Math.min(faceBottom, faceTop + bevel), paint);
            canvas.drawRect(l, faceTop, Math.min(r, l + bevel), faceBottom, paint);
        }

        @Override
        public void setAlpha(int alpha) {
            paint.setAlpha(alpha);
        }

        @Override
        public void setColorFilter(ColorFilter colorFilter) {
            paint.setColorFilter(colorFilter);
        }

        @Override
        public int getOpacity() {
            return PixelFormat.OPAQUE;
        }
    }

    /** Recessed 0dp text input box with green focus border. */
    static final class RecessedFieldDrawable extends Drawable {
        private final int border;
        private final int bevel;
        private final int shadow;
        private final Paint paint = new Paint();
        private boolean focused;

        RecessedFieldDrawable(Context context) {
            this.border = dp(context, 2f);
            this.bevel = dp(context, 1f);
            this.shadow = dp(context, 2f);
            this.paint.setAntiAlias(false);
        }

        @Override
        public boolean isStateful() {
            return true;
        }

        @Override
        protected boolean onStateChange(int[] state) {
            boolean newFocused = false;
            for (int s : state) {
                if (s == android.R.attr.state_focused) {
                    newFocused = true;
                }
            }
            if (newFocused != focused) {
                focused = newFocused;
                invalidateSelf();
                return true;
            }
            return false;
        }

        @Override
        public void draw(Canvas canvas) {
            Rect b = getBounds();
            if (b.isEmpty()) {
                return;
            }
            paint.setColor(focused ? dynamicAccentBright : BORDER_OUTER);
            canvas.drawRect(b, paint);

            int l = b.left + border;
            int t = b.top + border;
            int r = b.right - border;
            int bt = b.bottom - border;
            if (r <= l || bt <= t) {
                return;
            }

            paint.setColor(BG_PANEL_DARK);
            canvas.drawRect(l, t, r, bt, paint);

            paint.setColor(FIELD_INNER_SHADOW);
            canvas.drawRect(l, t, r, Math.min(bt, t + shadow), paint);
            canvas.drawRect(l, t, Math.min(r, l + shadow), bt, paint);

            paint.setColor(FIELD_INNER_LIGHT);
            canvas.drawRect(l, Math.max(t, bt - bevel), r, bt, paint);
            canvas.drawRect(Math.max(l, r - bevel), t, r, bt, paint);
        }

        @Override
        public void setAlpha(int alpha) {
            paint.setAlpha(alpha);
        }

        @Override
        public void setColorFilter(ColorFilter colorFilter) {
            paint.setColorFilter(colorFilter);
        }

        @Override
        public int getOpacity() {
            return PixelFormat.OPAQUE;
        }
    }

    /** Crisp 0dp Ore UI Creeper-green progress bar (determinate or subtle indeterminate). */
    static final class OreProgressBar extends View {
        private final int border;
        private final int bevel;
        private final int shade;
        private final Paint paint = new Paint();
        private final android.graphics.RectF rect = new android.graphics.RectF();
        private int done;
        private int total;
        private boolean indeterminate;
        private boolean roundedMode;
        private long startTimeMs;

        OreProgressBar(Context context) {
            super(context);
            this.border = dp(context, 2f);
            this.bevel = dp(context, 1f);
            this.shade = dp(context, 2f);
            this.paint.setAntiAlias(false);
            this.startTimeMs = System.currentTimeMillis();
        }

        void setRoundedMode(boolean rounded) {
            if (this.roundedMode != rounded) {
                this.roundedMode = rounded;
                this.paint.setAntiAlias(rounded);
                invalidate();
            }
        }

        void setProgress(int done, int total, boolean indeterminate) {
            this.done = Math.max(0, done);
            this.total = Math.max(0, total);
            this.indeterminate = indeterminate;
            invalidate();
        }

        @Override
        protected void onDraw(Canvas canvas) {
            super.onDraw(canvas);
            int w = getWidth();
            int h = getHeight();
            if (w <= 0 || h <= 0) {
                return;
            }
            if (roundedMode) {
                float r = Math.min(dp(getContext(), 7f), h / 2f);
                paint.setAntiAlias(true);
                paint.setColor(0xFF2C2E34);
                rect.set(0f, 0f, w, h);
                canvas.drawRoundRect(rect, r, r, paint);

                float fillLeft = 0f;
                float fillRight = 0f;
                if (total > 0) {
                    float frac = Math.min(1f, Math.max(0f, (float) done / (float) total));
                    fillRight = w * frac;
                } else if (indeterminate) {
                    float segW = Math.max(dp(getContext(), 48f), w * 0.28f);
                    long elapsed = Math.max(0L, System.currentTimeMillis() - startTimeMs);
                    float phase = (elapsed % 1400L) / 1400f;
                    float span = w + segW;
                    float x = (span * phase) - segW;
                    fillLeft = Math.max(0f, x);
                    fillRight = Math.min(w, x + segW);
                }
                if (fillRight > fillLeft) {
                    paint.setColor(dynamicAccentFace);
                    rect.set(fillLeft, 0f, fillRight, h);
                    canvas.drawRoundRect(rect, r, r, paint);
                }
                if (total <= 0 && indeterminate && isShown()) {
                    postInvalidateOnAnimation();
                }
                return;
            }
            // Outer 2dp frame
            paint.setColor(BORDER_OUTER);
            canvas.drawRect(0, 0, w, h, paint);

            int l = border;
            int t = border;
            int r = w - border;
            int bt = h - border;
            if (r <= l || bt <= t) {
                return;
            }

            // Recessed track
            paint.setColor(BG_PANEL_DARK);
            canvas.drawRect(l, t, r, bt, paint);

            paint.setColor(FIELD_INNER_SHADOW);
            canvas.drawRect(l, t, r, Math.min(bt, t + bevel), paint);

            int trackW = r - l;
            int fillLeft = l;
            int fillRight = l;
            if (total > 0) {
                float frac = Math.min(1f, Math.max(0f, (float) done / (float) total));
                fillRight = l + Math.round(trackW * frac);
            } else if (indeterminate) {
                int segW = Math.max(border * 6, trackW / 4);
                long elapsed = Math.max(0L, System.currentTimeMillis() - startTimeMs);
                float phase = (elapsed % 1400L) / 1400f;
                int span = trackW + segW;
                int x = l + Math.round(span * phase) - segW;
                fillLeft = Math.max(l, x);
                fillRight = Math.min(r, x + segW);
            }

            if (fillRight > fillLeft) {
                paint.setColor(dynamicAccentFace);
                canvas.drawRect(fillLeft, t, fillRight, bt, paint);
                paint.setColor(dynamicAccentTop);
                canvas.drawRect(fillLeft, t, fillRight, Math.min(bt, t + bevel), paint);
                paint.setColor(dynamicAccentLip);
                canvas.drawRect(fillLeft, Math.max(t, bt - shade), fillRight, bt, paint);
            }

            if (total <= 0 && indeterminate && isShown()) {
                postInvalidateOnAnimation();
            }
        }
    }

    /** Crisp 0dp Bedrock Ore UI toggle switch (square bevelled thumb + recessed track). */
    static final class OreToggle extends View {
        private final int border;
        private final int bevel;
        private final int inset;
        private final Paint paint = new Paint();
        private boolean checked;

        OreToggle(Context context) {
            super(context);
            this.border = dp(context, 2f);
            this.bevel = dp(context, 1f);
            this.inset = dp(context, 2f);
            this.paint.setAntiAlias(false);
            setClickable(true);
            setFocusable(true);
        }

        void setChecked(boolean value) {
            if (this.checked != value) {
                this.checked = value;
                invalidate();
            }
        }

        boolean isChecked() {
            return checked;
        }

        @Override
        protected void onMeasure(int widthMeasureSpec, int heightMeasureSpec) {
            int w = dp(getContext(), 44f);
            int h = dp(getContext(), 24f);
            setMeasuredDimension(resolveSize(w, widthMeasureSpec), resolveSize(h, heightMeasureSpec));
        }

        @Override
        protected void onDraw(Canvas canvas) {
            super.onDraw(canvas);
            int w = getWidth();
            int h = getHeight();
            if (w <= 0 || h <= 0) {
                return;
            }
            paint.setColor(BORDER_OUTER);
            canvas.drawRect(0, 0, w, h, paint);

            int l = border;
            int t = border;
            int r = w - border;
            int bt = h - border;
            if (r <= l || bt <= t) {
                return;
            }
            boolean enabled = isEnabled();
            if (checked) {
                paint.setColor(enabled ? dynamicAccentFace : BTN_DISABLED_FACE);
                canvas.drawRect(l, t, r, bt, paint);
                paint.setColor(enabled ? dynamicAccentTop : BTN_DISABLED_TOP);
                canvas.drawRect(l, t, r, Math.min(bt, t + bevel), paint);
                paint.setColor(enabled ? dynamicAccentLip : BTN_DISABLED_LIP);
                canvas.drawRect(l, Math.max(t, bt - bevel), r, bt, paint);
            } else {
                paint.setColor(BG_PANEL_DARK);
                canvas.drawRect(l, t, r, bt, paint);
                paint.setColor(FIELD_INNER_SHADOW);
                canvas.drawRect(l, t, r, Math.min(bt, t + bevel), paint);
                paint.setColor(FIELD_INNER_LIGHT);
                canvas.drawRect(l, Math.max(t, bt - bevel), r, bt, paint);
            }

            // Crisp Ore UI marker on track (`|` when ON, `o` hollow square when OFF)
            int midY = (t + bt) / 2;
            int markS = Math.max(bevel * 2, dp(getContext(), 2f));
            if (checked) {
                int mx = l + dp(getContext(), 7f);
                paint.setColor(enabled ? dynamicAccentText : TEXT_MUTED);
                canvas.drawRect(mx, midY - markS * 2, mx + bevel, midY + markS * 2, paint);
            } else {
                int mx = r - dp(getContext(), 8f);
                paint.setColor(TEXT_MUTED);
                canvas.drawRect(mx - markS, midY - markS, mx + markS, midY + markS, paint);
                paint.setColor(BG_PANEL_DARK);
                canvas.drawRect(mx - markS + bevel, midY - markS + bevel, mx + markS - bevel, midY + markS - bevel, paint);
            }

            // Sliding square bevelled thumb
            int trackH = bt - t;
            int thumbW = Math.max(dp(getContext(), 14f), trackH - inset);
            int tx = checked ? (r - thumbW) : l;
            paint.setColor(BORDER_OUTER);
            canvas.drawRect(tx, t, tx + thumbW, bt, paint);
            int il = tx + bevel;
            int it = t + bevel;
            int ir = tx + thumbW - bevel;
            int ib = bt - bevel;
            if (ir > il && ib > it) {
                paint.setColor(enabled ? BTN_LIGHT_FACE : BTN_SECONDARY_FACE);
                canvas.drawRect(il, it, ir, ib, paint);
                paint.setColor(enabled ? BTN_LIGHT_TOP : BTN_SECONDARY_TOP);
                canvas.drawRect(il, it, ir, Math.min(ib, it + bevel), paint);
                canvas.drawRect(il, it, Math.min(ir, il + bevel), ib, paint);
                paint.setColor(enabled ? BTN_LIGHT_LIP : BTN_SECONDARY_LIP);
                canvas.drawRect(il, Math.max(it, ib - bevel * 2), ir, ib, paint);
            }
        }
    }

    /** Crisp pixel-stepped left or right chevron drawable for Ore UI arrow buttons. */
    static final class OreChevronDrawable extends Drawable {
        private final boolean right;
        private final int pixel;
        private final Paint paint = new Paint();

        OreChevronDrawable(Context context, boolean right) {
            this.right = right;
            this.pixel = Math.max(2, dp(context, 2f));
            this.paint.setAntiAlias(false);
            this.paint.setColor(TEXT_PRIMARY);
        }

        @Override
        public void draw(Canvas canvas) {
            Rect b = getBounds();
            if (b.isEmpty()) {
                return;
            }
            int cx = b.centerX();
            int cy = b.centerY() - pixel / 2;
            int p = pixel;
            for (int step = 0; step <= 2; step++) {
                int x = right
                    ? cx + (2 - step * 2) * p / 2
                    : cx - (2 - step * 2) * p / 2;
                int yUp = cy - step * p;
                int yDn = cy + step * p;
                canvas.drawRect(x - p / 2, yUp - p / 2, x + p / 2 + 1, yUp + p / 2 + 1, paint);
                if (step > 0) {
                    canvas.drawRect(x - p / 2, yDn - p / 2, x + p / 2 + 1, yDn + p / 2 + 1, paint);
                }
            }
        }

        @Override
        public void setAlpha(int alpha) {
            paint.setAlpha(alpha);
        }

        @Override
        public void setColorFilter(ColorFilter colorFilter) {
            paint.setColorFilter(colorFilter);
        }

        @Override
        public int getOpacity() {
            return PixelFormat.TRANSLUCENT;
        }
    }
}
