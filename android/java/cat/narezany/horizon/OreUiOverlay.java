package cat.narezany.horizon;

import android.app.Activity;
import android.app.Dialog;
import android.content.Context;
import android.graphics.Color;
import android.graphics.Insets;
import android.graphics.Typeface;
import android.graphics.drawable.ColorDrawable;
import android.os.Build;
import android.text.TextUtils;
import android.util.TypedValue;
import android.view.DisplayCutout;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

/**
 * Modal/fullscreen Bedrock Ore UI overlay that replaces all stock Android {@code AlertDialog}s
 * (setup status/progress, two-button choice prompt, and wardrobe player name editor).
 */
final class OreUiOverlay {
    interface ChoiceListener {
        void onChoice(int index);
    }

    interface NameListener {
        void onSubmit(String name);
    }

    private enum Mode {
        NONE,
        STATUS,
        CHOICE,
        NAME
    }

    private final Activity activity;
    private volatile boolean destroyed;
    private Dialog dialog;
    private FrameLayout root;
    private Mode mode = Mode.NONE;

    // Insets forwarded from HorizonActivity
    private int insetLeft;
    private int insetTop;
    private int insetRight;
    private int insetBottom;
    private int insetImeBottom;

    // Live-updated status/progress widgets
    private TextView statusBody;
    private LinearLayout progressWrap;
    private OreUiStyle.OreProgressBar progressBar;
    private TextView progressCount;
    private TextView progressPercent;
    private LinearLayout statusButtons;
    private OreUiStyle.OreButton cancelBtn;
    private OreUiStyle.OreButton retryBtn;
    private Runnable cancelAction;
    private Runnable retryAction;

    // Active EditText for keyboard cleanup
    private EditText activeField;

    OreUiOverlay(Activity activity) {
        this.activity = activity;
    }

    void applyInsets(int left, int top, int right, int bottom, int imeBottom) {
        this.insetLeft = Math.max(0, left);
        this.insetTop = Math.max(0, top);
        this.insetRight = Math.max(0, right);
        this.insetBottom = Math.max(0, bottom);
        this.insetImeBottom = Math.max(0, imeBottom);
        if (root != null) {
            updateRootPadding();
        }
    }

    void showStatus(final String text) {
        showProgress(text, 0, 0, false, false, null, null);
    }

    void showProgress(
        final String text,
        final int done,
        final int total,
        final boolean showCancel,
        final boolean showRetry,
        final Runnable onCancel,
        final Runnable onRetry
    ) {
        runSafe(() -> {
            this.cancelAction = onCancel;
            this.retryAction = onRetry;
            if (mode != Mode.STATUS || root == null || statusBody == null) {
                buildStatusCard();
            }
            statusBody.setText(text != null ? text : "");

            boolean failed = text != null && (text.startsWith("Preparing failed")
                || text.startsWith("Downloading failed")
                || text.startsWith("Could not start"));
            boolean waiting = text != null && (text.contains("Waiting for")
                || text.contains("Ready."));
            boolean determinate = total > 0;
            boolean indeterminate = !determinate && !failed && !waiting && !showRetry;

            if (determinate || indeterminate) {
                progressWrap.setVisibility(View.VISIBLE);
                progressBar.setProgress(done, total, indeterminate);
                if (determinate) {
                    int pct = Math.min(100, Math.max(0, Math.round((done * 100f) / total)));
                    progressCount.setText(done + " / " + total);
                    progressPercent.setText(pct + "%");
                    progressCount.setVisibility(View.VISIBLE);
                    progressPercent.setVisibility(View.VISIBLE);
                } else {
                    progressCount.setText("");
                    progressPercent.setText("");
                    progressCount.setVisibility(View.INVISIBLE);
                    progressPercent.setVisibility(View.INVISIBLE);
                }
            } else {
                progressBar.setProgress(0, 0, false);
                progressWrap.setVisibility(View.GONE);
            }

            boolean anyBtn = showCancel || showRetry;
            statusButtons.setVisibility(anyBtn ? View.VISIBLE : View.GONE);
            cancelBtn.setVisibility(showCancel ? View.VISIBLE : View.GONE);
            retryBtn.setVisibility(showRetry ? View.VISIBLE : View.GONE);
        });
    }

    void showChoice(
        final String message,
        final String firstLabel,
        final String secondLabel,
        final ChoiceListener listener
    ) {
        runSafe(() -> {
            clearOverlay();
            mode = Mode.CHOICE;

            FrameLayout host = ensureRoot(true);
            LinearLayout card = makeCard(host, "MoltenCraft", 460f);

            ScrollView scroll = makeScrollBody(card);
            TextView body = OreUiStyle.makeBody(activity,
                message != null ? message : "", OreUiStyle.TEXT_PRIMARY, 14f);
            scroll.addView(body);

            LinearLayout footer = makeFooter(card);
            OreUiStyle.OreButton second = OreUiStyle.makeButton(
                activity,
                TextUtils.isEmpty(secondLabel) ? "Cancel" : secondLabel,
                OreUiStyle.ButtonVariant.SECONDARY,
                v -> {
                    dismissNow();
                    if (listener != null) {
                        listener.onChoice(1);
                    }
                }
            );
            OreUiStyle.OreButton first = OreUiStyle.makeButton(
                activity,
                TextUtils.isEmpty(firstLabel) ? "OK" : firstLabel,
                OreUiStyle.ButtonVariant.PRIMARY,
                v -> {
                    dismissNow();
                    if (listener != null) {
                        listener.onChoice(0);
                    }
                }
            );
            addFooterButton(footer, first, true);
            addFooterButton(footer, second, false);
        });
    }

    void askName(final String current, final NameListener listener) {
        runSafe(() -> {
            clearOverlay();
            mode = Mode.NAME;

            FrameLayout host = ensureRoot(true);
            LinearLayout card = makeCard(host, "Your name", 400f);

            LinearLayout bodyWrap = new LinearLayout(activity);
            bodyWrap.setOrientation(LinearLayout.VERTICAL);
            int pad = OreUiStyle.dp(activity, 14f);
            bodyWrap.setPadding(pad, pad, pad, OreUiStyle.dp(activity, 10f));

            TextView caption = OreUiStyle.makeBody(
                activity,
                "3 to 16 letters, digits or _ (as on servers)",
                OreUiStyle.TEXT_SECONDARY,
                13f
            );
            LinearLayout.LayoutParams capLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            capLp.bottomMargin = OreUiStyle.dp(activity, 10f);
            bodyWrap.addView(caption, capLp);

            final EditText field = OreUiStyle.makeEditText(activity, current, "Player", 16);
            activeField = field;
            LinearLayout.LayoutParams fieldLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            bodyWrap.addView(field, fieldLp);
            card.addView(bodyWrap, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

            final Runnable submit = () -> {
                String value = field.getText().toString().trim();
                hideKeyboard(field);
                dismissNow();
                if (listener != null) {
                    listener.onSubmit(value);
                }
            };

            field.setOnEditorActionListener((v, actionId, event) -> {
                if (actionId == EditorInfo.IME_ACTION_DONE
                    || actionId == EditorInfo.IME_NULL) {
                    submit.run();
                    return true;
                }
                return false;
            });

            LinearLayout footer = makeFooter(card);
            OreUiStyle.OreButton ok = OreUiStyle.makeButton(
                activity, "OK", OreUiStyle.ButtonVariant.PRIMARY, v -> submit.run());
            OreUiStyle.OreButton cancel = OreUiStyle.makeButton(
                activity, "Cancel", OreUiStyle.ButtonVariant.SECONDARY, v -> {
                    hideKeyboard(field);
                    dismissNow();
                });
            addFooterButton(footer, ok, true);
            addFooterButton(footer, cancel, false);

            field.post(() -> {
                if (activeField == field && mode == Mode.NAME) {
                    field.requestFocus();
                    InputMethodManager imm = (InputMethodManager) activity
                        .getSystemService(Context.INPUT_METHOD_SERVICE);
                    if (imm != null) {
                        imm.showSoftInput(field, InputMethodManager.SHOW_IMPLICIT);
                    }
                }
            });
        });
    }

    void dismiss() {
        runSafe(this::dismissNow);
    }

    void destroy() {
        destroyed = true;
        dismissNow();
    }

    private void buildStatusCard() {
        clearOverlay();
        mode = Mode.STATUS;

        FrameLayout host = ensureRoot(false);
        LinearLayout card = makeCard(host, "MoltenCraft", 480f);

        ScrollView scroll = makeScrollBody(card);
        statusBody = OreUiStyle.makeBody(activity, "", OreUiStyle.TEXT_PRIMARY, 14f);
        scroll.addView(statusBody);

        progressWrap = new LinearLayout(activity);
        progressWrap.setOrientation(LinearLayout.VERTICAL);
        int side = OreUiStyle.dp(activity, 14f);
        progressWrap.setPadding(side, 0, side, OreUiStyle.dp(activity, 10f));

        progressBar = new OreUiStyle.OreProgressBar(activity);
        LinearLayout.LayoutParams barLp = new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, OreUiStyle.dp(activity, 14f));
        barLp.bottomMargin = OreUiStyle.dp(activity, 4f);
        progressWrap.addView(progressBar, barLp);

        LinearLayout meta = new LinearLayout(activity);
        meta.setOrientation(LinearLayout.HORIZONTAL);
        progressCount = OreUiStyle.makeBody(activity, "", OreUiStyle.TEXT_SECONDARY, 12f);
        progressCount.setTypeface(Typeface.MONOSPACE);
        progressPercent = OreUiStyle.makeBody(activity, "", OreUiStyle.TEXT_PRIMARY, 12f);
        progressPercent.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        progressPercent.setGravity(Gravity.END);
        meta.addView(progressCount, new LinearLayout.LayoutParams(
            0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        meta.addView(progressPercent, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        progressWrap.addView(meta, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        progressWrap.setVisibility(View.GONE);
        card.addView(progressWrap, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        statusButtons = makeFooter(card);
        retryBtn = OreUiStyle.makeButton(
            activity, "Retry", OreUiStyle.ButtonVariant.PRIMARY, v -> {
                if (retryAction != null) {
                    retryAction.run();
                }
            });
        cancelBtn = OreUiStyle.makeButton(
            activity, "Cancel", OreUiStyle.ButtonVariant.DANGER, v -> {
                if (cancelAction != null) {
                    cancelAction.run();
                }
            });
        addFooterButton(statusButtons, retryBtn, true);
        addFooterButton(statusButtons, cancelBtn, false);
        statusButtons.setVisibility(View.GONE);
    }

    @SuppressWarnings("deprecation")
    private FrameLayout ensureRoot(boolean dim) {
        if (dialog == null) {
            dialog = new Dialog(activity, android.R.style.Theme_Translucent_NoTitleBar_Fullscreen);
            dialog.requestWindowFeature(Window.FEATURE_NO_TITLE);
            dialog.setCanceledOnTouchOutside(false);
            dialog.setOnCancelListener(d -> dismissNow());
            Window win = dialog.getWindow();
            if (win != null) {
                win.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));
                win.setLayout(
                    ViewGroup.LayoutParams.MATCH_PARENT,
                    ViewGroup.LayoutParams.MATCH_PARENT
                );
                win.setSoftInputMode(
                    WindowManager.LayoutParams.SOFT_INPUT_ADJUST_NOTHING
                        | WindowManager.LayoutParams.SOFT_INPUT_STATE_UNCHANGED
                );
                if (Build.VERSION.SDK_INT >= 28) {
                    WindowManager.LayoutParams lp = win.getAttributes();
                    lp.layoutInDisplayCutoutMode =
                        WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
                    win.setAttributes(lp);
                }
                if (Build.VERSION.SDK_INT >= 30) {
                    win.setDecorFitsSystemWindows(false);
                }
                View decor = win.getDecorView();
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
                    }
                    applyInsets(left, top, right, bottom, imeBottom);
                    return view.onApplyWindowInsets(insets);
                });
            }
        }
        if (root == null) {
            root = new FrameLayout(activity);
            root.setClickable(true);
            root.setFocusable(true);
            root.setFocusableInTouchMode(true);
            dialog.setContentView(root, new ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        }
        dialog.setCancelable(mode == Mode.NAME);
        root.removeAllViews();
        root.setBackground(new OreUiStyle.StoneBackdropDrawable(activity, dim));
        root.setVisibility(View.VISIBLE);
        updateRootPadding();
        if (!dialog.isShowing()) {
            dialog.show();
        }
        Window win = dialog.getWindow();
        if (win != null) {
            win.setLayout(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
            );
            win.getDecorView().requestApplyInsets();
        }
        return root;
    }

    private void updateRootPadding() {
        if (root == null) {
            return;
        }
        int base = OreUiStyle.dp(activity, 16f);
        int bottomSafe = Math.max(insetBottom, insetImeBottom);
        root.setPadding(
            insetLeft + base,
            insetTop + base,
            insetRight + base,
            bottomSafe + base
        );
    }

    private LinearLayout makeCard(FrameLayout host, String title, float maxWidthDp) {
        LinearLayout card = new LinearLayout(activity);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(new OreUiStyle.PanelDrawable(activity, OreUiStyle.BG_PANEL));
        int border = OreUiStyle.dp(activity, 2f);
        card.setPadding(border, border, border, border);
        card.setClickable(true);

        int screenW = activity.getResources().getDisplayMetrics().widthPixels;
        int usableW = Math.max(OreUiStyle.dp(activity, 240f),
            screenW - insetLeft - insetRight - OreUiStyle.dp(activity, 48f));
        int cardW = Math.min(OreUiStyle.dp(activity, maxWidthDp), usableW);

        FrameLayout.LayoutParams cardLp = new FrameLayout.LayoutParams(
            cardW, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.CENTER);
        host.addView(card, cardLp);

        // Header bar
        LinearLayout header = new LinearLayout(activity);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.setBackground(new OreUiStyle.HeaderDrawable(activity));
        int hPadH = OreUiStyle.dp(activity, 12f);
        int hPadV = OreUiStyle.dp(activity, 9f);
        header.setPadding(hPadH, hPadV, hPadH, hPadV + OreUiStyle.dp(activity, 1f));

        View accent = new View(activity);
        accent.setBackgroundColor(OreUiStyle.ACCENT_GREEN_BRIGHT);
        LinearLayout.LayoutParams accentLp = new LinearLayout.LayoutParams(
            OreUiStyle.dp(activity, 6f), OreUiStyle.dp(activity, 14f));
        accentLp.rightMargin = OreUiStyle.dp(activity, 8f);
        header.addView(accent, accentLp);

        TextView titleView = OreUiStyle.makeTitle(activity, title);
        titleView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 15f);
        header.addView(titleView, new LinearLayout.LayoutParams(
            0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        card.addView(header, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        return card;
    }

    private ScrollView makeScrollBody(LinearLayout card) {
        ScrollView scroll = new ScrollView(activity);
        scroll.setVerticalScrollBarEnabled(true);
        scroll.setOverScrollMode(View.OVER_SCROLL_NEVER);
        int pad = OreUiStyle.dp(activity, 14f);
        scroll.setPadding(pad, pad, pad, OreUiStyle.dp(activity, 12f));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        card.addView(scroll, lp);
        return scroll;
    }

    private LinearLayout makeFooter(LinearLayout card) {
        LinearLayout footer = new LinearLayout(activity);
        footer.setOrientation(LinearLayout.HORIZONTAL);
        footer.setGravity(Gravity.CENTER_VERTICAL);
        footer.setBackgroundColor(OreUiStyle.BG_PANEL_DARK);
        int padH = OreUiStyle.dp(activity, 12f);
        int padV = OreUiStyle.dp(activity, 10f);
        footer.setPadding(padH, padV, padH, padV);
        card.addView(footer, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        return footer;
    }

    private void addFooterButton(LinearLayout footer, View button, boolean marginEnd) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        if (marginEnd) {
            lp.rightMargin = OreUiStyle.dp(activity, 8f);
        }
        footer.addView(button, lp);
    }

    private void hideKeyboard(View view) {
        if (view == null) {
            return;
        }
        InputMethodManager imm = (InputMethodManager) activity
            .getSystemService(Context.INPUT_METHOD_SERVICE);
        if (imm != null && view.getWindowToken() != null) {
            imm.hideSoftInputFromWindow(view.getWindowToken(), 0);
        }
    }

    private void clearOverlay() {
        if (activeField != null) {
            hideKeyboard(activeField);
            activeField = null;
        }
        if (progressBar != null) {
            progressBar.setProgress(0, 0, false);
        }
        statusBody = null;
        progressWrap = null;
        progressBar = null;
        progressCount = null;
        progressPercent = null;
        statusButtons = null;
        cancelBtn = null;
        retryBtn = null;
        mode = Mode.NONE;
    }

    private void dismissNow() {
        clearOverlay();
        cancelAction = null;
        retryAction = null;
        if (root != null) {
            root.removeAllViews();
            root.setVisibility(View.GONE);
            root = null;
        }
        if (dialog != null) {
            Dialog d = dialog;
            dialog = null;
            try {
                if (d.isShowing()) {
                    d.dismiss();
                }
            } catch (RuntimeException ignored) {
                // Activity window may already be torn down.
            }
        }
    }

    private void runSafe(Runnable action) {
        if (destroyed || activity.isFinishing() || activity.isDestroyed()) {
            return;
        }
        activity.runOnUiThread(() -> {
            if (!destroyed && !activity.isFinishing() && !activity.isDestroyed()) {
                action.run();
            }
        });
    }
}
