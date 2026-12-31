#include <android/log.h>
#include <android/native_activity.h>
#include <ctype.h>
#include <dlfcn.h>
#include <jni.h>
#include <limits.h>
#include <pthread.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>

#define LOG_TAG "MoltenLoader"
#define LOGI(...) __android_log_print(ANDROID_LOG_INFO, LOG_TAG, __VA_ARGS__)
#define LOGW(...) __android_log_print(ANDROID_LOG_WARN, LOG_TAG, __VA_ARGS__)
#define LOGE(...) __android_log_print(ANDROID_LOG_ERROR, LOG_TAG, __VA_ARGS__)

static pthread_mutex_t g_lock = PTHREAD_MUTEX_INITIALIZER;
static void *g_engine_handle = NULL;
static char g_loaded_version[64] = "26.3";

static bool is_valid_version_token(const char *s) {
    if (!s || s[0] == '\0') {
        return false;
    }
    size_t len = strlen(s);
    if (len >= 48) {
        return false;
    }
    if (strstr(s, "..") != NULL) {
        return false;
    }
    for (size_t i = 0; i < len; ++i) {
        unsigned char c = (unsigned char)s[i];
        if (!isalnum(c) && c != '.' && c != '_' && c != '-') {
            return false;
        }
    }
    return true;
}

static bool file_exists(const char *path) {
    struct stat st;
    return path && stat(path, &st) == 0 && S_ISREG(st.st_mode);
}

static bool file_size_at_least(const char *path, off_t min_bytes) {
    struct stat st;
    return path && stat(path, &st) == 0 && S_ISREG(st.st_mode) && st.st_size >= min_bytes;
}

static bool has_prepared_resources(const char *internal_data_path, const char *version) {
    if (!internal_data_path || !version || version[0] == '\0') {
        return false;
    }
    char res_path[PATH_MAX];
    int n = snprintf(res_path, sizeof(res_path),
                     "%s/.local/horizon-client/%s/horizon-resources.json",
                     internal_data_path, version);
    return n > 0 && (size_t)n < sizeof(res_path) && file_exists(res_path);
}

static bool has_zip_magic(const char *path) {
    FILE *f = fopen(path, "rb");
    if (!f) {
        return false;
    }
    unsigned char magic[4] = {0, 0, 0, 0};
    size_t n = fread(magic, 1, 4, f);
    fclose(f);
    return n == 4 && magic[0] == 0x50 && magic[1] == 0x4b && magic[2] == 0x03 && magic[3] == 0x04;
}

static bool has_prepare_kit(const char *internal_data_path, const char *version) {
    if (!internal_data_path || !version || version[0] == '\0') {
        return false;
    }
    char zip_path[PATH_MAX];
    int n = snprintf(zip_path, sizeof(zip_path),
                     "%s/engines/%s/prepare.zip",
                     internal_data_path, version);
    return n > 0
        && (size_t)n < sizeof(zip_path)
        && file_size_at_least(zip_path, (off_t)1024)
        && has_zip_magic(zip_path);
}

static bool has_elf_magic(const char *path) {
    FILE *f = fopen(path, "rb");
    if (!f) {
        return false;
    }
    unsigned char magic[4] = {0, 0, 0, 0};
    size_t n = fread(magic, 1, 4, f);
    fclose(f);
    return n == 4 && magic[0] == 0x7f && magic[1] == 'E' && magic[2] == 'L' && magic[3] == 'F';
}

static void write_loader_status(const char *internal_data_path,
                                const char *selected,
                                const char *path,
                                bool exists,
                                bool elf_ok,
                                const char *result) {
    if (!internal_data_path) {
        return;
    }
    char dir_path[PATH_MAX];
    int dn = snprintf(dir_path, sizeof(dir_path), "%s/engines", internal_data_path);
    if (dn > 0 && (size_t)dn < sizeof(dir_path)) {
        mkdir(dir_path, 0755);
    }
    char status_path[PATH_MAX];
    int sn = snprintf(status_path, sizeof(status_path), "%s/engines/loader_status.txt", internal_data_path);
    if (sn <= 0 || (size_t)sn >= sizeof(status_path)) {
        return;
    }
    FILE *f = fopen(status_path, "wb");
    if (!f) {
        LOGW("Could not write loader_status.txt at %s", status_path);
        return;
    }
    fprintf(f, "selected=%s | path=%s | exists=%s | elf=%s | result=%s\n",
            selected ? selected : "(none)",
            path ? path : "(bundled)",
            exists ? "yes" : "no",
            elf_ok ? "yes" : "no",
            result ? result : "unknown");
    fclose(f);
    chmod(status_path, 0644);
}

static bool read_selected_version(const char *internal_data_path, char *out, size_t out_size) {
    if (!internal_data_path || !out || out_size == 0) {
        return false;
    }
    char marker[PATH_MAX];
    int n = snprintf(marker, sizeof(marker), "%s/engines/selected_version.txt", internal_data_path);
    if (n <= 0 || (size_t)n >= sizeof(marker)) {
        return false;
    }
    FILE *f = fopen(marker, "rb");
    if (!f) {
        return false;
    }
    size_t r = fread(out, 1, out_size - 1, f);
    fclose(f);
    out[r] = '\0';
    while (r > 0 && (out[r - 1] == '\n' || out[r - 1] == '\r' || out[r - 1] == ' ' || out[r - 1] == '\t')) {
        out[--r] = '\0';
    }
    char *start = out;
    while (*start == ' ' || *start == '\t') {
        ++start;
    }
    if (start != out) {
        memmove(out, start, strlen(start) + 1);
    }
    return is_valid_version_token(out);
}

static void *load_engine_locked(const char *internal_data_path) {
    if (g_engine_handle) {
        return g_engine_handle;
    }

    char selected[64] = {0};
    char engine_path[PATH_MAX] = {0};
    bool has_marker = internal_data_path && read_selected_version(internal_data_path, selected, sizeof(selected));
    char diag_buf[512] = {0};

    if (has_marker) {
        LOGI("Selected version marker: %s", selected);
        if (strcmp(selected, "26.3") != 0) {
            int n = snprintf(engine_path, sizeof(engine_path), "%s/engines/%s/libhorizon.so",
                             internal_data_path, selected);
            bool path_ok = n > 0 && (size_t)n < sizeof(engine_path);
            bool exists = path_ok && file_exists(engine_path);
            bool size_ok = exists && file_size_at_least(engine_path, (off_t)(16LL * 1024LL * 1024LL));
            bool elf_ok = size_ok && has_elf_magic(engine_path);
            bool prepared_ok = has_prepared_resources(internal_data_path, selected);
            bool prepare_kit_ok = has_prepare_kit(internal_data_path, selected);
            if (!prepared_ok && !prepare_kit_ok) {
                snprintf(diag_buf, sizeof(diag_buf),
                         "FALLBACK 26.3 (no prepared resources or prepare.zip for %s)", selected);
                LOGW("Refusing to boot external engine %s without prepared resources or prepare.zip; falling back to bundled 26.3",
                     selected);
                write_loader_status(internal_data_path, selected, path_ok ? engine_path : "<too-long>",
                                    exists, elf_ok, diag_buf);
            } else if (elf_ok) {
                /* Android 14+ (API 34/35) W^X DCL: ensure read-only + executable before dlopen. */
                chmod(engine_path, 0555);
                dlerror();
                void *h = dlopen(engine_path, RTLD_NOW | RTLD_GLOBAL);
                if (h) {
                    void *on_create = dlsym(h, "ANativeActivity_onCreate");
                    void *setup_action = dlsym(h, "Java_cat_narezany_horizon_HorizonActivity_nativeSetupAction");
                    if (on_create && setup_action) {
                        g_engine_handle = h;
                        snprintf(g_loaded_version, sizeof(g_loaded_version), "%s", selected);
                        LOGI("Loaded downloaded engine %s from %s", selected, engine_path);
                        write_loader_status(internal_data_path, selected, engine_path, exists, elf_ok, "LOADED OK");
                        return g_engine_handle;
                    }
                    dlclose(h);
                    snprintf(diag_buf, sizeof(diag_buf),
                             "FALLBACK 26.3 (incompatible engine ABI for %s)", selected);
                    LOGE("External engine %s missing required MoltenCraft native symbols; falling back to bundled 26.3",
                         selected);
                    write_loader_status(internal_data_path, selected, engine_path, exists, elf_ok, diag_buf);
                } else {
                    const char *err = dlerror();
                    snprintf(diag_buf, sizeof(diag_buf), "FALLBACK 26.3 (dlopen failed: %s)", err ? err : "unknown error");
                    LOGE("dlopen failed for %s (%s): %s; falling back to bundled 26.3",
                         selected, engine_path, err ? err : "unknown error");
                    write_loader_status(internal_data_path, selected, engine_path, exists, elf_ok, diag_buf);
                }
            } else {
                const char *reason = !path_ok ? "path too long"
                                              : (!exists ? "file missing"
                                                         : (!size_ok ? "file too small" : "invalid ELF header"));
                snprintf(diag_buf, sizeof(diag_buf), "FALLBACK 26.3 (%s)", reason);
                LOGW("Engine %s unavailable (%s) at %s; falling back to bundled 26.3",
                     selected, reason, path_ok ? engine_path : "<path-too-long>");
                write_loader_status(internal_data_path, selected, path_ok ? engine_path : "<too-long>",
                                    exists, elf_ok, diag_buf);
            }
        } else {
            write_loader_status(internal_data_path, "26.3", "libhorizon.so", true, true, "LOADED OK (bundled)");
        }
    } else {
        LOGI("No selected_version.txt marker; loading bundled 26.3 engine");
        write_loader_status(internal_data_path, "(missing-marker)", "libhorizon.so", true, true, "FALLBACK 26.3 (no selected_version.txt)");
    }

    dlerror();
    void *fallback = dlopen("libhorizon.so", RTLD_NOW | RTLD_GLOBAL);
    if (!fallback) {
        const char *err = dlerror();
        LOGE("CRITICAL: dlopen(libhorizon.so) failed: %s", err ? err : "unknown error");
        if (internal_data_path) {
            snprintf(diag_buf, sizeof(diag_buf), "CRITICAL: libhorizon.so dlopen failed: %s", err ? err : "unknown");
            write_loader_status(internal_data_path, has_marker ? selected : "(none)", "libhorizon.so", false, false, diag_buf);
        }
        return NULL;
    }
    g_engine_handle = fallback;
    snprintf(g_loaded_version, sizeof(g_loaded_version), "%s", "26.3");
    LOGI("Loaded bundled engine 26.3 (libhorizon.so)");
    return g_engine_handle;
}

static void *resolve_sym(const char *name) {
    pthread_mutex_lock(&g_lock);
    void *h = g_engine_handle;
    if (!h) {
        h = load_engine_locked(NULL);
    }
    pthread_mutex_unlock(&g_lock);
    if (!h) {
        LOGE("resolve_sym(%s): engine handle is NULL", name);
        return NULL;
    }
    void *sym = dlsym(h, name);
    if (!sym) {
        LOGW("dlsym(%s) missing in loaded engine %s", name, g_loaded_version);
    }
    return sym;
}

JNIEXPORT void ANativeActivity_onCreate(ANativeActivity *activity, void *savedState, size_t savedStateSize) {
    const char *data_path = (activity && activity->internalDataPath) ? activity->internalDataPath : NULL;
    pthread_mutex_lock(&g_lock);
    void *h = load_engine_locked(data_path);
    pthread_mutex_unlock(&g_lock);
    if (!h) {
        LOGE("ANativeActivity_onCreate: no engine handle available");
        return;
    }
    typedef void (*on_create_fn)(ANativeActivity *, void *, size_t);
    on_create_fn fn = (on_create_fn)dlsym(h, "ANativeActivity_onCreate");
    if (!fn) {
        LOGE("ANativeActivity_onCreate symbol missing in engine %s", g_loaded_version);
        if (data_path) {
            write_loader_status(data_path, g_loaded_version, NULL, true, true, "ANativeActivity_onCreate missing");
        }
        return;
    }
    LOGI("Forwarding ANativeActivity_onCreate to engine %s", g_loaded_version);
    fn(activity, savedState, savedStateSize);
}

JNIEXPORT void JNICALL
Java_cat_narezany_horizon_HorizonActivity_nativeInsets(
    JNIEnv *env, jclass cls, jint left, jint top, jint right, jint bottom, jint imeBottom) {
    typedef void (JNICALL *fn_t)(JNIEnv *, jclass, jint, jint, jint, jint, jint);
    fn_t fn = (fn_t)resolve_sym("Java_cat_narezany_horizon_HorizonActivity_nativeInsets");
    if (fn) fn(env, cls, left, top, right, bottom, imeBottom);
}

JNIEXPORT void JNICALL
Java_cat_narezany_horizon_HorizonActivity_nativeDensity(
    JNIEnv *env, jclass cls, jfloat dpi) {
    typedef void (JNICALL *fn_t)(JNIEnv *, jclass, jfloat);
    fn_t fn = (fn_t)resolve_sym("Java_cat_narezany_horizon_HorizonActivity_nativeDensity");
    if (fn) fn(env, cls, dpi);
}

JNIEXPORT void JNICALL
Java_cat_narezany_horizon_HorizonActivity_nativeMonetColor(
    JNIEnv *env, jclass cls, jint argb) {
    typedef void (JNICALL *fn_t)(JNIEnv *, jclass, jint);
    fn_t fn = (fn_t)resolve_sym("Java_cat_narezany_horizon_HorizonActivity_nativeMonetColor");
    if (fn) fn(env, cls, argb);
}

JNIEXPORT void JNICALL
Java_cat_narezany_horizon_HorizonActivity_nativeSetupAction(
    JNIEnv *env, jclass cls, jint action) {
    typedef void (JNICALL *fn_t)(JNIEnv *, jclass, jint);
    fn_t fn = (fn_t)resolve_sym("Java_cat_narezany_horizon_HorizonActivity_nativeSetupAction");
    if (fn) fn(env, cls, action);
}

JNIEXPORT void JNICALL
Java_cat_narezany_horizon_HorizonActivity_nativeText(
    JNIEnv *env, jclass cls, jstring text) {
    typedef void (JNICALL *fn_t)(JNIEnv *, jclass, jstring);
    fn_t fn = (fn_t)resolve_sym("Java_cat_narezany_horizon_HorizonActivity_nativeText");
    if (fn) fn(env, cls, text);
}

JNIEXPORT void JNICALL
Java_cat_narezany_horizon_HorizonActivity_nativeKey(
    JNIEnv *env, jclass cls, jint code) {
    typedef void (JNICALL *fn_t)(JNIEnv *, jclass, jint);
    fn_t fn = (fn_t)resolve_sym("Java_cat_narezany_horizon_HorizonActivity_nativeKey");
    if (fn) fn(env, cls, code);
}

JNIEXPORT void JNICALL
Java_cat_narezany_horizon_HorizonActivity_nativeSkin(
    JNIEnv *env, jclass cls, jbyteArray bytes) {
    typedef void (JNICALL *fn_t)(JNIEnv *, jclass, jbyteArray);
    fn_t fn = (fn_t)resolve_sym("Java_cat_narezany_horizon_HorizonActivity_nativeSkin");
    if (fn) fn(env, cls, bytes);
}

JNIEXPORT void JNICALL
Java_cat_narezany_horizon_HorizonActivity_nativeChoice(
    JNIEnv *env, jclass cls, jint choice) {
    typedef void (JNICALL *fn_t)(JNIEnv *, jclass, jint);
    fn_t fn = (fn_t)resolve_sym("Java_cat_narezany_horizon_HorizonActivity_nativeChoice");
    if (fn) fn(env, cls, choice);
}

JNIEXPORT void JNICALL
Java_cat_narezany_horizon_HorizonActivity_nativeName(
    JNIEnv *env, jclass cls, jstring name) {
    typedef void (JNICALL *fn_t)(JNIEnv *, jclass, jstring);
    fn_t fn = (fn_t)resolve_sym("Java_cat_narezany_horizon_HorizonActivity_nativeName");
    if (fn) fn(env, cls, name);
}

JNIEXPORT void JNICALL
Java_cat_narezany_horizon_HorizonActivity_nativeImportResult(
    JNIEnv *env, jclass cls, jint kind, jstring filename, jboolean ok, jstring error) {
    typedef void (JNICALL *fn_t)(JNIEnv *, jclass, jint, jstring, jboolean, jstring);
    fn_t fn = (fn_t)resolve_sym("Java_cat_narezany_horizon_HorizonActivity_nativeImportResult");
    if (fn) fn(env, cls, kind, filename, ok, error);
}
