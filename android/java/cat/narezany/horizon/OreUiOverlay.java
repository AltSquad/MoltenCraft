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
import java.util.ArrayList;
import java.util.List;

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
    private LinearLayout fastLoadRow;
    private TextView fastLoadTitle;
    private TextView fastLoadSub;
    private OreUiStyle.OreToggle fastLoadToggle;
    private LinearLayout taskWrap;
    private OreUiStyle.OreButton taskPrevBtn;
    private OreUiStyle.OreButton taskNextBtn;
    private TextView taskTitle;
    private ScrollView taskLogScroll;
    private TextView taskLogBody;
    private LinearLayout progressWrap;
    private OreUiStyle.OreProgressBar progressBar;
    private TextView progressCount;
    private TextView progressPercent;
    private LinearLayout statusButtons;
    private OreUiStyle.OreButton startBtn;
    private OreUiStyle.OreButton cancelBtn;
    private OreUiStyle.OreButton retryBtn;
    private Runnable startAction;
    private Runnable cancelAction;
    private Runnable retryAction;
    private Runnable fastLoadAction;
    private final List<TaskEntry> taskEntries = new ArrayList<>();
    private int selectedTaskIndex = 0;
    private boolean userPickedTask = false;

    private static final class TaskEntry {
        final String name;
        final String status;
        final String log;

        TaskEntry(String name, String status, String log) {
            this.name = name;
            this.status = status;
            this.log = log;
        }
    }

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
        showProgressExt(text, done, total, showCancel, showRetry, false, 0, "", onCancel, onRetry, null, null);
    }

    void showProgressExt(
        final String text,
        final int done,
        final int total,
        final boolean showCancel,
        final boolean showRetry,
        final boolean fastLoad,
        final int autoLanes,
        final String tasksPayload,
        final Runnable onCancel,
        final Runnable onRetry,
        final Runnable onToggleFastLoad,
        final Runnable onStart
    ) {
        runSafe(() -> {
            this.cancelAction = onCancel;
            this.retryAction = onRetry;
            this.fastLoadAction = onToggleFastLoad;
            this.startAction = onStart;
            if (mode != Mode.STATUS || root == null || statusBody == null) {
                buildStatusCard();
            }
            statusBody.setText(text != null ? text : "");

            boolean preLaunch = done < 0 && total < 0;
            boolean failed = !preLaunch && text != null && (text.startsWith("Preparing failed")
                || text.startsWith("Downloading failed")
                || text.startsWith("Could not start"));
            boolean waiting = !preLaunch && text != null && (text.contains("Waiting for")
                || text.contains("Ready."));
            boolean determinate = !preLaunch && total > 0;
            boolean indeterminate = !preLaunch && !determinate && !failed && !waiting && !showRetry;

            if (fastLoadRow != null && fastLoadToggle != null && fastLoadTitle != null && fastLoadSub != null) {
                if (onToggleFastLoad != null && autoLanes > 0 && !waiting && !failed) {
                    fastLoadToggle.setChecked(fastLoad);
                    fastLoadTitle.setText("Fast loading");
                    if (fastLoad) {
                        fastLoadSub.setText("Parallel mode (Auto " + autoLanes + "x)");
                        fastLoadSub.setTextColor(OreUiStyle.accentBright());
                    } else {
                        fastLoadSub.setText("Stable single-lane mode (1x)");
                        fastLoadSub.setTextColor(OreUiStyle.TEXT_SECONDARY);
                    }
                    fastLoadRow.setVisibility(View.VISIBLE);
                } else {
                    fastLoadRow.setVisibility(View.GONE);
                }
            }

            if (preLaunch) {
                if (taskWrap != null) {
                    taskWrap.setVisibility(View.GONE);
                }
                progressBar.setProgress(0, 0, false);
                progressWrap.setVisibility(View.GONE);
                statusButtons.setVisibility(View.VISIBLE);
                if (startBtn != null) {
                    startBtn.setVisibility(View.VISIBLE);
                }
                retryBtn.setVisibility(View.GONE);
                cancelBtn.setText("Exit");
                cancelBtn.setVisibility(showCancel ? View.VISIBLE : View.GONE);
                return;
            }

            if (startBtn != null) {
                startBtn.setVisibility(View.GONE);
            }
            cancelBtn.setText("Cancel");
            updateTaskEntries(tasksPayload);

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

    private void updateTaskEntries(String payload) {
        taskEntries.clear();
        if (payload != null && !payload.isEmpty()) {
            String[] chunks = payload.split("\u001e");
            for (String chunk : chunks) {
                if (chunk == null || chunk.isEmpty()) {
                    continue;
                }
                String[] parts = chunk.split("\u001f", 3);
                String name = parts.length > 0 ? parts[0] : "Task";
                String status = parts.length > 1 ? parts[1] : "running";
                String log = parts.length > 2 ? parts[2] : "";
                taskEntries.add(new TaskEntry(name, status, log));
            }
        }
        if (taskWrap == null) {
            return;
        }
        if (taskEntries.isEmpty()) {
            taskWrap.setVisibility(View.GONE);
            selectedTaskIndex = 0;
            userPickedTask = false;
            return;
        }
        if (!userPickedTask) {
            int activeIdx = taskEntries.size() - 1;
            for (int i = 0; i < taskEntries.size(); i++) {
                if ("running".equals(taskEntries.get(i).status)) {
                    activeIdx = i;
                    break;
                }
            }
            selectedTaskIndex = activeIdx;
        } else if (selectedTaskIndex >= taskEntries.size()) {
            selectedTaskIndex = taskEntries.size() - 1;
        } else if (selectedTaskIndex < 0) {
            selectedTaskIndex = 0;
        }
        taskWrap.setVisibility(View.VISIBLE);
        renderSelectedTask();
    }

    private void renderSelectedTask() {
        if (taskEntries.isEmpty() || taskTitle == null || taskLogBody == null) {
            return;
        }
        int count = taskEntries.size();
        int idx = Math.max(0, Math.min(selectedTaskIndex, count - 1));
        selectedTaskIndex = idx;
        TaskEntry entry = taskEntries.get(idx);
        String badge;
        int titleColor;
        if ("done".equals(entry.status)) {
            badge = "DONE";
            titleColor = OreUiStyle.accentBright();
        } else if ("error".equals(entry.status)) {
            badge = "ERR";
            titleColor = OreUiStyle.TEXT_DANGER;
        } else {
            badge = "RUN";
            titleColor = OreUiStyle.TEXT_WARNING;
        }
        taskTitle.setText((idx + 1) + "/" + count + " " + entry.name + " [" + badge + "]");
        taskTitle.setTextColor(titleColor);
        boolean multi = count > 1;
        if (taskPrevBtn != null) {
            taskPrevBtn.setEnabled(multi);
            taskPrevBtn.setAlpha(multi ? 1.0f : 0.45f);
        }
        if (taskNextBtn != null) {
            taskNextBtn.setEnabled(multi);
            taskNextBtn.setAlpha(multi ? 1.0f : 0.45f);
        }
        taskLogBody.setText(entry.log != null ? entry.log : "");
        if (taskLogScroll != null) {
            taskLogScroll.post(() -> {
                if (taskLogScroll != null) {
                    taskLogScroll.fullScroll(View.FOCUS_DOWN);
                }
            });
        }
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
            final Runnable dismissName = () -> {
                if (activeField != null) {
                    hideKeyboard(activeField);
                }
                dismissNow();
            };
            LinearLayout card = makeCard(host, "Your name", 400f, dismissName);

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
        LinearLayout card = makeCard(host, "MoltenCraft", 520f);

        ScrollView scroll = makeScrollBody(card);
        statusBody = OreUiStyle.makeBody(activity, "", OreUiStyle.TEXT_PRIMARY, 13f);
        scroll.addView(statusBody);

        int side = OreUiStyle.dp(activity, 14f);

        // Bedrock Ore UI Fast Load toggle row (track + sliding square thumb)
        fastLoadRow = new LinearLayout(activity);
        fastLoadRow.setOrientation(LinearLayout.HORIZONTAL);
        fastLoadRow.setGravity(Gravity.CENTER_VERTICAL);
        fastLoadRow.setBackground(new OreUiStyle.PanelDrawable(activity, OreUiStyle.BG_PANEL_DARK));
        int rowPadH = OreUiStyle.dp(activity, 12f);
        int rowPadV = OreUiStyle.dp(activity, 10f);
        fastLoadRow.setPadding(rowPadH, rowPadV, rowPadH, rowPadV);
        fastLoadRow.setClickable(true);
        fastLoadRow.setOnClickListener(v -> {
            if (fastLoadAction != null) {
                fastLoadAction.run();
            }
        });

        LinearLayout fastLoadTextWrap = new LinearLayout(activity);
        fastLoadTextWrap.setOrientation(LinearLayout.VERTICAL);
        fastLoadTitle = OreUiStyle.makeTitle(activity, "Fast loading");
        fastLoadTitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f);
        fastLoadSub = OreUiStyle.makeBody(activity, "Parallel mode", OreUiStyle.TEXT_SECONDARY, 11f);
        fastLoadTextWrap.addView(fastLoadTitle, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        fastLoadTextWrap.addView(fastLoadSub, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        fastLoadRow.addView(fastLoadTextWrap, new LinearLayout.LayoutParams(
            0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        fastLoadToggle = new OreUiStyle.OreToggle(activity);
        fastLoadToggle.setOnClickListener(v -> {
            if (fastLoadAction != null) {
                fastLoadAction.run();
            }
        });
        LinearLayout.LayoutParams togLp = new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        togLp.leftMargin = OreUiStyle.dp(activity, 12f);
        fastLoadRow.addView(fastLoadToggle, togLp);

        fastLoadRow.setVisibility(View.GONE);
        LinearLayout.LayoutParams fastRowLp = new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        fastRowLp.leftMargin = side;
        fastRowLp.rightMargin = side;
        fastRowLp.bottomMargin = OreUiStyle.dp(activity, 10f);
        card.addView(fastLoadRow, fastRowLp);

        // Parallel task log viewer with crisp Ore UI chevron buttons
        taskWrap = new LinearLayout(activity);
        taskWrap.setOrientation(LinearLayout.VERTICAL);
        taskWrap.setPadding(side, 0, side, OreUiStyle.dp(activity, 8f));

        LinearLayout taskHeader = new LinearLayout(activity);
        taskHeader.setOrientation(LinearLayout.HORIZONTAL);
        taskHeader.setGravity(Gravity.CENTER_VERTICAL);
        int arrowW = OreUiStyle.dp(activity, 36f);
        int arrowH = OreUiStyle.dp(activity, 30f);

        taskPrevBtn = OreUiStyle.makeButton(
            activity,
            "",
            OreUiStyle.ButtonVariant.SECONDARY,
            v -> {
                if (!taskEntries.isEmpty()) {
                    userPickedTask = true;
                    selectedTaskIndex = (selectedTaskIndex + taskEntries.size() - 1) % taskEntries.size();
                    renderSelectedTask();
                }
            }
        );
        taskPrevBtn.setPadding(0, 0, 0, 0);
        taskPrevBtn.setMinWidth(arrowW);
        taskPrevBtn.setMinHeight(arrowH);
        taskPrevBtn.setForeground(new OreUiStyle.OreChevronDrawable(activity, false));

        taskNextBtn = OreUiStyle.makeButton(
            activity,
            "",
            OreUiStyle.ButtonVariant.SECONDARY,
            v -> {
                if (!taskEntries.isEmpty()) {
                    userPickedTask = true;
                    selectedTaskIndex = (selectedTaskIndex + 1) % taskEntries.size();
                    renderSelectedTask();
                }
            }
        );
        taskNextBtn.setPadding(0, 0, 0, 0);
        taskNextBtn.setMinWidth(arrowW);
        taskNextBtn.setMinHeight(arrowH);
        taskNextBtn.setForeground(new OreUiStyle.OreChevronDrawable(activity, true));

        taskTitle = OreUiStyle.makeBody(activity, "", OreUiStyle.TEXT_WARNING, 12f);
        taskTitle.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        taskTitle.setGravity(Gravity.CENTER);
        taskTitle.setSingleLine(true);
        taskTitle.setEllipsize(TextUtils.TruncateAt.END);

        taskHeader.addView(taskPrevBtn, new LinearLayout.LayoutParams(arrowW, arrowH));
        LinearLayout.LayoutParams titleLp = new LinearLayout.LayoutParams(
            0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
        titleLp.leftMargin = OreUiStyle.dp(activity, 6f);
        titleLp.rightMargin = OreUiStyle.dp(activity, 6f);
        taskHeader.addView(taskTitle, titleLp);
        taskHeader.addView(taskNextBtn, new LinearLayout.LayoutParams(arrowW, arrowH));
        taskWrap.addView(taskHeader, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        taskLogScroll = new ScrollView(activity);
        taskLogScroll.setBackground(new OreUiStyle.PanelDrawable(activity, OreUiStyle.BG_PANEL_DARK));
        int logPad = OreUiStyle.dp(activity, 8f);
        taskLogScroll.setPadding(logPad, logPad, logPad, logPad);
        taskLogScroll.setVerticalScrollBarEnabled(true);
        taskLogScroll.setOverScrollMode(View.OVER_SCROLL_NEVER);
        taskLogBody = OreUiStyle.makeBody(activity, "", OreUiStyle.TEXT_SECONDARY, 11f);
        taskLogBody.setTypeface(Typeface.MONOSPACE);
        taskLogScroll.addView(taskLogBody);
        LinearLayout.LayoutParams logLp = new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, OreUiStyle.dp(activity, 76f));
        logLp.topMargin = OreUiStyle.dp(activity, 4f);
        taskWrap.addView(taskLogScroll, logLp);
        taskWrap.setVisibility(View.GONE);
        card.addView(taskWrap, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        progressWrap = new LinearLayout(activity);
        progressWrap.setOrientation(LinearLayout.VERTICAL);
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
        startBtn = OreUiStyle.makeButton(
            activity, "Start Setup", OreUiStyle.ButtonVariant.PRIMARY, v -> {
                if (startAction != null) {
                    startAction.run();
                }
            });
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
        addFooterButton(statusButtons, startBtn, true);
        addFooterButton(statusButtons, retryBtn, true);
        addFooterButton(statusButtons, cancelBtn, false);
        startBtn.setVisibility(View.GONE);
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
        int screenW = activity.getResources().getDisplayMetrics().widthPixels;
        int symH = Math.max(insetLeft, insetRight) + base;
        int padL = insetLeft + base;
        int padR = insetRight + base;
        // Keep modal card visually centered across the full screen on phones with a side cutout.
        if (screenW - symH * 2 >= OreUiStyle.dp(activity, 280f)) {
            padL = symH;
            padR = symH;
        }
        root.setPadding(padL, insetTop + base, padR, bottomSafe + base);
    }

    private LinearLayout makeCard(FrameLayout host, String title, float maxWidthDp) {
        return makeCard(host, title, maxWidthDp, null);
    }

    private LinearLayout makeCard(FrameLayout host, String title, float maxWidthDp, Runnable onClose) {
        LinearLayout card = new LinearLayout(activity);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(new OreUiStyle.PanelDrawable(activity, OreUiStyle.BG_PANEL));
        int border = OreUiStyle.dp(activity, 2f);
        card.setPadding(border, border, border, border);
        card.setClickable(true);

        int screenW = activity.getResources().getDisplayMetrics().widthPixels;
        int symInset = Math.max(insetLeft, insetRight) * 2;
        int usableW = Math.max(OreUiStyle.dp(activity, 240f),
            screenW - symInset - OreUiStyle.dp(activity, 48f));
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
        accent.setBackgroundColor(OreUiStyle.accentBright());
        LinearLayout.LayoutParams accentLp = new LinearLayout.LayoutParams(
            OreUiStyle.dp(activity, 6f), OreUiStyle.dp(activity, 14f));
        accentLp.rightMargin = OreUiStyle.dp(activity, 8f);
        header.addView(accent, accentLp);

        TextView titleView = OreUiStyle.makeTitle(activity, title);
        titleView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 15f);
        header.addView(titleView, new LinearLayout.LayoutParams(
            0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        if (onClose != null) {
            OreUiStyle.OreButton closeBtn = OreUiStyle.makeButton(
                activity, "X", OreUiStyle.ButtonVariant.SECONDARY, v -> onClose.run());
            int closeSize = OreUiStyle.dp(activity, 28f);
            closeBtn.setPadding(0, 0, 0, 0);
            closeBtn.setMinWidth(0);
            closeBtn.setMinimumWidth(0);
            closeBtn.setMinHeight(0);
            closeBtn.setMinimumHeight(0);
            closeBtn.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
            LinearLayout.LayoutParams closeLp = new LinearLayout.LayoutParams(closeSize, closeSize);
            closeLp.leftMargin = OreUiStyle.dp(activity, 8f);
            header.addView(closeBtn, closeLp);
        }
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
        fastLoadRow = null;
        fastLoadTitle = null;
        fastLoadSub = null;
        fastLoadToggle = null;
        taskWrap = null;
        taskPrevBtn = null;
        taskNextBtn = null;
        taskTitle = null;
        taskLogScroll = null;
        taskLogBody = null;
        progressWrap = null;
        progressBar = null;
        progressCount = null;
        progressPercent = null;
        statusButtons = null;
        startBtn = null;
        cancelBtn = null;
        retryBtn = null;
        taskEntries.clear();
        selectedTaskIndex = 0;
        userPickedTask = false;
        mode = Mode.NONE;
    }

    private void dismissNow() {
        clearOverlay();
        startAction = null;
        cancelAction = null;
        retryAction = null;
        fastLoadAction = null;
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
