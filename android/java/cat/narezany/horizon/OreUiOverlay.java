package cat.narezany.horizon;

import android.app.Activity;
import android.app.Dialog;
import android.content.ClipData;
import android.content.ClipboardManager;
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
    private static final int SEMANTIC_GREEN = 0xFF4ADE80;
    interface ChoiceListener {
        void onChoice(int index);
    }

    interface NameListener {
        void onSubmit(String name);
    }

    interface VersionPickListener {
        void onPicked(MojangDownloader.VersionEntry entry);
    }

    private enum Mode {
        NONE,
        STATUS,
        CHOICE,
        NAME,
        VERSIONS,
        DOWNLOAD
    }

    private final Activity activity;
    private volatile boolean destroyed;
    private Dialog dialog;
    private FrameLayout dialogHost;
    private EndPortalBackgroundView endPortalBg;
    private FrameLayout root;
    private Mode mode = Mode.NONE;

    // Insets forwarded from HorizonActivity
    private int insetLeft;
    private int insetTop;
    private int insetRight;
    private int insetBottom;
    private int insetImeBottom;

    // Version selector & download widgets
    private LinearLayout versionRow;
    private TextView versionTitle;
    private TextView versionSub;
    private OreUiStyle.OreButton versionSelectBtn;
    private OreUiStyle.OreButton downloadBtn;
    interface SourceModeListener {
        void onModeChanged(String mode);
    }
    private Runnable pickVersionAction;
    private Runnable downloadAction;
    private SourceModeListener sourceModeListener;
    private String sourceMode = MojangDownloader.SOURCE_ONLINE;
    private LinearLayout sourceModeRow;
    private OreUiStyle.OreButton onlineModeBtn;
    private OreUiStyle.OreButton localModeBtn;
    private int setupMaxPermille = 0;
    private String selectedVersionLabel = MojangDownloader.SUPPORTED_VERSION;
    private boolean selectedVersionReady = false;
    private boolean selectedVersionCompatible = true;

    // Live-updated download modal widgets
    private TextView dlStageBadge;
    private TextView dlStatusText;
    private OreUiStyle.OreProgressBar dlProgressBar;
    private TextView dlBytesText;
    private TextView dlSpeedText;
    private TextView dlPercentText;
    private TextView dlFileText;
    private TextView dlErrorText;
    private LinearLayout dlFooter;
    private OreUiStyle.OreButton dlCancelBtn;
    private OreUiStyle.OreButton dlCopyBtn;
    private OreUiStyle.OreButton dlRetryBtn;
    private OreUiStyle.OreButton dlStartBtn;
    private Runnable dlCancelAction;
    private Runnable dlRetryAction;
    private Runnable dlStartAction;

    // Minimal dark surface colors for clean loading/download states
    private static final int MINIMAL_CARD_BG = 0xFF1E1E22;
    private static final int MINIMAL_CARD_BORDER = 0xFF2A2B2F;

    private LinearLayout statusCard;
    private View statusHeader;
    private View statusHeaderAccent;
    private LinearLayout dlCard;
    private View dlHeader;
    private View dlHeaderAccent;
    private View dlStageRow;
    private View dlMetaRow;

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
    private OreUiStyle.OreButton copyLogBtn;
    private OreUiStyle.OreButton retryBtn;
    private Runnable startAction;
    private Runnable cancelAction;
    private Runnable retryAction;
    private Runnable fastLoadAction;
    private final List<TaskEntry> taskEntries = new ArrayList<>();
    private int selectedTaskIndex = 0;
    private boolean userPickedTask = false;
    private boolean lastStatusFailed = false;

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

    private void copyToClipboard(String text, OreUiStyle.OreButton btn) {
        try {
            ClipboardManager cm = (ClipboardManager) activity.getSystemService(Context.CLIPBOARD_SERVICE);
            if (cm != null) {
                cm.setPrimaryClip(ClipData.newPlainText("MoltenCraft Log", text != null ? text : ""));
            }
            if (btn != null) {
                btn.setText("Copied");
                btn.postDelayed(() -> {
                    if (!destroyed && btn != null) {
                        btn.setText("Copy Log");
                    }
                }, 1500L);
            }
        } catch (Throwable ignored) {
        }
    }

    private String buildFullStatusLog() {
        StringBuilder sb = new StringBuilder();
        if (statusBody != null && statusBody.getText() != null) {
            sb.append(statusBody.getText().toString().trim()).append("\n");
        }
        String loaderStatus = new EngineManager(activity).readLoaderStatus().trim();
        if (!loaderStatus.isEmpty() && !sb.toString().contains(loaderStatus)) {
            sb.append("\n[loader_status] ").append(loaderStatus).append("\n");
        }
        for (TaskEntry e : taskEntries) {
            sb.append("\n--- ").append(e.name).append(" [").append(e.status).append("] ---\n");
            if (e.log != null && !e.log.isEmpty()) {
                sb.append(e.log.trim()).append("\n");
            }
        }
        return sb.toString().trim();
    }

    private android.graphics.drawable.GradientDrawable makeMinimalCardBg() {
        android.graphics.drawable.GradientDrawable d = new android.graphics.drawable.GradientDrawable();
        d.setColor(MINIMAL_CARD_BG);
        d.setStroke(OreUiStyle.dp(activity, 1f), MINIMAL_CARD_BORDER);
        d.setCornerRadius(OreUiStyle.dp(activity, 8f));
        return d;
    }

    private static boolean hasLoaderProblem(String text) {
        if (text == null || text.isEmpty()) {
            return false;
        }
        String upper = text.toUpperCase(java.util.Locale.US);
        return upper.contains("FALLBACK")
            || upper.contains("DLOPEN FAILED")
            || upper.contains("PREPARING FAILED")
            || upper.contains("DOWNLOADING FAILED")
            || upper.contains("COULD NOT START");
    }

    private static boolean isVerboseSetupWall(String text) {
        if (text == null || text.isEmpty()) {
            return false;
        }
        return text.contains("Copy your own Minecraft")
            || text.contains("/sdcard/MargyMC")
            || text.contains("/sdcard/MoltenCraft")
            || text.contains("[Engine loader]")
            || text.contains("[loader_status]")
            || text.indexOf('\n') >= 0
            || text.length() > 72;
    }

    private String shortLoadingStatusLine(String text) {
        String ver = (selectedVersionLabel != null && !selectedVersionLabel.isEmpty())
            ? selectedVersionLabel : MojangDownloader.SUPPORTED_VERSION;
        if (text == null || text.trim().isEmpty() || isVerboseSetupWall(text)) {
            return "Preparing Minecraft " + ver + "...";
        }
        return text.trim();
    }

    private void applyStatusCardChrome(boolean minimal) {
        if (statusCard == null) {
            return;
        }
        if (minimal) {
            statusCard.setBackground(makeMinimalCardBg());
            int pad = OreUiStyle.dp(activity, 4f);
            statusCard.setPadding(pad, pad, pad, pad);
            if (statusHeader != null) {
                statusHeader.setBackgroundColor(Color.TRANSPARENT);
            }
            if (statusHeaderAccent != null) {
                statusHeaderAccent.setVisibility(View.GONE);
            }
            if (statusButtons != null) {
                statusButtons.setBackgroundColor(Color.TRANSPARENT);
            }
        } else {
            statusCard.setBackground(new OreUiStyle.PanelDrawable(activity, OreUiStyle.BG_PANEL));
            int border = OreUiStyle.dp(activity, 2f);
            statusCard.setPadding(border, border, border, border);
            if (statusHeader != null) {
                statusHeader.setBackground(new OreUiStyle.HeaderDrawable(activity));
            }
            if (statusHeaderAccent != null) {
                statusHeaderAccent.setVisibility(View.VISIBLE);
            }
            if (statusButtons != null) {
                statusButtons.setBackgroundColor(OreUiStyle.BG_PANEL_DARK);
            }
        }
    }

    private void applyDownloadCardChrome(boolean minimal) {
        if (dlCard == null) {
            return;
        }
        if (minimal) {
            dlCard.setBackground(makeMinimalCardBg());
            int pad = OreUiStyle.dp(activity, 6f);
            dlCard.setPadding(pad, pad, pad, pad);
            if (dlHeader != null) {
                dlHeader.setBackgroundColor(Color.TRANSPARENT);
            }
            if (dlHeaderAccent != null) {
                dlHeaderAccent.setVisibility(View.GONE);
            }
            if (dlFooter != null) {
                dlFooter.setBackgroundColor(Color.TRANSPARENT);
            }
        } else {
            dlCard.setBackground(new OreUiStyle.PanelDrawable(activity, OreUiStyle.BG_PANEL));
            int border = OreUiStyle.dp(activity, 2f);
            dlCard.setPadding(border, border, border, border);
            if (dlHeader != null) {
                dlHeader.setBackground(new OreUiStyle.HeaderDrawable(activity));
            }
            if (dlHeaderAccent != null) {
                dlHeaderAccent.setVisibility(View.VISIBLE);
            }
            if (dlFooter != null) {
                dlFooter.setBackgroundColor(OreUiStyle.BG_PANEL_DARK);
            }
        }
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

    void setVersionState(final String version, final boolean ready, final boolean compatible) {
        this.selectedVersionLabel = (version != null && !version.isEmpty())
            ? version : MojangDownloader.SUPPORTED_VERSION;
        this.selectedVersionReady = ready;
        this.selectedVersionCompatible = compatible;
        runSafe(() -> {
            updateVersionRowUi();
            if (endPortalBg != null) {
                endPortalBg.reloadForVersion(activity, selectedVersionLabel);
            }
        });
    }

    void setSetupExtraActions(final Runnable onPickVersion, final Runnable onDownload) {
        this.pickVersionAction = onPickVersion;
        this.downloadAction = onDownload;
    }

    void setSourceModeListener(final SourceModeListener listener) {
        this.sourceModeListener = listener;
    }

    void setSourceMode(final String mode) {
        this.sourceMode = MojangDownloader.SOURCE_LOCAL.equals(mode)
            ? MojangDownloader.SOURCE_LOCAL
            : MojangDownloader.SOURCE_ONLINE;
        runSafe(this::updateSourceModeUi);
    }

    private void updateSourceModeUi() {
        boolean local = MojangDownloader.SOURCE_LOCAL.equals(sourceMode);
        if (onlineModeBtn != null && localModeBtn != null) {
            onlineModeBtn.setAlpha(local ? 0.62f : 1.0f);
            localModeBtn.setAlpha(local ? 1.0f : 0.62f);
        }
        if (downloadBtn != null) {
            downloadBtn.setVisibility((!local && downloadAction != null && mode == Mode.STATUS)
                ? View.VISIBLE : View.GONE);
        }
        updateVersionRowUi();
    }

    private void updateVersionRowUi() {
        if (versionTitle == null || versionSub == null) {
            return;
        }
        EngineManager em = (activity != null) ? new EngineManager(activity) : null;
        boolean engineReady = (em != null) && em.hasVerifiedEngine(selectedVersionLabel);
        String badge = !selectedVersionCompatible
            ? "Unsupported"
            : (engineReady ? "Compatible" : "Download Engine");
        versionTitle.setText("Minecraft " + selectedVersionLabel + "  ·  " + badge);
        if (selectedVersionCompatible && engineReady) {
            versionSub.setText(selectedVersionReady
                ? "Engine & game files ready in internal storage"
                : "Download official files from Mojang to begin");
            versionSub.setTextColor(selectedVersionReady
                ? SEMANTIC_GREEN : OreUiStyle.TEXT_SECONDARY);
        } else if (selectedVersionCompatible) {
            versionSub.setText("Tap Download to fetch libhorizon-" + selectedVersionLabel + ".so & files");
            versionSub.setTextColor(OreUiStyle.TEXT_WARNING);
        } else {
            versionSub.setText("Engine targets " + MojangDownloader.SUPPORTED_VERSION
                + " and " + EngineManager.ENGINE_26_4_1_VERSION);
            versionSub.setTextColor(OreUiStyle.TEXT_WARNING);
        }
        if (downloadBtn != null) {
            downloadBtn.setText(!engineReady ? "Download Engine" : (selectedVersionReady ? "Verify" : "Download"));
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
            boolean preLaunch = done < 0 && total < 0;
            boolean loaderFallback = hasLoaderProblem(text);
            boolean failed = !preLaunch && (loaderFallback || (text != null && (
                text.startsWith("Preparing failed")
                || text.startsWith("Downloading failed")
                || text.startsWith("Could not start"))));
            boolean waiting = !preLaunch && text != null && (text.contains("Waiting for")
                || text.contains("Ready."));
            boolean determinate = !preLaunch && total > 0;
            boolean indeterminate = !preLaunch && !determinate && !failed && !waiting && !showRetry;
            boolean minimalLoading = !preLaunch && !failed && !showRetry && !waiting;

            applyStatusCardChrome(minimalLoading);

            if (minimalLoading) {
                statusBody.setText(shortLoadingStatusLine(text));
                statusBody.setTextColor(OreUiStyle.TEXT_SECONDARY);
                statusBody.setSingleLine(true);
                statusBody.setEllipsize(TextUtils.TruncateAt.END);
            } else {
                statusBody.setSingleLine(false);
                statusBody.setEllipsize(null);
                statusBody.setTextColor(failed ? OreUiStyle.TEXT_DANGER : OreUiStyle.TEXT_PRIMARY);
                statusBody.setText(text != null ? text : "");
            }

            if (fastLoadRow != null && fastLoadToggle != null && fastLoadTitle != null && fastLoadSub != null) {
                if (!minimalLoading && onToggleFastLoad != null && autoLanes > 0 && !waiting && !failed) {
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
                setupMaxPermille = 0;
                if (sourceModeRow != null) {
                    sourceModeRow.setVisibility(sourceModeListener != null ? View.VISIBLE : View.GONE);
                    updateSourceModeUi();
                }
                if (versionRow != null) {
                    updateVersionRowUi();
                    versionRow.setVisibility(pickVersionAction != null ? View.VISIBLE : View.GONE);
                }
                if (taskWrap != null) {
                    taskWrap.setVisibility(View.GONE);
                }
                progressBar.setRoundedMode(false);
                progressBar.setProgress(0, 0, false);
                progressWrap.setVisibility(View.GONE);
                statusButtons.setVisibility(View.VISIBLE);
                boolean localMode = MojangDownloader.SOURCE_LOCAL.equals(sourceMode);
                if (downloadBtn != null) {
                    downloadBtn.setVisibility((!localMode && downloadAction != null) ? View.VISIBLE : View.GONE);
                }
                if (startBtn != null) {
                    startBtn.setVisibility(View.VISIBLE);
                }
                if (copyLogBtn != null) {
                    copyLogBtn.setVisibility(loaderFallback ? View.VISIBLE : View.GONE);
                }
                retryBtn.setVisibility(View.GONE);
                cancelBtn.setText("Exit");
                cancelBtn.setVisibility(showCancel ? View.VISIBLE : View.GONE);
                return;
            }

            if (sourceModeRow != null) {
                sourceModeRow.setVisibility(View.GONE);
            }
            if (versionRow != null) {
                versionRow.setVisibility(View.GONE);
            }
            if (downloadBtn != null) {
                downloadBtn.setVisibility(View.GONE);
            }
            if (startBtn != null) {
                startBtn.setVisibility(View.GONE);
            }
            cancelBtn.setText("Cancel");
            lastStatusFailed = failed;
            updateTaskEntries(tasksPayload);

            if (determinate || indeterminate) {
                progressWrap.setVisibility(View.VISIBLE);
                progressBar.setRoundedMode(minimalLoading);
                ViewGroup.LayoutParams barLpCur = progressBar.getLayoutParams();
                if (barLpCur != null) {
                    int targetH = OreUiStyle.dp(activity, 14f);
                    if (barLpCur.height != targetH) {
                        barLpCur.height = targetH;
                        progressBar.setLayoutParams(barLpCur);
                    }
                }
                if (determinate) {
                    int rawPermille = Math.min(1000, Math.max(0, Math.round((done * 1000f) / total)));
                    if (rawPermille > setupMaxPermille) {
                        setupMaxPermille = rawPermille;
                    }
                    int shownPermille = setupMaxPermille > 0 ? setupMaxPermille : rawPermille;
                    int pct = Math.min(100, Math.max(0, Math.round(shownPermille / 10f)));
                    progressBar.setProgress(shownPermille, 1000, false);
                    progressCount.setText(minimalLoading ? "" : (done + " / " + total));
                    progressPercent.setText(pct + "%");
                    progressCount.setVisibility(minimalLoading ? View.INVISIBLE : View.VISIBLE);
                    progressPercent.setVisibility(View.VISIBLE);
                } else if (setupMaxPermille > 0 && minimalLoading) {
                    int pct = Math.min(100, Math.max(0, Math.round(setupMaxPermille / 10f)));
                    progressBar.setProgress(setupMaxPermille, 1000, false);
                    progressCount.setText("");
                    progressPercent.setText(pct + "%");
                    progressCount.setVisibility(View.INVISIBLE);
                    progressPercent.setVisibility(View.VISIBLE);
                } else {
                    progressBar.setProgress(0, 0, true);
                    progressCount.setText("");
                    progressPercent.setText("");
                    progressCount.setVisibility(View.INVISIBLE);
                    progressPercent.setVisibility(View.INVISIBLE);
                }
            } else {
                progressBar.setProgress(0, 0, false);
                progressWrap.setVisibility(View.GONE);
            }

            if (copyLogBtn != null) {
                copyLogBtn.setVisibility(failed ? View.VISIBLE : View.GONE);
            }
            boolean anyBtn = showCancel || showRetry || failed;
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
        boolean hasErrorTask = lastStatusFailed;
        for (TaskEntry e : taskEntries) {
            if ("error".equals(e.status)) {
                hasErrorTask = true;
                break;
            }
        }
        taskWrap.setVisibility(hasErrorTask ? View.VISIBLE : View.GONE);
        if (hasErrorTask) {
            renderSelectedTask();
        }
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
        boolean isLast = (idx == count - 1);
        if ("error".equals(entry.status) || (lastStatusFailed && isLast)) {
            badge = "FAILED";
            titleColor = OreUiStyle.TEXT_DANGER;
        } else if ("done".equals(entry.status)) {
            badge = "DONE";
            titleColor = SEMANTIC_GREEN;
        } else {
            badge = "RUN";
            titleColor = OreUiStyle.TEXT_WARNING;
        }
        taskTitle.setText((idx + 1) + "/" + count + " " + entry.name + " [" + badge + "]");
        taskTitle.setTextColor(titleColor);
        boolean multi = count > 1;
        if (taskPrevBtn != null) {
            taskPrevBtn.setVisibility(multi ? View.VISIBLE : View.GONE);
            taskPrevBtn.setEnabled(multi);
            taskPrevBtn.setAlpha(1.0f);
        }
        if (taskNextBtn != null) {
            taskNextBtn.setVisibility(multi ? View.VISIBLE : View.GONE);
            taskNextBtn.setEnabled(multi);
            taskNextBtn.setAlpha(1.0f);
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
            final ScrollView scroller = new ScrollView(activity);
            scroller.setFillViewport(false);
            scroller.setVerticalScrollBarEnabled(false);
            scroller.setOverScrollMode(View.OVER_SCROLL_NEVER);
            int screenW = activity.getResources().getDisplayMetrics().widthPixels;
            int symInset = Math.max(insetLeft, insetRight) * 2;
            int usableW = Math.max(OreUiStyle.dp(activity, 240f),
                screenW - symInset - OreUiStyle.dp(activity, 48f));
            int cardW = Math.min(OreUiStyle.dp(activity, 400f), usableW);
            FrameLayout.LayoutParams scrollLp = new FrameLayout.LayoutParams(
                cardW, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.CENTER);
            host.addView(scroller, scrollLp);

            FrameLayout scrollInner = new FrameLayout(activity);
            scroller.addView(scrollInner, new ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

            LinearLayout card = makeCard(scrollInner, "Your name", 400f, dismissName);

            LinearLayout bodyWrap = new LinearLayout(activity);
            bodyWrap.setOrientation(LinearLayout.VERTICAL);
            int padH = OreUiStyle.dp(activity, 12f);
            int padV = OreUiStyle.dp(activity, 8f);
            bodyWrap.setPadding(padH, padV, padH, OreUiStyle.dp(activity, 6f));

            TextView caption = OreUiStyle.makeBody(
                activity,
                "3 to 16 letters, digits or _ (as on servers)",
                OreUiStyle.TEXT_SECONDARY,
                12f
            );
            caption.setIncludeFontPadding(false);
            LinearLayout.LayoutParams capLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            capLp.bottomMargin = OreUiStyle.dp(activity, 6f);
            bodyWrap.addView(caption, capLp);

            final EditText field = OreUiStyle.makeEditText(activity, current, "Player", 16);
            field.setIncludeFontPadding(false);
            field.setMinHeight(OreUiStyle.dp(activity, 40f));
            field.setMinimumHeight(OreUiStyle.dp(activity, 40f));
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
            ok.setIncludeFontPadding(false);
            cancel.setIncludeFontPadding(false);
            ok.setMinHeight(OreUiStyle.dp(activity, 36f));
            ok.setMinimumHeight(OreUiStyle.dp(activity, 36f));
            cancel.setMinHeight(OreUiStyle.dp(activity, 36f));
            cancel.setMinimumHeight(OreUiStyle.dp(activity, 36f));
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
                    scroller.post(() -> scroller.smoothScrollTo(0, field.getBottom()));
                }
            });
        });
    }

    void showVersionPicker(
        final String currentVersion,
        final MojangDownloader downloader,
        final VersionPickListener listener,
        final Runnable onClose
    ) {
        runSafe(() -> {
            clearOverlay();
            mode = Mode.VERSIONS;

            FrameLayout host = ensureRoot(true);
            Runnable close = () -> {
                dismissNow();
                if (onClose != null) {
                    onClose.run();
                }
            };
            LinearLayout card = makeCard(host, "Select Minecraft Version", 520f, close);
            int side = OreUiStyle.dp(activity, 14f);

            // Filter row: Releases / Snapshots
            final boolean[] showSnapshots = new boolean[] { false };
            LinearLayout filterRow = new LinearLayout(activity);
            filterRow.setOrientation(LinearLayout.HORIZONTAL);
            filterRow.setPadding(side, OreUiStyle.dp(activity, 10f), side, OreUiStyle.dp(activity, 8f));

            final OreUiStyle.OreButton releasesBtn = OreUiStyle.makeButton(
                activity, "Releases", OreUiStyle.ButtonVariant.PRIMARY, null);
            final OreUiStyle.OreButton snapshotsBtn = OreUiStyle.makeButton(
                activity, "Snapshots", OreUiStyle.ButtonVariant.SECONDARY, null);
            releasesBtn.setMinHeight(OreUiStyle.dp(activity, 34f));
            releasesBtn.setMinimumHeight(OreUiStyle.dp(activity, 34f));
            snapshotsBtn.setMinHeight(OreUiStyle.dp(activity, 34f));
            snapshotsBtn.setMinimumHeight(OreUiStyle.dp(activity, 34f));
            addFooterButton(filterRow, releasesBtn, true);
            addFooterButton(filterRow, snapshotsBtn, false);
            card.addView(filterRow, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

            // Scrollable list container
            ScrollView scroll = new ScrollView(activity);
            scroll.setVerticalScrollBarEnabled(true);
            scroll.setOverScrollMode(View.OVER_SCROLL_NEVER);
            scroll.setBackground(new OreUiStyle.PanelDrawable(activity, OreUiStyle.BG_PANEL_DARK));
            int listPad = OreUiStyle.dp(activity, 8f);
            scroll.setPadding(listPad, listPad, listPad, listPad);

            final LinearLayout listWrap = new LinearLayout(activity);
            listWrap.setOrientation(LinearLayout.VERTICAL);
            scroll.addView(listWrap, new ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

            LinearLayout.LayoutParams scrollLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f);
            scrollLp.leftMargin = side;
            scrollLp.rightMargin = side;
            scrollLp.bottomMargin = OreUiStyle.dp(activity, 10f);
            card.addView(scroll, scrollLp);

            final TextView loadingText = OreUiStyle.makeBody(
                activity, "Loading official Mojang version manifest...", OreUiStyle.TEXT_SECONDARY, 12f);
            loadingText.setGravity(Gravity.CENTER);
            int loadPad = OreUiStyle.dp(activity, 20f);
            loadingText.setPadding(loadPad, loadPad, loadPad, loadPad);
            listWrap.addView(loadingText);

            final MojangDownloader.ManifestResult[] manifestHolder =
                new MojangDownloader.ManifestResult[1];

            final Runnable renderList = () -> {
                if (mode != Mode.VERSIONS) {
                    return;
                }
                listWrap.removeAllViews();
                MojangDownloader.ManifestResult manifest = manifestHolder[0];
                if (manifest == null) {
                    return;
                }
                EngineManager engineManager = new EngineManager(activity);
                int shownCount = 0;
                int maxItems = 60;
                for (final MojangDownloader.VersionEntry entry : manifest.versions) {
                    boolean engineReady = engineManager.hasVerifiedEngine(entry.id);
                    boolean supported = EngineManager.isSupportedVersion(entry.id);
                    if (!supported && !engineReady) {
                        continue;
                    }
                    boolean isSnap = "snapshot".equalsIgnoreCase(entry.type)
                        || "old_alpha".equalsIgnoreCase(entry.type)
                        || "old_beta".equalsIgnoreCase(entry.type);
                    if (showSnapshots[0] != isSnap) {
                        continue;
                    }
                    if (shownCount >= maxItems) {
                        break;
                    }
                    shownCount++;
                    boolean isCurrent = entry.id.equals(currentVersion);
                    LinearLayout row = new LinearLayout(activity);
                    row.setOrientation(LinearLayout.HORIZONTAL);
                    row.setGravity(Gravity.CENTER_VERTICAL);
                    row.setBackground(new OreUiStyle.PanelDrawable(
                        activity, isCurrent ? OreUiStyle.BG_PANEL_ELEVATED : OreUiStyle.BG_PANEL));
                    int rPadH = OreUiStyle.dp(activity, 10f);
                    int rPadV = OreUiStyle.dp(activity, 8f);
                    row.setPadding(rPadH, rPadV, rPadH, rPadV);
                    row.setClickable(true);
                    row.setOnClickListener(v -> {
                        dismissNow();
                        if (listener != null) {
                            listener.onPicked(entry);
                        }
                    });

                    LinearLayout leftCol = new LinearLayout(activity);
                    leftCol.setOrientation(LinearLayout.VERTICAL);
                    TextView idTv = OreUiStyle.makeTitle(activity, entry.id);
                    idTv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f);
                    String metaStr = entry.type + (entry.releaseDate.isEmpty() ? "" : "  ·  " + entry.releaseDate);
                    TextView metaTv = OreUiStyle.makeBody(activity, metaStr, OreUiStyle.TEXT_SECONDARY, 11f);
                    metaTv.setSingleLine(true);
                    leftCol.addView(idTv);
                    leftCol.addView(metaTv);
                    row.addView(leftCol, new LinearLayout.LayoutParams(
                        0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

                    String badgeText = EngineManager.getBadgeLabel(entry.id, engineReady);
                    int badgeColor = engineReady ? SEMANTIC_GREEN : OreUiStyle.TEXT_WARNING;
                    TextView badgeTv = OreUiStyle.makeBody(activity, badgeText, badgeColor, 10f);
                    badgeTv.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
                    row.addView(badgeTv, new LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT));

                    LinearLayout.LayoutParams rowLp = new LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
                    rowLp.bottomMargin = OreUiStyle.dp(activity, 4f);
                    listWrap.addView(row, rowLp);
                }
                if (shownCount == 0) {
                    String emptyMsg = showSnapshots[0]
                        ? "No compatible snapshots available."
                        : "No compatible releases available.";
                    TextView emptyTv = OreUiStyle.makeBody(
                        activity, emptyMsg, OreUiStyle.TEXT_SECONDARY, 12f);
                    emptyTv.setGravity(Gravity.CENTER);
                    emptyTv.setPadding(loadPad, loadPad, loadPad, loadPad);
                    listWrap.addView(emptyTv);
                }
            };

            releasesBtn.setOnClickListener(v -> {
                showSnapshots[0] = false;
                releasesBtn.setAlpha(1.0f);
                snapshotsBtn.setAlpha(0.7f);
                renderList.run();
            });
            snapshotsBtn.setOnClickListener(v -> {
                showSnapshots[0] = true;
                releasesBtn.setAlpha(0.7f);
                snapshotsBtn.setAlpha(1.0f);
                renderList.run();
            });
            snapshotsBtn.setAlpha(0.7f);

            LinearLayout footer = makeFooter(card);
            OreUiStyle.OreButton closeFooterBtn = OreUiStyle.makeButton(
                activity, "Close", OreUiStyle.ButtonVariant.SECONDARY, v -> close.run());
            closeFooterBtn.setMinHeight(OreUiStyle.dp(activity, 38f));
            closeFooterBtn.setMinimumHeight(OreUiStyle.dp(activity, 38f));
            closeFooterBtn.setIncludeFontPadding(false);
            addFooterButton(footer, closeFooterBtn, false);

            downloader.fetchManifestAsync(new MojangDownloader.ManifestCallback() {
                @Override
                public void onResult(MojangDownloader.ManifestResult manifest) {
                    manifestHolder[0] = manifest;
                    renderList.run();
                }

                @Override
                public void onError(String errorMessage) {
                    if (mode != Mode.VERSIONS) {
                        return;
                    }
                    listWrap.removeAllViews();
                    TextView errTv = OreUiStyle.makeBody(
                        activity, errorMessage, OreUiStyle.TEXT_DANGER, 12f);
                    errTv.setPadding(loadPad, loadPad, loadPad, loadPad);
                    listWrap.addView(errTv);
                }
            });
        });
    }

    void showDownloadProgress(
        final String versionId,
        final MojangDownloader.Progress p,
        final Runnable onCancel,
        final Runnable onRetry,
        final Runnable onStartSetup
    ) {
        runSafe(() -> {
            this.dlCancelAction = onCancel;
            this.dlRetryAction = onRetry;
            this.dlStartAction = onStartSetup;
            if (mode != Mode.DOWNLOAD || root == null || dlProgressBar == null) {
                buildDownloadCard(versionId);
            }
            dlStageBadge.setText(p.stage.toUpperCase(java.util.Locale.US));
            boolean isError = p.error != null && !p.error.isEmpty();
            if (isError) {
                dlStageBadge.setTextColor(OreUiStyle.TEXT_DANGER);
                dlStatusText.setText("Download failed");
                dlErrorText.setText(p.error);
                dlErrorText.setVisibility(View.VISIBLE);
            } else if (p.cancelled) {
                dlStageBadge.setTextColor(OreUiStyle.TEXT_WARNING);
                dlStatusText.setText("Download cancelled");
                dlErrorText.setVisibility(View.GONE);
            } else if (p.finished) {
                dlStageBadge.setTextColor(SEMANTIC_GREEN);
                dlStatusText.setText("Minecraft " + versionId + " downloaded and verified.");
                dlErrorText.setVisibility(View.GONE);
            } else {
                dlStageBadge.setTextColor(OreUiStyle.accentBright());
                dlStatusText.setText("Downloading Minecraft " + versionId + "...");
                dlErrorText.setVisibility(View.GONE);
            }
            boolean minimalDl = !isError && !p.cancelled && !p.finished;
            applyDownloadCardChrome(minimalDl);
            if (dlStageRow != null) {
                dlStageRow.setVisibility(minimalDl ? View.GONE : View.VISIBLE);
            }
            if (dlMetaRow != null) {
                dlMetaRow.setVisibility(minimalDl ? View.GONE : View.VISIBLE);
            }
            if (dlFileText != null) {
                dlFileText.setVisibility(minimalDl ? View.GONE : View.VISIBLE);
            }

            if (p.finished) {
                dlProgressBar.setProgress(1, 1, false);
                dlPercentText.setText("100%");
                dlBytesText.setText("Verified");
                dlSpeedText.setText("");
                dlFileText.setText(versionId);
            } else if (isError || p.cancelled) {
                dlProgressBar.setProgress(0, 0, false);
                dlPercentText.setText("");
                dlBytesText.setText("");
                dlSpeedText.setText("");
                dlFileText.setText("");
            } else if (p.overallPercent >= 0) {
                int pct = Math.min(100, Math.max(0, p.overallPercent));
                dlProgressBar.setRoundedMode(minimalDl);
                dlProgressBar.setProgress(pct, 100, false);
                dlPercentText.setText(pct + "%");
                if (minimalDl) {
                    dlStatusText.setText("Downloading Minecraft " + versionId + "...  " + pct + "%");
                }
                dlBytesText.setText(p.totalBytes > 0L
                    ? (MojangDownloader.formatBytes(p.doneBytes) + " / " + MojangDownloader.formatBytes(p.totalBytes))
                    : (p.totalFiles > 0 ? (p.doneFiles + " / " + p.totalFiles + " files") : ""));
                dlSpeedText.setText(p.bytesPerSec > 0L
                    ? MojangDownloader.formatBytes(p.bytesPerSec) + "/s" : "");
                dlFileText.setText(p.currentFile);
            } else {
                dlProgressBar.setRoundedMode(minimalDl);
                dlProgressBar.setProgress(0, 0, true);
                dlPercentText.setText("");
                dlBytesText.setText("Connecting...");
                dlSpeedText.setText("");
                dlFileText.setText(p.currentFile);
            }

            if (p.finished) {
                dlCancelBtn.setText("Back");
                dlCancelBtn.setVisibility(View.VISIBLE);
                if (dlCopyBtn != null) dlCopyBtn.setVisibility(View.GONE);
                dlRetryBtn.setVisibility(View.GONE);
                dlStartBtn.setVisibility(onStartSetup != null ? View.VISIBLE : View.GONE);
            } else if (isError || p.cancelled) {
                dlCancelBtn.setText("Close");
                dlCancelBtn.setVisibility(View.VISIBLE);
                if (dlCopyBtn != null) dlCopyBtn.setVisibility(isError ? View.VISIBLE : View.GONE);
                dlRetryBtn.setVisibility(onRetry != null ? View.VISIBLE : View.GONE);
                dlStartBtn.setVisibility(View.GONE);
            } else {
                dlCancelBtn.setText("Cancel");
                dlCancelBtn.setVisibility(View.VISIBLE);
                if (dlCopyBtn != null) dlCopyBtn.setVisibility(View.GONE);
                dlRetryBtn.setVisibility(View.GONE);
                dlStartBtn.setVisibility(View.GONE);
            }
        });
    }

    private void buildDownloadCard(String versionId) {
        clearOverlay();
        mode = Mode.DOWNLOAD;

        FrameLayout host = ensureRoot(true);
        LinearLayout card = makeCard(host, "MoltenCraft", 420f, () -> {
            if (dlCancelAction != null) {
                dlCancelAction.run();
            }
        });

        int side = OreUiStyle.dp(activity, 14f);
        LinearLayout body = new LinearLayout(activity);
        body.setOrientation(LinearLayout.VERTICAL);
        body.setPadding(side, OreUiStyle.dp(activity, 12f), side, OreUiStyle.dp(activity, 12f));

        dlCard = card;
        dlHeader = card.getChildCount() > 0 ? card.getChildAt(0) : null;
        if (dlHeader instanceof LinearLayout && ((LinearLayout) dlHeader).getChildCount() > 0) {
            dlHeaderAccent = ((LinearLayout) dlHeader).getChildAt(0);
        }
        LinearLayout stageRow = new LinearLayout(activity);
        dlStageRow = stageRow;
        stageRow.setOrientation(LinearLayout.HORIZONTAL);
        stageRow.setGravity(Gravity.CENTER_VERTICAL);
        dlStageBadge = OreUiStyle.makeBody(activity, "MANIFEST", OreUiStyle.accentBright(), 11f);
        dlStageBadge.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        dlPercentText = OreUiStyle.makeBody(activity, "", OreUiStyle.TEXT_PRIMARY, 12f);
        dlPercentText.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        dlPercentText.setGravity(Gravity.END);
        stageRow.addView(dlStageBadge, new LinearLayout.LayoutParams(
            0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        stageRow.addView(dlPercentText, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        body.addView(stageRow, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        dlStatusText = OreUiStyle.makeBody(
            activity, "Preparing download...", OreUiStyle.TEXT_PRIMARY, 13f);
        LinearLayout.LayoutParams statusLp = new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        statusLp.topMargin = OreUiStyle.dp(activity, 4f);
        statusLp.bottomMargin = OreUiStyle.dp(activity, 10f);
        body.addView(dlStatusText, statusLp);

        dlProgressBar = new OreUiStyle.OreProgressBar(activity);
        dlProgressBar.setRoundedMode(true);
        LinearLayout.LayoutParams barLp = new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, OreUiStyle.dp(activity, 14f));
        barLp.bottomMargin = OreUiStyle.dp(activity, 6f);
        body.addView(dlProgressBar, barLp);

        LinearLayout metaRow = new LinearLayout(activity);
        dlMetaRow = metaRow;
        metaRow.setOrientation(LinearLayout.HORIZONTAL);
        dlBytesText = OreUiStyle.makeBody(activity, "", OreUiStyle.TEXT_SECONDARY, 12f);
        dlBytesText.setTypeface(Typeface.MONOSPACE);
        dlSpeedText = OreUiStyle.makeBody(activity, "", OreUiStyle.TEXT_SECONDARY, 12f);
        dlSpeedText.setTypeface(Typeface.MONOSPACE);
        dlSpeedText.setGravity(Gravity.END);
        metaRow.addView(dlBytesText, new LinearLayout.LayoutParams(
            0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        metaRow.addView(dlSpeedText, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        body.addView(metaRow, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        dlFileText = OreUiStyle.makeBody(activity, "", OreUiStyle.TEXT_MUTED, 11f);
        dlFileText.setTypeface(Typeface.MONOSPACE);
        dlFileText.setSingleLine(true);
        dlFileText.setEllipsize(TextUtils.TruncateAt.MIDDLE);
        LinearLayout.LayoutParams fileLp = new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, OreUiStyle.dp(activity, 18f));
        fileLp.topMargin = OreUiStyle.dp(activity, 6f);
        body.addView(dlFileText, fileLp);

        dlErrorText = OreUiStyle.makeBody(activity, "", OreUiStyle.TEXT_DANGER, 12f);
        dlErrorText.setBackground(new OreUiStyle.PanelDrawable(activity, OreUiStyle.BG_PANEL_DARK));
        int errPad = OreUiStyle.dp(activity, 10f);
        dlErrorText.setPadding(errPad, errPad, errPad, errPad);
        dlErrorText.setVisibility(View.GONE);
        LinearLayout.LayoutParams errLp = new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        errLp.topMargin = OreUiStyle.dp(activity, 8f);
        body.addView(dlErrorText, errLp);

        card.addView(body, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        LinearLayout footer = makeFooter(card);
        dlFooter = footer;
        dlStartBtn = OreUiStyle.makeButton(
            activity, "Start Setup", OreUiStyle.ButtonVariant.PRIMARY, v -> {
                if (dlStartAction != null) {
                    dlStartAction.run();
                }
            });
        dlCopyBtn = OreUiStyle.makeButton(
            activity, "Copy Log", OreUiStyle.ButtonVariant.SECONDARY, v -> {
                String msg = (dlErrorText != null && dlErrorText.getText() != null)
                    ? dlErrorText.getText().toString()
                    : "";
                copyToClipboard(msg, dlCopyBtn);
            });
        dlRetryBtn = OreUiStyle.makeButton(
            activity, "Retry", OreUiStyle.ButtonVariant.PRIMARY, v -> {
                if (dlRetryAction != null) {
                    dlRetryAction.run();
                }
            });
        dlCancelBtn = OreUiStyle.makeButton(
            activity, "Cancel", OreUiStyle.ButtonVariant.DANGER, v -> {
                if (dlCancelAction != null) {
                    dlCancelAction.run();
                }
            });
        addFooterButton(footer, dlStartBtn, true);
        addFooterButton(footer, dlCopyBtn, false);
        addFooterButton(footer, dlRetryBtn, true);
        addFooterButton(footer, dlCancelBtn, false);
        dlCopyBtn.setVisibility(View.GONE);
        dlStartBtn.setVisibility(View.GONE);
        dlRetryBtn.setVisibility(View.GONE);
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
        LinearLayout card = makeCard(host, "MoltenCraft", 440f);
        statusCard = card;
        statusHeader = card.getChildCount() > 0 ? card.getChildAt(0) : null;
        if (statusHeader instanceof LinearLayout && ((LinearLayout) statusHeader).getChildCount() > 0) {
            statusHeaderAccent = ((LinearLayout) statusHeader).getChildAt(0);
        }

        ScrollView scroll = makeScrollBody(card);
        statusBody = OreUiStyle.makeBody(activity, "", OreUiStyle.TEXT_PRIMARY, 13f);
        scroll.addView(statusBody);

        int side = OreUiStyle.dp(activity, 14f);

        // Source mode toggle: Online Download (default) vs Local Files
        sourceModeRow = new LinearLayout(activity);
        sourceModeRow.setOrientation(LinearLayout.HORIZONTAL);
        sourceModeRow.setGravity(Gravity.CENTER_VERTICAL);
        onlineModeBtn = OreUiStyle.makeButton(
            activity, "Online Download", OreUiStyle.ButtonVariant.PRIMARY, v -> {
                if (sourceModeListener != null) {
                    sourceModeListener.onModeChanged(MojangDownloader.SOURCE_ONLINE);
                }
            });
        localModeBtn = OreUiStyle.makeButton(
            activity, "Local Files", OreUiStyle.ButtonVariant.SECONDARY, v -> {
                if (sourceModeListener != null) {
                    sourceModeListener.onModeChanged(MojangDownloader.SOURCE_LOCAL);
                }
            });
        int modeH = OreUiStyle.dp(activity, 34f);
        onlineModeBtn.setMinHeight(modeH);
        onlineModeBtn.setMinimumHeight(modeH);
        localModeBtn.setMinHeight(modeH);
        localModeBtn.setMinimumHeight(modeH);
        onlineModeBtn.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
        localModeBtn.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
        addFooterButton(sourceModeRow, onlineModeBtn, true);
        addFooterButton(sourceModeRow, localModeBtn, false);
        sourceModeRow.setVisibility(View.GONE);
        LinearLayout.LayoutParams smLp = new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        smLp.leftMargin = side;
        smLp.rightMargin = side;
        smLp.bottomMargin = OreUiStyle.dp(activity, 8f);
        card.addView(sourceModeRow, smLp);

        // Version selector row (Version & Updates)
        versionRow = new LinearLayout(activity);
        versionRow.setOrientation(LinearLayout.HORIZONTAL);
        versionRow.setGravity(Gravity.CENTER_VERTICAL);
        versionRow.setBackground(new OreUiStyle.PanelDrawable(activity, OreUiStyle.BG_PANEL_DARK));
        int vPadH = OreUiStyle.dp(activity, 12f);
        int vPadV = OreUiStyle.dp(activity, 10f);
        versionRow.setPadding(vPadH, vPadV, vPadH, vPadV);
        versionRow.setClickable(true);
        versionRow.setOnClickListener(v -> {
            if (pickVersionAction != null) {
                pickVersionAction.run();
            }
        });

        LinearLayout vTextWrap = new LinearLayout(activity);
        vTextWrap.setOrientation(LinearLayout.VERTICAL);
        versionTitle = OreUiStyle.makeTitle(activity, "Minecraft " + selectedVersionLabel);
        versionTitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f);
        versionSub = OreUiStyle.makeBody(activity, "", OreUiStyle.TEXT_SECONDARY, 11f);
        versionSub.setSingleLine(true);
        versionSub.setEllipsize(TextUtils.TruncateAt.END);
        vTextWrap.addView(versionTitle, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        vTextWrap.addView(versionSub, new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        versionRow.addView(vTextWrap, new LinearLayout.LayoutParams(
            0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        versionSelectBtn = OreUiStyle.makeButton(
            activity, "Version & Updates", OreUiStyle.ButtonVariant.SECONDARY, v -> {
                if (pickVersionAction != null) {
                    pickVersionAction.run();
                }
            });
        versionSelectBtn.setMinWidth(OreUiStyle.dp(activity, 68f));
        versionSelectBtn.setMinimumWidth(OreUiStyle.dp(activity, 68f));
        versionSelectBtn.setMinHeight(OreUiStyle.dp(activity, 32f));
        versionSelectBtn.setMinimumHeight(OreUiStyle.dp(activity, 32f));
        versionSelectBtn.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f);
        LinearLayout.LayoutParams vBtnLp = new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        vBtnLp.leftMargin = OreUiStyle.dp(activity, 10f);
        versionRow.addView(versionSelectBtn, vBtnLp);
        versionRow.setVisibility(View.GONE);
        LinearLayout.LayoutParams vRowLp = new LinearLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        vRowLp.leftMargin = side;
        vRowLp.rightMargin = side;
        vRowLp.bottomMargin = OreUiStyle.dp(activity, 8f);
        card.addView(versionRow, vRowLp);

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
            "<",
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
        taskPrevBtn.setIncludeFontPadding(false);
        taskPrevBtn.setVisibility(View.GONE);

        taskNextBtn = OreUiStyle.makeButton(
            activity,
            ">",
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
        taskNextBtn.setIncludeFontPadding(false);
        taskNextBtn.setVisibility(View.GONE);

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
            ViewGroup.LayoutParams.MATCH_PARENT, OreUiStyle.dp(activity, 56f));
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
        copyLogBtn = OreUiStyle.makeButton(
            activity, "Copy Log", OreUiStyle.ButtonVariant.SECONDARY, v ->
                copyToClipboard(buildFullStatusLog(), copyLogBtn));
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
        downloadBtn = OreUiStyle.makeButton(
            activity, "Download", OreUiStyle.ButtonVariant.SECONDARY, v -> {
                if (downloadAction != null) {
                    downloadAction.run();
                }
            });
        addFooterButton(statusButtons, downloadBtn, true);
        addFooterButton(statusButtons, startBtn, true);
        addFooterButton(statusButtons, copyLogBtn, false);
        addFooterButton(statusButtons, retryBtn, true);
        addFooterButton(statusButtons, cancelBtn, false);
        downloadBtn.setVisibility(View.GONE);
        startBtn.setVisibility(View.GONE);
        copyLogBtn.setVisibility(View.GONE);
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
        if (dialogHost == null || root == null) {
            dialogHost = new FrameLayout(activity);
            endPortalBg = new EndPortalBackgroundView(activity);
            dialogHost.addView(endPortalBg, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
            root = new FrameLayout(activity);
            root.setClickable(true);
            root.setFocusable(true);
            root.setFocusableInTouchMode(true);
            dialogHost.addView(root, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
            dialog.setContentView(dialogHost, new ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        }
        dialog.setCancelable(mode == Mode.NAME);
        root.removeAllViews();
        root.setBackgroundColor(dim ? 0x55000000 : Color.TRANSPARENT);
        if (endPortalBg != null) {
            endPortalBg.reloadForVersion(activity, selectedVersionLabel);
        }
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
        int baseV = (insetImeBottom > 0) ? OreUiStyle.dp(activity, 6f) : base;
        root.setPadding(padL, insetTop + baseV, padR, bottomSafe + baseV);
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
        if (button instanceof TextView) {
            ((TextView) button).setIncludeFontPadding(false);
        }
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
        versionRow = null;
        versionTitle = null;
        versionSub = null;
        versionSelectBtn = null;
        downloadBtn = null;
        dlStageBadge = null;
        dlStatusText = null;
        dlProgressBar = null;
        dlBytesText = null;
        dlSpeedText = null;
        dlPercentText = null;
        dlFileText = null;
        dlErrorText = null;
        dlCancelBtn = null;
        dlRetryBtn = null;
        dlStartBtn = null;
        statusCard = null;
        statusHeader = null;
        statusHeaderAccent = null;
        dlCard = null;
        dlFooter = null;
        sourceModeRow = null;
        onlineModeBtn = null;
        localModeBtn = null;
        dlHeader = null;
        dlHeaderAccent = null;
        dlStageRow = null;
        dlMetaRow = null;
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
        if (dialogHost != null) {
            dialogHost.removeAllViews();
            dialogHost = null;
        }
        endPortalBg = null;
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
