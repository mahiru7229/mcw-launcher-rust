// Clean-room MIT LWJGL3 / GLFW / EGL bridge host for MCW Launcher Android Alpha.
// Binds Minecraft's org.lwjgl.glfw calls to SurfaceView (ANativeWindow), EGL ES 3, and MobileGlues.

#include <EGL/egl.h>
#include <GLES3/gl3.h>
#include <android/log.h>
#include <android/native_window.h>
#include <android/native_window_jni.h>
#include <dirent.h>
#include <dlfcn.h>
#include <errno.h>
#include <jni.h>
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

#define LOG_TAG "MCW-JVM"
#define LOGI(...) __android_log_print(ANDROID_LOG_INFO, LOG_TAG, __VA_ARGS__)
#define LOGE(...) __android_log_print(ANDROID_LOG_ERROR, LOG_TAG, __VA_ARGS__)

#define MCW_EVENT_KEY 1
#define MCW_EVENT_MOUSE_BTN 2
#define MCW_EVENT_CURSOR_POS 3
#define MCW_EVENT_SCROLL 4
#define MCW_EVENT_CHAR 5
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

static pthread_mutex_t g_egl_lock = PTHREAD_MUTEX_INITIALIZER;
static EGLDisplay g_egl_display = EGL_NO_DISPLAY;
static EGLSurface g_egl_surface = EGL_NO_SURFACE;
static EGLContext g_egl_context = EGL_NO_CONTEXT;
static EGLConfig g_egl_config = NULL;
static EGLint g_egl_format = 0;
static volatile int g_surface_dirty = 0;
static volatile int g_surface_lost = 0;
static volatile int g_current_fps = 0;
static char g_gl_info[256] = "";
static int64_t g_fps_window_start_ns = 0;
static int g_fps_frames = 0;
static void *g_renderer_handle = NULL;

static pthread_mutex_t g_event_lock = PTHREAD_MUTEX_INITIALIZER;
static McwInputEvent g_events[MCW_EVENT_QUEUE_CAP];
static int g_event_head = 0;
static int g_event_tail = 0;

static pthread_mutex_t g_cb_lock = PTHREAD_MUTEX_INITIALIZER;
static JavaVM *g_jvm = NULL;
static jobject g_cb_listener = NULL;
static jmethodID g_cb_cursor_method = NULL;
static volatile int g_cursor_grabbed = 0;

static char g_log_path[1024];
static pthread_mutex_t g_log_lock = PTHREAD_MUTEX_INITIALIZER;

static void append_log_file(const char *buf, size_t len) {
    if (g_log_path[0] == '\0' || len == 0) return;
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

void mcw_set_cursor_grabbed(int grabbed) {
    int norm = grabbed ? 1 : 0;
    g_cursor_grabbed = norm;

    pthread_mutex_lock(&g_cb_lock);
    JavaVM *jvm = g_jvm;
    jobject listener = g_cb_listener;
    jmethodID method = g_cb_cursor_method;
    if (!jvm || !listener || !method) {
        pthread_mutex_unlock(&g_cb_lock);
        return;
    }
    JNIEnv *env = NULL;
    int did_attach = 0;
    jint status = (*jvm)->GetEnv(jvm, (void **)&env, JNI_VERSION_1_6);
    if (status == JNI_EDETACHED) {
        if ((*jvm)->AttachCurrentThread(jvm, &env, NULL) != JNI_OK || !env) {
            pthread_mutex_unlock(&g_cb_lock);
            return;
        }
        did_attach = 1;
    } else if (status != JNI_OK || !env) {
        pthread_mutex_unlock(&g_cb_lock);
        return;
    }
    if ((*env)->PushLocalFrame(env, 4) == 0) {
        (*env)->CallVoidMethod(env, listener, method, norm ? JNI_TRUE : JNI_FALSE);
        if ((*env)->ExceptionCheck(env)) {
            (*env)->ExceptionClear(env);
        }
        (*env)->PopLocalFrame(env, NULL);
    }
    if (did_attach) {
        (*jvm)->DetachCurrentThread(jvm);
    }
    pthread_mutex_unlock(&g_cb_lock);
}

typedef EGLDisplay (*mcw_eglGetDisplay_fn)(EGLNativeDisplayType);
typedef EGLBoolean (*mcw_eglInitialize_fn)(EGLDisplay, EGLint *, EGLint *);
typedef EGLBoolean (*mcw_eglChooseConfig_fn)(EGLDisplay, const EGLint *, EGLConfig *, EGLint, EGLint *);
typedef EGLBoolean (*mcw_eglGetConfigAttrib_fn)(EGLDisplay, EGLConfig, EGLint, EGLint *);
typedef EGLSurface (*mcw_eglCreateWindowSurface_fn)(EGLDisplay, EGLConfig, EGLNativeWindowType, const EGLint *);
typedef EGLContext (*mcw_eglCreateContext_fn)(EGLDisplay, EGLConfig, EGLContext, const EGLint *);
typedef EGLBoolean (*mcw_eglMakeCurrent_fn)(EGLDisplay, EGLSurface, EGLSurface, EGLContext);
typedef EGLBoolean (*mcw_eglSwapBuffers_fn)(EGLDisplay, EGLSurface);
typedef EGLBoolean (*mcw_eglSwapInterval_fn)(EGLDisplay, EGLint);
typedef EGLBoolean (*mcw_eglDestroyContext_fn)(EGLDisplay, EGLContext);
typedef EGLBoolean (*mcw_eglDestroySurface_fn)(EGLDisplay, EGLSurface);
typedef EGLBoolean (*mcw_eglTerminate_fn)(EGLDisplay);
typedef __eglMustCastToProperFunctionPointerType (*mcw_eglGetProcAddress_fn)(const char *);

static struct {
    int loaded;
    int using_renderer;
    mcw_eglGetDisplay_fn get_display;
    mcw_eglInitialize_fn initialize;
    mcw_eglChooseConfig_fn choose_config;
    mcw_eglGetConfigAttrib_fn get_config_attrib;
    mcw_eglCreateWindowSurface_fn create_window_surface;
    mcw_eglCreateContext_fn create_context;
    mcw_eglMakeCurrent_fn make_current;
    mcw_eglSwapBuffers_fn swap_buffers;
    mcw_eglSwapInterval_fn swap_interval;
    mcw_eglDestroyContext_fn destroy_context;
    mcw_eglDestroySurface_fn destroy_surface;
    mcw_eglTerminate_fn terminate;
    mcw_eglGetProcAddress_fn get_proc_address;
} g_egl_api;

static void *mcw_renderer_dlsym_locked(const char *name) {
    if (!g_renderer_handle) {
        const char *renderer_path = getenv("MCW_RENDERER_LIB");
        if (renderer_path && renderer_path[0] != '\0') {
            g_renderer_handle = dlopen(renderer_path, RTLD_LAZY | RTLD_GLOBAL);
        }
    }
    return g_renderer_handle ? dlsym(g_renderer_handle, name) : NULL;
}

static void mcw_ensure_egl_api_locked(void) {
    if (g_egl_api.loaded) return;
    g_egl_api.loaded = 1;
    void *s;
    int hits = 0;

    s = mcw_renderer_dlsym_locked("eglGetDisplay");
    g_egl_api.get_display = s ? (mcw_eglGetDisplay_fn)s : eglGetDisplay;
    if (s) hits++;
    s = mcw_renderer_dlsym_locked("eglInitialize");
    g_egl_api.initialize = s ? (mcw_eglInitialize_fn)s : eglInitialize;
    if (s) hits++;
    s = mcw_renderer_dlsym_locked("eglChooseConfig");
    g_egl_api.choose_config = s ? (mcw_eglChooseConfig_fn)s : eglChooseConfig;
    if (s) hits++;
    s = mcw_renderer_dlsym_locked("eglGetConfigAttrib");
    g_egl_api.get_config_attrib = s ? (mcw_eglGetConfigAttrib_fn)s : eglGetConfigAttrib;
    if (s) hits++;
    s = mcw_renderer_dlsym_locked("eglCreateWindowSurface");
    g_egl_api.create_window_surface = s ? (mcw_eglCreateWindowSurface_fn)s : eglCreateWindowSurface;
    if (s) hits++;
    s = mcw_renderer_dlsym_locked("eglCreateContext");
    g_egl_api.create_context = s ? (mcw_eglCreateContext_fn)s : eglCreateContext;
    if (s) hits++;
    s = mcw_renderer_dlsym_locked("eglMakeCurrent");
    g_egl_api.make_current = s ? (mcw_eglMakeCurrent_fn)s : eglMakeCurrent;
    if (s) hits++;
    s = mcw_renderer_dlsym_locked("eglSwapBuffers");
    g_egl_api.swap_buffers = s ? (mcw_eglSwapBuffers_fn)s : eglSwapBuffers;
    if (s) hits++;
    s = mcw_renderer_dlsym_locked("eglSwapInterval");
    g_egl_api.swap_interval = s ? (mcw_eglSwapInterval_fn)s : eglSwapInterval;
    if (s) hits++;
    s = mcw_renderer_dlsym_locked("eglDestroyContext");
    g_egl_api.destroy_context = s ? (mcw_eglDestroyContext_fn)s : eglDestroyContext;
    if (s) hits++;
    s = mcw_renderer_dlsym_locked("eglDestroySurface");
    g_egl_api.destroy_surface = s ? (mcw_eglDestroySurface_fn)s : eglDestroySurface;
    if (s) hits++;
    s = mcw_renderer_dlsym_locked("eglTerminate");
    g_egl_api.terminate = s ? (mcw_eglTerminate_fn)s : eglTerminate;
    if (s) hits++;
    s = mcw_renderer_dlsym_locked("eglGetProcAddress");
    g_egl_api.get_proc_address = s ? (mcw_eglGetProcAddress_fn)s : eglGetProcAddress;
    if (s) hits++;

    g_egl_api.using_renderer = hits > 0 ? 1 : 0;
}

int mcw_egl_init(int req_width, int req_height) {
    (void)req_width;
    (void)req_height;
    ANativeWindow *win = mcw_get_native_window();
    if (!win) {
        log_line_both("mcw_egl_init: ANativeWindow is NULL");
        return 0;
    }

    pthread_mutex_lock(&g_egl_lock);
    mcw_ensure_egl_api_locked();
    if (g_egl_context != EGL_NO_CONTEXT && g_egl_surface != EGL_NO_SURFACE) {
        pthread_mutex_unlock(&g_egl_lock);
        return 1;
    }

    if (g_egl_display == EGL_NO_DISPLAY) {
        g_egl_display = g_egl_api.get_display(EGL_DEFAULT_DISPLAY);
        if (g_egl_display == EGL_NO_DISPLAY || !g_egl_api.initialize(g_egl_display, NULL, NULL)) {
            log_line_both("mcw_egl_init: eglInitialize failed");
            g_egl_display = EGL_NO_DISPLAY;
            pthread_mutex_unlock(&g_egl_lock);
            return 0;
        }
    }

    const EGLint config_attribs[] = {
        EGL_SURFACE_TYPE, EGL_WINDOW_BIT,
        EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT,
        EGL_RED_SIZE, 8,
        EGL_GREEN_SIZE, 8,
        EGL_BLUE_SIZE, 8,
        EGL_ALPHA_SIZE, 8,
        EGL_DEPTH_SIZE, 24,
        EGL_STENCIL_SIZE, 8,
        EGL_NONE
    };
    EGLConfig config = NULL;
    EGLint num_configs = 0;
    if (!g_egl_api.choose_config(g_egl_display, config_attribs, &config, 1, &num_configs) || num_configs == 0) {
        log_line_both("mcw_egl_init: eglChooseConfig failed");
        pthread_mutex_unlock(&g_egl_lock);
        return 0;
    }

    EGLint format = 0;
    g_egl_api.get_config_attrib(g_egl_display, config, EGL_NATIVE_VISUAL_ID, &format);
    ANativeWindow_setBuffersGeometry(win, 0, 0, format);

    g_egl_surface = g_egl_api.create_window_surface(g_egl_display, config, win, NULL);
    if (g_egl_surface == EGL_NO_SURFACE) {
        log_line_both("mcw_egl_init: eglCreateWindowSurface failed");
        pthread_mutex_unlock(&g_egl_lock);
        return 0;
    }

    const EGLint ctx_attribs[] = { EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE };
    g_egl_context = g_egl_api.create_context(g_egl_display, config, EGL_NO_CONTEXT, ctx_attribs);
    if (g_egl_context == EGL_NO_CONTEXT) {
        log_line_both("mcw_egl_init: eglCreateContext failed");
        g_egl_api.destroy_surface(g_egl_display, g_egl_surface);
        g_egl_surface = EGL_NO_SURFACE;
        pthread_mutex_unlock(&g_egl_lock);
        return 0;
    }

    g_egl_config = config;
    g_egl_format = format;
    g_surface_dirty = 0;
    g_surface_lost = 0;
    g_egl_api.make_current(g_egl_display, g_egl_surface, g_egl_surface, g_egl_context);

    typedef const GLubyte *(*mcw_glGetString_fn)(GLenum);
    void *gs_sym = mcw_renderer_dlsym_locked("glGetString");
    if (!gs_sym && g_egl_api.get_proc_address) {
        gs_sym = (void *)g_egl_api.get_proc_address("glGetString");
    }
    mcw_glGetString_fn gs = gs_sym ? (mcw_glGetString_fn)gs_sym : glGetString;
    const char *gl_ren = gs ? (const char *)gs(GL_RENDERER) : NULL;
    const char *gl_ver = gs ? (const char *)gs(GL_VERSION) : NULL;
    if (gl_ren && gl_ver) {
        snprintf(g_gl_info, sizeof(g_gl_info), "%s | %s", gl_ren, gl_ver);
    } else if (gl_ver) {
        snprintf(g_gl_info, sizeof(g_gl_info), "%s", gl_ver);
    } else {
        snprintf(g_gl_info, sizeof(g_gl_info), "OpenGL ES 3.2");
    }

    int using_renderer = g_egl_api.using_renderer;
    pthread_mutex_unlock(&g_egl_lock);
    char msg[256];
    snprintf(
        msg,
        sizeof(msg),
        "mcw_egl_init: context ready (%dx%d, renderer_egl=%d)",
        req_width,
        req_height,
        using_renderer
    );
    log_line_both(msg);
    return 1;
}

int mcw_egl_make_current(int bind) {
    pthread_mutex_lock(&g_egl_lock);
    mcw_ensure_egl_api_locked();
    if (g_egl_display == EGL_NO_DISPLAY) {
        pthread_mutex_unlock(&g_egl_lock);
        return 0;
    }
    EGLBoolean ok = bind
        ? g_egl_api.make_current(g_egl_display, g_egl_surface, g_egl_surface, g_egl_context)
        : g_egl_api.make_current(g_egl_display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
    pthread_mutex_unlock(&g_egl_lock);
    return ok == EGL_TRUE ? 1 : 0;
}

void mcw_egl_swap_buffers(void) {
    if (g_surface_lost) {
        usleep(30000);
        return;
    }

    ANativeWindow *pending_win = NULL;
    if (g_surface_dirty) {
        pending_win = mcw_get_native_window();
    }

    pthread_mutex_lock(&g_egl_lock);
    mcw_ensure_egl_api_locked();
    if (g_surface_dirty && pending_win != NULL && g_egl_display != EGL_NO_DISPLAY &&
        g_egl_context != EGL_NO_CONTEXT && g_egl_config != NULL) {
        g_egl_api.make_current(g_egl_display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
        if (g_egl_surface != EGL_NO_SURFACE) {
            g_egl_api.destroy_surface(g_egl_display, g_egl_surface);
            g_egl_surface = EGL_NO_SURFACE;
        }
        ANativeWindow_setBuffersGeometry(pending_win, 0, 0, g_egl_format);
        g_egl_surface = g_egl_api.create_window_surface(g_egl_display, g_egl_config, pending_win, NULL);
        if (g_egl_surface != EGL_NO_SURFACE) {
            g_egl_api.make_current(g_egl_display, g_egl_surface, g_egl_surface, g_egl_context);
            g_surface_dirty = 0;
            log_line_both("mcw_egl_swap_buffers: rebound EGL surface after resume");
        }
    }
    if (g_egl_display != EGL_NO_DISPLAY && g_egl_surface != EGL_NO_SURFACE) {
        g_egl_api.swap_buffers(g_egl_display, g_egl_surface);
        struct timespec ts;
        if (clock_gettime(CLOCK_MONOTONIC, &ts) == 0) {
            int64_t now_ns = (int64_t)ts.tv_sec * 1000000000LL + (int64_t)ts.tv_nsec;
            if (g_fps_window_start_ns == 0) {
                g_fps_window_start_ns = now_ns;
                g_fps_frames = 1;
            } else {
                g_fps_frames++;
                int64_t elapsed = now_ns - g_fps_window_start_ns;
                if (elapsed >= 1000000000LL) {
                    g_current_fps = (int)((g_fps_frames * 1000000000LL) / elapsed);
                    g_fps_window_start_ns = now_ns;
                    g_fps_frames = 0;
                }
            }
        }
    }
    pthread_mutex_unlock(&g_egl_lock);
}

void mcw_egl_swap_interval(int interval) {
    pthread_mutex_lock(&g_egl_lock);
    mcw_ensure_egl_api_locked();
    if (g_egl_display != EGL_NO_DISPLAY) {
        g_egl_api.swap_interval(g_egl_display, interval);
    }
    pthread_mutex_unlock(&g_egl_lock);
}

void mcw_egl_destroy(void) {
    pthread_mutex_lock(&g_egl_lock);
    mcw_ensure_egl_api_locked();
    if (g_egl_display != EGL_NO_DISPLAY) {
        g_egl_api.make_current(g_egl_display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
        if (g_egl_context != EGL_NO_CONTEXT) {
            g_egl_api.destroy_context(g_egl_display, g_egl_context);
            g_egl_context = EGL_NO_CONTEXT;
        }
        if (g_egl_surface != EGL_NO_SURFACE) {
            g_egl_api.destroy_surface(g_egl_display, g_egl_surface);
            g_egl_surface = EGL_NO_SURFACE;
        }
        g_egl_api.terminate(g_egl_display);
        g_egl_display = EGL_NO_DISPLAY;
    }
    pthread_mutex_unlock(&g_egl_lock);
}

void *mcw_gl_get_proc_address(const char *name) {
    if (!name || !name[0]) return NULL;
    pthread_mutex_lock(&g_egl_lock);
    mcw_ensure_egl_api_locked();
    void *sym = mcw_renderer_dlsym_locked(name);
    mcw_eglGetProcAddress_fn gpa = g_egl_api.get_proc_address;
    pthread_mutex_unlock(&g_egl_lock);
    if (sym) return sym;
    return gpa ? (void *)gpa(name) : NULL;
}

typedef struct { int read_fd; } PipeReaderArgs;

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
    if (!args) { close(pipefd[0]); return; }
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
        if (width > 0 && height > 0) {
            g_window_width = (int)width;
            g_window_height = (int)height;
        }
        g_surface_lost = 0;
        g_surface_dirty = 1;
    } else {
        // Keep last non-zero dimensions so Minecraft does not resize to 0x0 while backgrounded.
        g_surface_lost = 1;
        g_surface_dirty = 0;
    }
    pthread_mutex_unlock(&g_window_lock);
}

JNIEXPORT jint JNICALL
Java_com_mcw_launcher_game_McwGameHost_nativeGetFps(JNIEnv *env, jclass clazz) {
    (void)env; (void)clazz;
    return (jint)g_current_fps;
}

JNIEXPORT jstring JNICALL
Java_com_mcw_launcher_game_McwGameHost_nativeGetGlInfo(JNIEnv *env, jclass clazz) {
    (void)clazz;
    pthread_mutex_lock(&g_egl_lock);
    const char *info = g_gl_info[0] != '\0' ? g_gl_info : "OpenGL ES 3.2";
    jstring out = (*env)->NewStringUTF(env, info);
    pthread_mutex_unlock(&g_egl_lock);
    return out;
}

JNIEXPORT void JNICALL
Java_com_mcw_launcher_game_McwGameHost_nativeRegisterCallback(
    JNIEnv *env, jclass clazz, jobject listener
) {
    (void)clazz;
    pthread_mutex_lock(&g_cb_lock);
    if (g_cb_listener) {
        (*env)->DeleteGlobalRef(env, g_cb_listener);
        g_cb_listener = NULL;
        g_cb_cursor_method = NULL;
    }
    if (listener != NULL) {
        (*env)->GetJavaVM(env, &g_jvm);
        jobject ref = (*env)->NewGlobalRef(env, listener);
        jclass lcls = (*env)->GetObjectClass(env, listener);
        jmethodID mid = lcls ? (*env)->GetMethodID(env, lcls, "onCursorGrabChanged", "(Z)V") : NULL;
        if (ref && mid) {
            g_cb_listener = ref;
            g_cb_cursor_method = mid;
        } else if (ref) {
            (*env)->DeleteGlobalRef(env, ref);
        }
        if (lcls) (*env)->DeleteLocalRef(env, lcls);
    }
    pthread_mutex_unlock(&g_cb_lock);
}

JNIEXPORT void JNICALL
Java_com_mcw_launcher_game_McwGameHost_nativePushKey(
    JNIEnv *env, jclass clazz, jint key_code, jint action
) {
    (void)env; (void)clazz;
    McwInputEvent ev = {MCW_EVENT_KEY, (int)key_code, (int)action, 0.0, 0.0};
    push_event(ev);
}

JNIEXPORT void JNICALL
Java_com_mcw_launcher_game_McwGameHost_nativePushChar(
    JNIEnv *env, jclass clazz, jint codepoint
) {
    (void)env; (void)clazz;
    McwInputEvent ev = {MCW_EVENT_CHAR, (int)codepoint, 0, 0.0, 0.0};
    push_event(ev);
}

JNIEXPORT void JNICALL
Java_com_mcw_launcher_game_McwGameHost_nativePushMouseButton(
    JNIEnv *env, jclass clazz, jint button, jint action
) {
    (void)env; (void)clazz;
    McwInputEvent ev = {MCW_EVENT_MOUSE_BTN, (int)button, (int)action, 0.0, 0.0};
    push_event(ev);
}

JNIEXPORT void JNICALL
Java_com_mcw_launcher_game_McwGameHost_nativePushCursorPos(
    JNIEnv *env, jclass clazz, jdouble x, jdouble y
) {
    (void)env; (void)clazz;
    McwInputEvent ev = {MCW_EVENT_CURSOR_POS, 0, 0, (double)x, (double)y};
    push_event(ev);
}

JNIEXPORT void JNICALL
Java_com_mcw_launcher_game_McwGameHost_nativePushScroll(
    JNIEnv *env, jclass clazz, jdouble dx, jdouble dy
) {
    (void)env; (void)clazz;
    McwInputEvent ev = {MCW_EVENT_SCROLL, 0, 0, (double)dx, (double)dy};
    push_event(ev);
}

// JNI bindings for clean-room org.lwjgl.glfw.McwGlfwNative
JNIEXPORT jboolean JNICALL
Java_org_lwjgl_glfw_McwGlfwNative_nativeInitEgl(JNIEnv *env, jclass clazz, jint width, jint height) {
    (void)env; (void)clazz;
    return mcw_egl_init((int)width, (int)height) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jboolean JNICALL
Java_org_lwjgl_glfw_McwGlfwNative_nativeMakeCurrent(JNIEnv *env, jclass clazz, jboolean bind) {
    (void)env; (void)clazz;
    return mcw_egl_make_current(bind ? 1 : 0) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT void JNICALL
Java_org_lwjgl_glfw_McwGlfwNative_nativeSwapBuffers(JNIEnv *env, jclass clazz) {
    (void)env; (void)clazz;
    mcw_egl_swap_buffers();
}

JNIEXPORT void JNICALL
Java_org_lwjgl_glfw_McwGlfwNative_nativeSwapInterval(JNIEnv *env, jclass clazz, jint interval) {
    (void)env; (void)clazz;
    mcw_egl_swap_interval((int)interval);
}

JNIEXPORT void JNICALL
Java_org_lwjgl_glfw_McwGlfwNative_nativeDestroyEgl(JNIEnv *env, jclass clazz) {
    (void)env; (void)clazz;
    mcw_egl_destroy();
}

JNIEXPORT jint JNICALL
Java_org_lwjgl_glfw_McwGlfwNative_nativeGetWidth(JNIEnv *env, jclass clazz) {
    (void)env; (void)clazz;
    return (jint)mcw_get_window_width();
}

JNIEXPORT jint JNICALL
Java_org_lwjgl_glfw_McwGlfwNative_nativeGetHeight(JNIEnv *env, jclass clazz) {
    (void)env; (void)clazz;
    return (jint)mcw_get_window_height();
}

JNIEXPORT void JNICALL
Java_org_lwjgl_glfw_McwGlfwNative_nativeSetCursorGrabbed(JNIEnv *env, jclass clazz, jboolean grabbed) {
    (void)env; (void)clazz;
    mcw_set_cursor_grabbed(grabbed ? 1 : 0);
}

JNIEXPORT jboolean JNICALL
Java_org_lwjgl_glfw_McwGlfwNative_nativePollEvent(
    JNIEnv *env, jclass clazz, jintArray out_ints, jdoubleArray out_doubles
) {
    (void)clazz;
    if (!out_ints || !out_doubles) return JNI_FALSE;
    int type = 0, a = 0, b = 0;
    double x = 0.0, y = 0.0;
    if (!mcw_poll_input_event(&type, &a, &b, &x, &y)) return JNI_FALSE;
    jint iv[3] = {(jint)type, (jint)a, (jint)b};
    jdouble dv[2] = {(jdouble)x, (jdouble)y};
    (*env)->SetIntArrayRegion(env, out_ints, 0, 3, iv);
    (*env)->SetDoubleArrayRegion(env, out_doubles, 0, 2, dv);
    return JNI_TRUE;
}

JNIEXPORT jlong JNICALL
Java_org_lwjgl_glfw_McwGlfwNative_nativeGetGlProcAddress(
    JNIEnv *env, jclass clazz, jstring j_name
) {
    (void)clazz;
    if (!j_name) return 0;
    const char *name = (*env)->GetStringUTFChars(env, j_name, NULL);
    if (!name) return 0;
    void *addr = mcw_gl_get_proc_address(name);
    (*env)->ReleaseStringUTFChars(env, j_name, name);
    return (jlong)(uintptr_t)addr;
}

static void free_c_argv(char **argv, int count) {
    if (!argv) return;
    for (int i = 0; i < count; i++) free(argv[i]);
    free(argv);
}

static int file_exists(const char *path) {
    struct stat st;
    return path && stat(path, &st) == 0 && S_ISREG(st.st_mode);
}

static int ends_with(const char *s, const char *suffix) {
    if (!s || !suffix) return 0;
    size_t sl = strlen(s);
    size_t fl = strlen(suffix);
    return sl >= fl && strcmp(s + sl - fl, suffix) == 0;
}

static void derive_jre_home(const char *libjli_path, char *out, size_t out_sz) {
    out[0] = '\0';
    const char *env_home = getenv("JAVA_HOME");
    if (env_home && env_home[0] != '\0') {
        snprintf(out, out_sz, "%s", env_home);
        return;
    }
    if (!libjli_path) return;
    const char *marker = strstr(libjli_path, "/lib/");
    if (marker) {
        size_t len = (size_t)(marker - libjli_path);
        if (len >= out_sz) len = out_sz - 1;
        memcpy(out, libjli_path, len);
        out[len] = '\0';
    }
}

static void mcw_ensure_jre_ld_library_path(const char *jre_home) {
    if (!jre_home || jre_home[0] == '\0') return;
    char jvm_modern[1024];
    char jvm_legacy[1024];
    char prefix[2048];
    snprintf(jvm_modern, sizeof(jvm_modern), "%s/lib/server/libjvm.so", jre_home);
    snprintf(jvm_legacy, sizeof(jvm_legacy), "%s/lib/aarch64/server/libjvm.so", jre_home);

    if (file_exists(jvm_modern)) {
        snprintf(prefix, sizeof(prefix), "%s/lib/server:%s/lib", jre_home, jre_home);
    } else if (file_exists(jvm_legacy)) {
        snprintf(
            prefix,
            sizeof(prefix),
            "%s/lib/aarch64/server:%s/lib/aarch64:%s/../lib/aarch64",
            jre_home,
            jre_home,
            jre_home
        );
    } else {
        return;
    }

    const char *cur = getenv("LD_LIBRARY_PATH");
    size_t plen = strlen(prefix);
    if (cur && strncmp(cur, prefix, plen) == 0 && (cur[plen] == '\0' || cur[plen] == ':')) {
        return;
    }

    size_t new_len = plen + (cur && cur[0] ? strlen(cur) + 2 : 1);
    char *updated = (char *)malloc(new_len);
    if (!updated) return;
    if (cur && cur[0] != '\0') {
        snprintf(updated, new_len, "%s:%s", prefix, cur);
    } else {
        snprintf(updated, new_len, "%s", prefix);
    }
    setenv("LD_LIBRARY_PATH", updated, 1);
    free(updated);

    char msg[1024];
    snprintf(msg, sizeof(msg), "Adjusted LD_LIBRARY_PATH prefix for OpenJDK: %s", prefix);
    log_line_both(msg);
}

static void mcw_try_dlopen_log(const char *path, int warn_on_fail) {
    if (!path || path[0] == '\0') return;
    dlerror();
    void *h = dlopen(path, RTLD_GLOBAL | RTLD_LAZY);
    if (!h && warn_on_fail) {
        const char *err = dlerror();
        char msg[1024];
        snprintf(msg, sizeof(msg), "preload dlopen('%s') failed: %s", path, err ? err : "unknown");
        log_line_both(msg);
    }
}

static void mcw_preload_jre_libs(const char *jre_home) {
    if (!jre_home || jre_home[0] == '\0') return;
    char jvm_path[1024];
    char lib_dir[1024];
    char msg[1024];
    snprintf(jvm_path, sizeof(jvm_path), "%s/lib/server/libjvm.so", jre_home);
    snprintf(lib_dir, sizeof(lib_dir), "%s/lib", jre_home);
    if (!file_exists(jvm_path)) {
        snprintf(jvm_path, sizeof(jvm_path), "%s/lib/aarch64/server/libjvm.so", jre_home);
        snprintf(lib_dir, sizeof(lib_dir), "%s/lib/aarch64", jre_home);
    }

    mcw_try_dlopen_log("libc++_shared.so", 0);
    if (file_exists(jvm_path)) {
        dlerror();
        if (dlopen(jvm_path, RTLD_GLOBAL | RTLD_LAZY)) {
            snprintf(msg, sizeof(msg), "Preloaded libjvm: %s", jvm_path);
            log_line_both(msg);
        } else {
            const char *err = dlerror();
            snprintf(msg, sizeof(msg), "Preload libjvm('%s') failed: %s", jvm_path, err ? err : "unknown");
            log_line_both(msg);
        }
    }

    static const char *const k_core_libs[] = {
        "libverify.so",
        "libjava.so",
        "libjimage.so",
        "libzip.so",
        "libnet.so",
        "libnio.so",
        "libawt.so",
        "libawt_headless.so",
        "libfreetype.so",
        "libfontmanager.so",
    };
    char full_path[1280];
    for (size_t i = 0; i < sizeof(k_core_libs) / sizeof(k_core_libs[0]); i++) {
        snprintf(full_path, sizeof(full_path), "%s/%s", lib_dir, k_core_libs[i]);
        if (file_exists(full_path)) {
            mcw_try_dlopen_log(full_path, 0);
        }
    }

    DIR *dir = opendir(lib_dir);
    if (dir) {
        struct dirent *ent;
        while ((ent = readdir(dir)) != NULL) {
            const char *name = ent->d_name;
            if (!ends_with(name, ".so")) continue;
            if (strcmp(name, "libjsig.so") == 0 || strcmp(name, "libawt_xawt.so") == 0) continue;
            snprintf(full_path, sizeof(full_path), "%s/%s", lib_dir, name);
            if (file_exists(full_path)) {
                mcw_try_dlopen_log(full_path, 0);
            }
        }
        closedir(dir);
    }

    mcw_try_dlopen_log("libopenal.so", 0);
    mcw_try_dlopen_log("libfreetype.so", 0);
    mcw_try_dlopen_log("libjnidispatch.so", 0);

    const char *renderer = getenv("MCW_RENDERER_LIB");
    if (renderer && renderer[0] != '\0') {
        dlerror();
        if (dlopen(renderer, RTLD_GLOBAL | RTLD_LAZY)) {
            snprintf(msg, sizeof(msg), "Preloaded renderer: %s", renderer);
            log_line_both(msg);
        } else {
            const char *err = dlerror();
            snprintf(msg, sizeof(msg), "Preload renderer('%s') failed: %s", renderer, err ? err : "unknown");
            log_line_both(msg);
        }
    }
}

static void mcw_reset_signal_handlers(void) {
    struct sigaction clean_sa;
    memset(&clean_sa, 0, sizeof(clean_sa));
    for (int sigid = SIGHUP; sigid < NSIG; sigid++) {
        // Android warns on SIGSEGV -> SIG_DFL; JVM installs its own SIGSEGV handler during startup.
        clean_sa.sa_handler = (sigid == SIGSEGV) ? SIG_IGN : SIG_DFL;
        sigaction(sigid, &clean_sa, NULL);
    }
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
    if (!j_libjli_path || !j_working_dir || !j_argv) return -1;

    const char *log_file = j_log_file ? (*env)->GetStringUTFChars(env, j_log_file, NULL) : NULL;
    start_stdio_redirect(log_file);
    if (j_log_file && log_file) (*env)->ReleaseStringUTFChars(env, j_log_file, log_file);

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
                if (k && v && k[0] != '\0') setenv(k, v, 1);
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
    if (!libjli_path) return -11;
    char jre_home[1024];
    derive_jre_home(libjli_path, jre_home, sizeof(jre_home));
    mcw_ensure_jre_ld_library_path(jre_home);

    char msg[1024];
    snprintf(msg, sizeof(msg), "Loading libjli: %s", libjli_path);
    log_line_both(msg);

    // Ensure libc++_shared.so is globally loaded before Android Bionic JRE 17-25 libjli.so / libjvm.so.
    dlopen("libc++_shared.so", RTLD_GLOBAL | RTLD_LAZY);
    void *handle = dlopen(libjli_path, RTLD_GLOBAL | RTLD_LAZY);
    (*env)->ReleaseStringUTFChars(env, j_libjli_path, libjli_path);
    if (!handle) {
        const char *err = dlerror();
        snprintf(msg, sizeof(msg), "dlopen(libjli) failed: %s", err ? err : "unknown error");
        log_line_both(msg);
        return -11;
    }

    mcw_preload_jre_libs(jre_home);
    mcw_reset_signal_handlers();

    dlerror();
    JLI_Launch_fn jli_launch = (JLI_Launch_fn)dlsym(handle, "JLI_Launch");
    if (!jli_launch) {
        const char *err = dlerror();
        snprintf(msg, sizeof(msg), "dlsym(JLI_Launch) failed: %s", err ? err : "unknown error");
        log_line_both(msg);
        return -12;
    }

    jsize argc = (*env)->GetArrayLength(env, j_argv);
    if (argc <= 0) return -2;
    char **c_argv = (char **)calloc((size_t)argc, sizeof(char *));
    if (!c_argv) return -3;
    for (jsize i = 0; i < argc; i++) {
        jstring item = (jstring)(*env)->GetObjectArrayElement(env, j_argv, i);
        if (!item) { c_argv[i] = strdup(""); continue; }
        const char *utf = (*env)->GetStringUTFChars(env, item, NULL);
        c_argv[i] = strdup(utf ? utf : "");
        if (utf) (*env)->ReleaseStringUTFChars(env, item, utf);
        (*env)->DeleteLocalRef(env, item);
    }

    snprintf(msg, sizeof(msg), "Invoking JLI_Launch with %d args...", (int)argc);
    log_line_both(msg);
    int rc = jli_launch(
        (int)argc,
        c_argv,
        0,
        NULL,
        0,
        NULL,
        "1.8.0-internal",
        "1.8",
        c_argv[0],
        c_argv[0],
        0,
        1,
        0,
        0
    );
    snprintf(msg, sizeof(msg), "JLI_Launch exited with code %d", rc);
    log_line_both(msg);
    free_c_argv(c_argv, (int)argc);
    return (jint)rc;
}
