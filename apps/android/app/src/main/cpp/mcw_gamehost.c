// shortcut: single-surface in-process JLI_Launch host; add full GLFW/Caciocavallo/OpenAL shims after alpha smoke test

#include <android/log.h>
#include <android/native_window.h>
#include <android/native_window_jni.h>
#include <dlfcn.h>
#include <errno.h>
#include <jni.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define LOG_TAG "MCW-JVM"
#define LOGI(...) __android_log_print(ANDROID_LOG_INFO, LOG_TAG, __VA_ARGS__)
#define LOGE(...) __android_log_print(ANDROID_LOG_ERROR, LOG_TAG, __VA_ARGS__)

#define MCW_EVENT_KEY 1
#define MCW_EVENT_MOUSE_BTN 2
#define MCW_EVENT_CURSOR_POS 3
#define MCW_EVENT_SCROLL 4
#define MCW_EVENT_QUEUE_CAP 256

typedef struct {
    int type;
    int a;
    int b;
    double x;
    double y;
} McwInputEvent;

static pthread_mutex_t g_window_lock = PTHREAD_MUTEX_INITIALIZER;
static ANativeWindow *g_window = NULL;
static int g_window_width = 0;
static int g_window_height = 0;

static pthread_mutex_t g_event_lock = PTHREAD_MUTEX_INITIALIZER;
static McwInputEvent g_events[MCW_EVENT_QUEUE_CAP];
static int g_event_head = 0;
static int g_event_tail = 0;

static char g_log_path[1024];
static pthread_mutex_t g_log_lock = PTHREAD_MUTEX_INITIALIZER;

static void append_log_file(const char *buf, size_t len) {
    if (g_log_path[0] == '\0' || len == 0) {
        return;
    }
    pthread_mutex_lock(&g_log_lock);
    FILE *fp = fopen(g_log_path, "ab");
    if (fp != NULL) {
        fwrite(buf, 1, len, fp);
        fflush(fp);
        fclose(fp);
    }
    pthread_mutex_unlock(&g_log_lock);
}

static void log_line_both(const char *line) {
    LOGI("%s", line);
    append_log_file(line, strlen(line));
    append_log_file("\n", 1);
}

static void push_event(McwInputEvent ev) {
    pthread_mutex_lock(&g_event_lock);
    int next = (g_event_head + 1) % MCW_EVENT_QUEUE_CAP;
    if (next == g_event_tail) {
        g_event_tail = (g_event_tail + 1) % MCW_EVENT_QUEUE_CAP;
    }
    g_events[g_event_head] = ev;
    g_event_head = next;
    pthread_mutex_unlock(&g_event_lock);
}

// Exported symbols for Android LWJGL/EGL shims.
ANativeWindow *mcw_get_native_window(void) {
    pthread_mutex_lock(&g_window_lock);
    ANativeWindow *win = g_window;
    pthread_mutex_unlock(&g_window_lock);
    return win;
}

int mcw_get_window_width(void) {
    pthread_mutex_lock(&g_window_lock);
    int w = g_window_width;
    pthread_mutex_unlock(&g_window_lock);
    return w;
}

int mcw_get_window_height(void) {
    pthread_mutex_lock(&g_window_lock);
    int h = g_window_height;
    pthread_mutex_unlock(&g_window_lock);
    return h;
}

int mcw_poll_input_event(int *type, int *a, int *b, double *x, double *y) {
    pthread_mutex_lock(&g_event_lock);
    if (g_event_tail == g_event_head) {
        pthread_mutex_unlock(&g_event_lock);
        return 0;
    }
    McwInputEvent ev = g_events[g_event_tail];
    g_event_tail = (g_event_tail + 1) % MCW_EVENT_QUEUE_CAP;
    pthread_mutex_unlock(&g_event_lock);
    if (type) *type = ev.type;
    if (a) *a = ev.a;
    if (b) *b = ev.b;
    if (x) *x = ev.x;
    if (y) *y = ev.y;
    return 1;
}

typedef struct {
    int read_fd;
} PipeReaderArgs;

static void *pipe_reader_thread(void *arg) {
    PipeReaderArgs *ctx = (PipeReaderArgs *)arg;
    char buf[1024];
    ssize_t n;
    while ((n = read(ctx->read_fd, buf, sizeof(buf) - 1)) > 0) {
        buf[n] = '\0';
        LOGI("%s", buf);
        append_log_file(buf, (size_t)n);
    }
    close(ctx->read_fd);
    free(ctx);
    return NULL;
}

static void start_stdio_redirect(const char *log_path) {
    pthread_mutex_lock(&g_log_lock);
    if (log_path != NULL && log_path[0] != '\0') {
        snprintf(g_log_path, sizeof(g_log_path), "%s", log_path);
        FILE *fp = fopen(g_log_path, "wb");
        if (fp != NULL) fclose(fp);
    } else {
        g_log_path[0] = '\0';
    }
    pthread_mutex_unlock(&g_log_lock);

    int pipefd[2];
    if (pipe(pipefd) != 0) {
        LOGE("pipe() failed: %s", strerror(errno));
        return;
    }
    setvbuf(stdout, NULL, _IOLBF, 0);
    setvbuf(stderr, NULL, _IONBF, 0);
    dup2(pipefd[1], STDOUT_FILENO);
    dup2(pipefd[1], STDERR_FILENO);
    close(pipefd[1]);

    PipeReaderArgs *args = (PipeReaderArgs *)malloc(sizeof(PipeReaderArgs));
    if (!args) {
        close(pipefd[0]);
        return;
    }
    args->read_fd = pipefd[0];
    pthread_t tid;
    if (pthread_create(&tid, NULL, pipe_reader_thread, args) == 0) {
        pthread_detach(tid);
    } else {
        close(pipefd[0]);
        free(args);
    }
}

typedef int (*JLI_Launch_fn)(
    int argc, char **argv,
    int jargc, const char **jargv,
    int appclassc, const char **appclassv,
    const char *fullversion, const char *dotversion,
    const char *pname, const char *lname,
    int javaargs, int cpwildcard, int javaw, int ergo
);

JNIEXPORT void JNICALL
Java_com_mcw_launcher_game_McwGameHost_nativeSetSurface(
    JNIEnv *env, jclass clazz, jobject surface, jint width, jint height
) {
    (void)clazz;
    pthread_mutex_lock(&g_window_lock);
    if (g_window != NULL) {
        ANativeWindow_release(g_window);
        g_window = NULL;
    }
    if (surface != NULL) {
        g_window = ANativeWindow_fromSurface(env, surface);
        g_window_width = (int)width;
        g_window_height = (int)height;
    } else {
        g_window_width = 0;
        g_window_height = 0;
    }
    pthread_mutex_unlock(&g_window_lock);
}

JNIEXPORT void JNICALL
Java_com_mcw_launcher_game_McwGameHost_nativePushKey(
    JNIEnv *env, jclass clazz, jint key_code, jint action
) {
    (void)env;
    (void)clazz;
    McwInputEvent ev = {MCW_EVENT_KEY, (int)key_code, (int)action, 0.0, 0.0};
    push_event(ev);
}

JNIEXPORT void JNICALL
Java_com_mcw_launcher_game_McwGameHost_nativePushMouseButton(
    JNIEnv *env, jclass clazz, jint button, jint action
) {
    (void)env;
    (void)clazz;
    McwInputEvent ev = {MCW_EVENT_MOUSE_BTN, (int)button, (int)action, 0.0, 0.0};
    push_event(ev);
}

JNIEXPORT void JNICALL
Java_com_mcw_launcher_game_McwGameHost_nativePushCursorPos(
    JNIEnv *env, jclass clazz, jdouble x, jdouble y
) {
    (void)env;
    (void)clazz;
    McwInputEvent ev = {MCW_EVENT_CURSOR_POS, 0, 0, (double)x, (double)y};
    push_event(ev);
}

JNIEXPORT void JNICALL
Java_com_mcw_launcher_game_McwGameHost_nativePushScroll(
    JNIEnv *env, jclass clazz, jdouble dx, jdouble dy
) {
    (void)env;
    (void)clazz;
    McwInputEvent ev = {MCW_EVENT_SCROLL, 0, 0, (double)dx, (double)dy};
    push_event(ev);
}

static void free_c_argv(char **argv, int count) {
    if (!argv) return;
    for (int i = 0; i < count; i++) {
        free(argv[i]);
    }
    free(argv);
}

JNIEXPORT jint JNICALL
Java_com_mcw_launcher_game_McwGameHost_nativeLaunchJvm(
    JNIEnv *env,
    jclass clazz,
    jstring j_libjli_path,
    jstring j_working_dir,
    jstring j_log_file,
    jobjectArray j_env_keys,
    jobjectArray j_env_vals,
    jobjectArray j_argv
) {
    (void)clazz;
    if (!j_libjli_path || !j_working_dir || !j_argv) {
        return -1;
    }

    const char *log_file = j_log_file ? (*env)->GetStringUTFChars(env, j_log_file, NULL) : NULL;
    start_stdio_redirect(log_file);
    if (j_log_file && log_file) {
        (*env)->ReleaseStringUTFChars(env, j_log_file, log_file);
    }

    if (j_env_keys && j_env_vals) {
        jsize n_keys = (*env)->GetArrayLength(env, j_env_keys);
        jsize n_vals = (*env)->GetArrayLength(env, j_env_vals);
        jsize n = n_keys < n_vals ? n_keys : n_vals;
        for (jsize i = 0; i < n; i++) {
            jstring jk = (jstring)(*env)->GetObjectArrayElement(env, j_env_keys, i);
            jstring jv = (jstring)(*env)->GetObjectArrayElement(env, j_env_vals, i);
            if (jk && jv) {
                const char *k = (*env)->GetStringUTFChars(env, jk, NULL);
                const char *v = (*env)->GetStringUTFChars(env, jv, NULL);
                if (k && v && k[0] != '\0') {
                    setenv(k, v, 1);
                }
                if (k) (*env)->ReleaseStringUTFChars(env, jk, k);
                if (v) (*env)->ReleaseStringUTFChars(env, jv, v);
            }
            if (jk) (*env)->DeleteLocalRef(env, jk);
            if (jv) (*env)->DeleteLocalRef(env, jv);
        }
    }

    const char *working_dir = (*env)->GetStringUTFChars(env, j_working_dir, NULL);
    if (!working_dir || chdir(working_dir) != 0) {
        char msg[512];
        snprintf(msg, sizeof(msg), "chdir failed for '%s': %s", working_dir ? working_dir : "", strerror(errno));
        log_line_both(msg);
        if (working_dir) (*env)->ReleaseStringUTFChars(env, j_working_dir, working_dir);
        return -10;
    }
    (*env)->ReleaseStringUTFChars(env, j_working_dir, working_dir);

    const char *libjli_path = (*env)->GetStringUTFChars(env, j_libjli_path, NULL);
    if (!libjli_path) {
        return -11;
    }
    char msg[1024];
    snprintf(msg, sizeof(msg), "Loading libjli: %s", libjli_path);
    log_line_both(msg);

    void *handle = dlopen(libjli_path, RTLD_GLOBAL | RTLD_LAZY);
    (*env)->ReleaseStringUTFChars(env, j_libjli_path, libjli_path);
    if (!handle) {
        const char *err = dlerror();
        snprintf(msg, sizeof(msg), "dlopen(libjli) failed: %s", err ? err : "unknown error");
        log_line_both(msg);
        return -11;
    }

    dlerror();
    JLI_Launch_fn jli_launch = (JLI_Launch_fn)dlsym(handle, "JLI_Launch");
    if (!jli_launch) {
        const char *err = dlerror();
        snprintf(msg, sizeof(msg), "dlsym(JLI_Launch) failed: %s", err ? err : "unknown error");
        log_line_both(msg);
        return -12;
    }

    jsize argc = (*env)->GetArrayLength(env, j_argv);
    if (argc <= 0) {
        return -2;
    }
    char **c_argv = (char **)calloc((size_t)argc, sizeof(char *));
    if (!c_argv) {
        return -3;
    }
    for (jsize i = 0; i < argc; i++) {
        jstring item = (jstring)(*env)->GetObjectArrayElement(env, j_argv, i);
        if (!item) {
            c_argv[i] = strdup("");
            continue;
        }
        const char *utf = (*env)->GetStringUTFChars(env, item, NULL);
        c_argv[i] = strdup(utf ? utf : "");
        if (utf) (*env)->ReleaseStringUTFChars(env, item, utf);
        (*env)->DeleteLocalRef(env, item);
    }

    snprintf(msg, sizeof(msg), "Invoking JLI_Launch with %d args...", (int)argc);
    log_line_both(msg);
    int rc = jli_launch(
        (int)argc, c_argv,
        0, NULL,
        0, NULL,
        "", "",
        "java", "java",
        0, 0, 0, 0
    );
    snprintf(msg, sizeof(msg), "JLI_Launch exited with code %d", rc);
    log_line_both(msg);
    free_c_argv(c_argv, (int)argc);
    return (jint)rc;
}
