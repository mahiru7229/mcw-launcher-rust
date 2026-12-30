package org.lwjgl.glfw;

import org.lwjgl.BufferUtils;
import org.lwjgl.PointerBuffer;
import org.lwjgl.system.MemoryUtil;
import org.lwjgl.system.SharedLibrary;

import java.nio.ByteBuffer;
import java.nio.DoubleBuffer;
import java.nio.FloatBuffer;
import java.nio.IntBuffer;
import java.util.HashMap;
import java.util.Map;

/**
 * Clean-room MIT GLFW 3.4 compatibility layer for Android SurfaceView + EGL ES 3 + MobileGlues.
 * Covers the org.lwjgl.glfw entrypoints used by Minecraft Java Edition 1.13-1.21.11 (LWJGL 3.3.3).
 */
public final class GLFW {
    public static final int GLFW_TRUE = 1;
    public static final int GLFW_FALSE = 0;
    public static final int GLFW_RELEASE = 0;
    public static final int GLFW_PRESS = 1;
    public static final int GLFW_REPEAT = 2;
    public static final int GLFW_DONT_CARE = -1;

    public static final int GLFW_NO_ERROR = 0;
    public static final int GLFW_PLATFORM_ERROR = 0x00010008;
    public static final int GLFW_FORMAT_UNAVAILABLE = 0x00010009;

    public static final int GLFW_CURSOR = 0x00033001;
    public static final int GLFW_STICKY_KEYS = 0x00033002;
    public static final int GLFW_STICKY_MOUSE_BUTTONS = 0x00033003;
    public static final int GLFW_LOCK_KEY_MODS = 0x00033004;
    public static final int GLFW_RAW_MOUSE_MOTION = 0x00033005;
    public static final int GLFW_CURSOR_NORMAL = 0x00034001;
    public static final int GLFW_CURSOR_HIDDEN = 0x00034002;
    public static final int GLFW_CURSOR_DISABLED = 0x00034003;

    public static final int GLFW_ARROW_CURSOR = 0x00036001;
    public static final int GLFW_IBEAM_CURSOR = 0x00036002;
    public static final int GLFW_CROSSHAIR_CURSOR = 0x00036003;
    public static final int GLFW_POINTING_HAND_CURSOR = 0x00036004;
    public static final int GLFW_RESIZE_EW_CURSOR = 0x00036005;
    public static final int GLFW_RESIZE_NS_CURSOR = 0x00036006;
    public static final int GLFW_RESIZE_NWSE_CURSOR = 0x00036007;
    public static final int GLFW_RESIZE_NESW_CURSOR = 0x00036008;
    public static final int GLFW_RESIZE_ALL_CURSOR = 0x00036009;
    public static final int GLFW_NOT_ALLOWED_CURSOR = 0x0003600A;
    public static final int GLFW_HRESIZE_CURSOR = GLFW_RESIZE_EW_CURSOR;
    public static final int GLFW_VRESIZE_CURSOR = GLFW_RESIZE_NS_CURSOR;
    public static final int GLFW_HAND_CURSOR = GLFW_POINTING_HAND_CURSOR;

    public static final int GLFW_FOCUSED = 0x00020001;
    public static final int GLFW_ICONIFIED = 0x00020002;
    public static final int GLFW_RESIZABLE = 0x00020003;
    public static final int GLFW_VISIBLE = 0x00020004;
    public static final int GLFW_DECORATED = 0x00020005;
    public static final int GLFW_AUTO_ICONIFY = 0x00020006;
    public static final int GLFW_FLOATING = 0x00020007;
    public static final int GLFW_MAXIMIZED = 0x00020008;
    public static final int GLFW_TRANSPARENT_FRAMEBUFFER = 0x0002000A;
    public static final int GLFW_HOVERED = 0x0002000B;
    public static final int GLFW_FOCUS_ON_SHOW = 0x0002000C;

    public static final int GLFW_SRGB_CAPABLE = 0x0002100E;
    public static final int GLFW_SAMPLES = 0x0002100D;
    public static final int GLFW_DOUBLEBUFFER = 0x00021010;

    public static final int GLFW_CLIENT_API = 0x00022001;
    public static final int GLFW_CONTEXT_VERSION_MAJOR = 0x00022002;
    public static final int GLFW_CONTEXT_VERSION_MINOR = 0x00022003;
    public static final int GLFW_OPENGL_FORWARD_COMPAT = 0x00022006;
    public static final int GLFW_OPENGL_DEBUG_CONTEXT = 0x00022007;
    public static final int GLFW_OPENGL_PROFILE = 0x00022008;
    public static final int GLFW_CONTEXT_CREATION_API = 0x0002200B;
    public static final int GLFW_SCALE_TO_MONITOR = 0x0002200C;

    public static final int GLFW_NO_API = 0;
    public static final int GLFW_OPENGL_API = 0x00030001;
    public static final int GLFW_OPENGL_ES_API = 0x00030002;
    public static final int GLFW_NATIVE_CONTEXT_API = 0x00036001;
    public static final int GLFW_EGL_CONTEXT_API = 0x00036002;
    public static final int GLFW_OPENGL_ANY_PROFILE = 0;
    public static final int GLFW_OPENGL_CORE_PROFILE = 0x00032001;
    public static final int GLFW_OPENGL_COMPAT_PROFILE = 0x00032002;

    public static final int GLFW_JOYSTICK_HAT_BUTTONS = 0x00050001;
    public static final int GLFW_ANGLE_PLATFORM_TYPE = 0x00050002;
    public static final int GLFW_PLATFORM = 0x00050003;
    public static final int GLFW_COCOA_CHDIR_RESOURCES = 0x00051001;
    public static final int GLFW_COCOA_MENUBAR = 0x00051002;
    public static final int GLFW_WAYLAND_LIBDECOR = 0x00053001;
    public static final int GLFW_WAYLAND_PREFER_LIBDECOR = 0x00038001;
    public static final int GLFW_WAYLAND_DISABLE_LIBDECOR = 0x00038002;

    public static final int GLFW_ANY_PLATFORM = 0x00060000;
    public static final int GLFW_PLATFORM_WIN32 = 0x00060001;
    public static final int GLFW_PLATFORM_COCOA = 0x00060002;
    public static final int GLFW_PLATFORM_WAYLAND = 0x00060003;
    public static final int GLFW_PLATFORM_X11 = 0x00060004;
    public static final int GLFW_PLATFORM_NULL = 0x00060005;

    public static final int GLFW_MOUSE_BUTTON_1 = 0;
    public static final int GLFW_MOUSE_BUTTON_2 = 1;
    public static final int GLFW_MOUSE_BUTTON_3 = 2;
    public static final int GLFW_MOUSE_BUTTON_4 = 3;
    public static final int GLFW_MOUSE_BUTTON_5 = 4;
    public static final int GLFW_MOUSE_BUTTON_6 = 5;
    public static final int GLFW_MOUSE_BUTTON_7 = 6;
    public static final int GLFW_MOUSE_BUTTON_8 = 7;
    public static final int GLFW_MOUSE_BUTTON_LAST = GLFW_MOUSE_BUTTON_8;
    public static final int GLFW_MOUSE_BUTTON_LEFT = GLFW_MOUSE_BUTTON_1;
    public static final int GLFW_MOUSE_BUTTON_RIGHT = GLFW_MOUSE_BUTTON_2;
    public static final int GLFW_MOUSE_BUTTON_MIDDLE = GLFW_MOUSE_BUTTON_3;

    public static final int GLFW_MOD_SHIFT = 0x1;
    public static final int GLFW_MOD_CONTROL = 0x2;
    public static final int GLFW_MOD_ALT = 0x4;
    public static final int GLFW_MOD_SUPER = 0x8;
    public static final int GLFW_MOD_CAPS_LOCK = 0x10;
    public static final int GLFW_MOD_NUM_LOCK = 0x20;

    public static final int GLFW_KEY_UNKNOWN = -1;
    public static final int GLFW_KEY_SPACE = 32;
    public static final int GLFW_KEY_0 = 48;
    public static final int GLFW_KEY_1 = 49;
    public static final int GLFW_KEY_2 = 50;
    public static final int GLFW_KEY_3 = 51;
    public static final int GLFW_KEY_4 = 52;
    public static final int GLFW_KEY_5 = 53;
    public static final int GLFW_KEY_6 = 54;
    public static final int GLFW_KEY_7 = 55;
    public static final int GLFW_KEY_8 = 56;
    public static final int GLFW_KEY_9 = 57;
    public static final int GLFW_KEY_A = 65;
    public static final int GLFW_KEY_B = 66;
    public static final int GLFW_KEY_C = 67;
    public static final int GLFW_KEY_D = 68;
    public static final int GLFW_KEY_E = 69;
    public static final int GLFW_KEY_F = 70;
    public static final int GLFW_KEY_G = 71;
    public static final int GLFW_KEY_H = 72;
    public static final int GLFW_KEY_I = 73;
    public static final int GLFW_KEY_J = 74;
    public static final int GLFW_KEY_K = 75;
    public static final int GLFW_KEY_L = 76;
    public static final int GLFW_KEY_M = 77;
    public static final int GLFW_KEY_N = 78;
    public static final int GLFW_KEY_O = 79;
    public static final int GLFW_KEY_P = 80;
    public static final int GLFW_KEY_Q = 81;
    public static final int GLFW_KEY_R = 82;
    public static final int GLFW_KEY_S = 83;
    public static final int GLFW_KEY_T = 84;
    public static final int GLFW_KEY_U = 85;
    public static final int GLFW_KEY_V = 86;
    public static final int GLFW_KEY_W = 87;
    public static final int GLFW_KEY_X = 88;
    public static final int GLFW_KEY_Y = 89;
    public static final int GLFW_KEY_Z = 90;
    public static final int GLFW_KEY_ESCAPE = 256;
    public static final int GLFW_KEY_ENTER = 257;
    public static final int GLFW_KEY_TAB = 258;
    public static final int GLFW_KEY_BACKSPACE = 259;
    public static final int GLFW_KEY_INSERT = 260;
    public static final int GLFW_KEY_DELETE = 261;
    public static final int GLFW_KEY_RIGHT = 262;
    public static final int GLFW_KEY_LEFT = 263;
    public static final int GLFW_KEY_DOWN = 264;
    public static final int GLFW_KEY_UP = 265;
    public static final int GLFW_KEY_PAGE_UP = 266;
    public static final int GLFW_KEY_PAGE_DOWN = 267;
    public static final int GLFW_KEY_HOME = 268;
    public static final int GLFW_KEY_END = 269;
    public static final int GLFW_KEY_CAPS_LOCK = 280;
    public static final int GLFW_KEY_SCROLL_LOCK = 281;
    public static final int GLFW_KEY_NUM_LOCK = 282;
    public static final int GLFW_KEY_PRINT_SCREEN = 283;
    public static final int GLFW_KEY_PAUSE = 284;
    public static final int GLFW_KEY_F1 = 290;
    public static final int GLFW_KEY_F2 = 291;
    public static final int GLFW_KEY_F3 = 292;
    public static final int GLFW_KEY_F4 = 293;
    public static final int GLFW_KEY_F5 = 294;
    public static final int GLFW_KEY_F6 = 295;
    public static final int GLFW_KEY_F7 = 296;
    public static final int GLFW_KEY_F8 = 297;
    public static final int GLFW_KEY_F9 = 298;
    public static final int GLFW_KEY_F10 = 299;
    public static final int GLFW_KEY_F11 = 300;
    public static final int GLFW_KEY_F12 = 301;
    public static final int GLFW_KEY_F13 = 302;
    public static final int GLFW_KEY_F14 = 303;
    public static final int GLFW_KEY_F15 = 304;
    public static final int GLFW_KEY_F16 = 305;
    public static final int GLFW_KEY_F17 = 306;
    public static final int GLFW_KEY_F18 = 307;
    public static final int GLFW_KEY_F19 = 308;
    public static final int GLFW_KEY_F20 = 309;
    public static final int GLFW_KEY_F21 = 310;
    public static final int GLFW_KEY_F22 = 311;
    public static final int GLFW_KEY_F23 = 312;
    public static final int GLFW_KEY_F24 = 313;
    public static final int GLFW_KEY_F25 = 314;
    public static final int GLFW_KEY_LEFT_SHIFT = 340;
    public static final int GLFW_KEY_LEFT_CONTROL = 341;
    public static final int GLFW_KEY_LEFT_ALT = 342;
    public static final int GLFW_KEY_LEFT_SUPER = 343;
    public static final int GLFW_KEY_RIGHT_SHIFT = 344;
    public static final int GLFW_KEY_RIGHT_CONTROL = 345;
    public static final int GLFW_KEY_RIGHT_ALT = 346;
    public static final int GLFW_KEY_RIGHT_SUPER = 347;
    public static final int GLFW_KEY_MENU = 348;
    public static final int GLFW_KEY_LAST = GLFW_KEY_MENU;

    private static final int EVENT_KEY = 1;
    private static final int EVENT_MOUSE_BTN = 2;
    private static final int EVENT_CURSOR_POS = 3;
    private static final int EVENT_SCROLL = 4;
    private static final int EVENT_CHAR = 5;

    private static final long PRIMARY_MONITOR = 1L;
    private static final long MAIN_WINDOW = 1L;

    private static boolean initialized = false;
    private static boolean shouldClose = false;
    private static int windowWidth = 1280;
    private static int windowHeight = 720;
    private static boolean pendingSizeSync = true;
    private static int cursorMode = GLFW_CURSOR_NORMAL;
    private static double cursorX = 0.0;
    private static double cursorY = 0.0;
    private static double timeOriginSec = System.nanoTime() / 1_000_000_000.0;
    private static String clipboard = "";
    private static final Map<Integer, Integer> hints = new HashMap<>();
    private static final Map<Long, Long> windowUserPointers = new HashMap<>();
    private static final Map<Long, Long> monitorUserPointers = new HashMap<>();
    private static final Map<Integer, Long> joystickUserPointers = new HashMap<>();
    private static final int[] keyStates = new int[GLFW_KEY_LAST + 1];
    private static final int[] mouseStates = new int[8];

    private static GLFWErrorCallback errorCallback;
    private static GLFWKeyCallback keyCallback;
    private static GLFWCharCallback charCallback;
    private static GLFWCharModsCallback charModsCallback;
    private static GLFWCursorPosCallback cursorPosCallback;
    private static GLFWMouseButtonCallback mouseButtonCallback;
    private static GLFWScrollCallback scrollCallback;
    private static GLFWFramebufferSizeCallback framebufferSizeCallback;
    private static GLFWWindowSizeCallback windowSizeCallback;
    private static GLFWWindowPosCallback windowPosCallback;
    private static GLFWWindowCloseCallback windowCloseCallback;
    private static GLFWWindowIconifyCallback windowIconifyCallback;
    private static GLFWWindowMaximizeCallback windowMaximizeCallback;
    private static GLFWWindowContentScaleCallback windowContentScaleCallback;
    private static GLFWWindowRefreshCallback windowRefreshCallback;
    private static GLFWWindowFocusCallback windowFocusCallback;
    private static GLFWCursorEnterCallback cursorEnterCallback;
    private static GLFWDropCallback dropCallback;
    private static GLFWMonitorCallback monitorCallback;
    private static GLFWJoystickCallback joystickCallback;

    private GLFW() {}

    static String getErrorDescription(long ptr) {
        return ptr == 0L ? "Unknown GLFW error" : "MCW Android GLFW bridge error #" + ptr;
    }

    public static boolean glfwInit() {
        initialized = true;
        shouldClose = false;
        timeOriginSec = System.nanoTime() / 1_000_000_000.0;
        int w = McwGlfwNative.nativeGetWidth();
        int h = McwGlfwNative.nativeGetHeight();
        if (w > 0 && h > 0) {
            windowWidth = w;
            windowHeight = h;
        }
        return true;
    }

    public static SharedLibrary getLibrary() { return null; }

    public static void glfwInitHint(int hint, int value) {}
    public static void glfwInitAllocator(GLFWAllocator allocator) {}

    public static void glfwGetVersion(IntBuffer major, IntBuffer minor, IntBuffer rev) {
        if (major != null && major.hasRemaining()) major.put(major.position(), 3);
        if (minor != null && minor.hasRemaining()) minor.put(minor.position(), 3);
        if (rev != null && rev.hasRemaining()) rev.put(rev.position(), 3);
    }

    public static void glfwGetVersion(int[] major, int[] minor, int[] rev) {
        if (major != null && major.length > 0) major[0] = 3;
        if (minor != null && minor.length > 0) minor[0] = 3;
        if (rev != null && rev.length > 0) rev[0] = 3;
    }

    public static boolean glfwExtensionSupported(CharSequence extension) { return false; }
    public static boolean glfwExtensionSupported(ByteBuffer extension) { return false; }

    public static void glfwTerminate() {
        McwGlfwNative.nativeDestroyEgl();
        initialized = false;
    }

    public static int glfwGetPlatform() {
        return GLFW_PLATFORM_X11;
    }

    public static boolean glfwPlatformSupported(int platform) {
        return platform == GLFW_PLATFORM_X11;
    }

    public static void glfwDefaultWindowHints() { hints.clear(); }
    public static void glfwWindowHint(int hint, int value) { hints.put(hint, value); }
    public static void glfwWindowHintString(int hint, CharSequence value) {}
    public static void glfwWindowHintString(int hint, ByteBuffer value) {}

    public static long glfwCreateWindow(int width, int height, CharSequence title, long monitor, long share) {
        if (!initialized && !glfwInit()) return 0L;
        int sw = McwGlfwNative.nativeGetWidth();
        int sh = McwGlfwNative.nativeGetHeight();
        windowWidth = sw > 0 ? sw : Math.max(width, 640);
        windowHeight = sh > 0 ? sh : Math.max(height, 360);
        if (!McwGlfwNative.nativeInitEgl(windowWidth, windowHeight)) {
            if (errorCallback != null) errorCallback.invoke(0x10006, 1L);
            return 0L;
        }
        shouldClose = false;
        pendingSizeSync = true;
        return MAIN_WINDOW;
    }

    public static long glfwCreateWindow(int width, int height, ByteBuffer title, long monitor, long share) {
        return glfwCreateWindow(width, height, MemoryUtil.memUTF8Safe(title), monitor, share);
    }

    public static void glfwDestroyWindow(long window) { McwGlfwNative.nativeDestroyEgl(); }
    public static void glfwMakeContextCurrent(long window) { McwGlfwNative.nativeMakeCurrent(window != 0L); }
    public static long glfwGetCurrentContext() { return MAIN_WINDOW; }
    public static void glfwSwapInterval(int interval) { McwGlfwNative.nativeSwapInterval(interval); }
    public static void glfwSwapBuffers(long window) { McwGlfwNative.nativeSwapBuffers(); }

    public static void glfwPollEvents() {
        int[] iv = new int[3];
        double[] dv = new double[2];
        while (McwGlfwNative.nativePollEvent(iv, dv)) {
            int type = iv[0];
            int a = iv[1];
            int b = iv[2];
            int mods = currentMods();
            switch (type) {
                case EVENT_KEY:
                    if (a >= 0 && a < keyStates.length) keyStates[a] = b;
                    if (keyCallback != null) keyCallback.invoke(MAIN_WINDOW, a, a, b, mods);
                    break;
                case EVENT_MOUSE_BTN:
                    if (a >= 0 && a < mouseStates.length) mouseStates[a] = b;
                    if (mouseButtonCallback != null) mouseButtonCallback.invoke(MAIN_WINDOW, a, b, mods);
                    break;
                case EVENT_CURSOR_POS:
                    cursorX = dv[0];
                    cursorY = dv[1];
                    if (cursorPosCallback != null) cursorPosCallback.invoke(MAIN_WINDOW, cursorX, cursorY);
                    break;
                case EVENT_SCROLL:
                    if (scrollCallback != null) scrollCallback.invoke(MAIN_WINDOW, dv[0], dv[1]);
                    break;
                case EVENT_CHAR:
                    if (charCallback != null) charCallback.invoke(MAIN_WINDOW, a);
                    if (charModsCallback != null) charModsCallback.invoke(MAIN_WINDOW, a, mods);
                    break;
                default:
                    break;
            }
        }
        int sw = McwGlfwNative.nativeGetWidth();
        int sh = McwGlfwNative.nativeGetHeight();
        if (sw > 0 && sh > 0 && (pendingSizeSync || sw != windowWidth || sh != windowHeight)) {
            windowWidth = sw;
            windowHeight = sh;
            pendingSizeSync = false;
            if (windowSizeCallback != null) windowSizeCallback.invoke(MAIN_WINDOW, sw, sh);
            if (framebufferSizeCallback != null) framebufferSizeCallback.invoke(MAIN_WINDOW, sw, sh);
        }
    }

    public static void glfwWaitEvents() { glfwPollEvents(); }
    public static void glfwWaitEventsTimeout(double timeout) { glfwPollEvents(); }
    public static void glfwPostEmptyEvent() {}

    public static boolean glfwWindowShouldClose(long window) { return shouldClose; }
    public static void glfwSetWindowShouldClose(long window, boolean value) { shouldClose = value; }
    public static void glfwSetWindowTitle(long window, CharSequence title) {}
    public static void glfwSetWindowTitle(long window, ByteBuffer title) {}
    public static void glfwSetWindowIcon(long window, GLFWImage.Buffer images) {}
    public static void glfwSetWindowOpacity(long window, float opacity) {}
    public static void glfwShowWindow(long window) {}
    public static void glfwHideWindow(long window) {}
    public static void glfwIconifyWindow(long window) {}
    public static void glfwRestoreWindow(long window) {}
    public static void glfwMaximizeWindow(long window) {}
    public static void glfwFocusWindow(long window) {
        if (windowFocusCallback != null) windowFocusCallback.invoke(window, true);
    }
    public static void glfwRequestWindowAttention(long window) {}
    public static long glfwGetWindowMonitor(long window) { return 0L; }
    public static void glfwSetWindowMonitor(long window, long monitor, int x, int y, int w, int h, int rate) {}
    public static float glfwGetWindowOpacity(long window) { return 1.0f; }
    public static long glfwGetWindowUserPointer(long window) {
        Long p = windowUserPointers.get(window);
        return p == null ? 0L : p;
    }
    public static void glfwSetWindowUserPointer(long window, long pointer) {
        windowUserPointers.put(window, pointer);
    }
    public static void glfwGetWindowFrameSize(long window, IntBuffer left, IntBuffer top, IntBuffer right, IntBuffer bottom) {
        if (left != null && left.hasRemaining()) left.put(left.position(), 0);
        if (top != null && top.hasRemaining()) top.put(top.position(), 0);
        if (right != null && right.hasRemaining()) right.put(right.position(), 0);
        if (bottom != null && bottom.hasRemaining()) bottom.put(bottom.position(), 0);
    }
    public static void glfwGetWindowFrameSize(long window, int[] left, int[] top, int[] right, int[] bottom) {
        if (left != null && left.length > 0) left[0] = 0;
        if (top != null && top.length > 0) top[0] = 0;
        if (right != null && right.length > 0) right[0] = 0;
        if (bottom != null && bottom.length > 0) bottom[0] = 0;
    }
    public static int glfwGetWindowAttrib(long window, int attrib) {
        return attrib == GLFW_FOCUSED || attrib == GLFW_VISIBLE ? GLFW_TRUE : GLFW_FALSE;
    }
    public static void glfwSetWindowAttrib(long window, int attrib, int value) {}

    public static void glfwGetFramebufferSize(long window, IntBuffer width, IntBuffer height) {
        int sw = McwGlfwNative.nativeGetWidth();
        int sh = McwGlfwNative.nativeGetHeight();
        if (sw > 0 && sh > 0) { windowWidth = sw; windowHeight = sh; }
        if (width != null && width.hasRemaining()) width.put(width.position(), windowWidth);
        if (height != null && height.hasRemaining()) height.put(height.position(), windowHeight);
    }
    public static void glfwGetFramebufferSize(long window, int[] width, int[] height) {
        int sw = McwGlfwNative.nativeGetWidth();
        int sh = McwGlfwNative.nativeGetHeight();
        if (sw > 0 && sh > 0) { windowWidth = sw; windowHeight = sh; }
        if (width != null && width.length > 0) width[0] = windowWidth;
        if (height != null && height.length > 0) height[0] = windowHeight;
    }

    public static void glfwGetWindowSize(long window, IntBuffer width, IntBuffer height) {
        glfwGetFramebufferSize(window, width, height);
    }
    public static void glfwGetWindowSize(long window, int[] width, int[] height) {
        glfwGetFramebufferSize(window, width, height);
    }
    public static void glfwGetWindowPos(long window, IntBuffer x, IntBuffer y) {
        if (x != null && x.hasRemaining()) x.put(x.position(), 0);
        if (y != null && y.hasRemaining()) y.put(y.position(), 0);
    }
    public static void glfwGetWindowPos(long window, int[] x, int[] y) {
        if (x != null && x.length > 0) x[0] = 0;
        if (y != null && y.length > 0) y[0] = 0;
    }
    public static void glfwGetWindowContentScale(long window, FloatBuffer x, FloatBuffer y) {
        if (x != null && x.hasRemaining()) x.put(x.position(), 1.0f);
        if (y != null && y.hasRemaining()) y.put(y.position(), 1.0f);
    }
    public static void glfwGetWindowContentScale(long window, float[] x, float[] y) {
        if (x != null && x.length > 0) x[0] = 1.0f;
        if (y != null && y.length > 0) y[0] = 1.0f;
    }
    public static void glfwSetWindowPos(long window, int x, int y) {}
    public static void glfwSetWindowSize(long window, int w, int h) { windowWidth = w; windowHeight = h; pendingSizeSync = true; }
    public static void glfwSetWindowSizeLimits(long window, int minW, int minH, int maxW, int maxH) {}
    public static void glfwSetWindowAspectRatio(long window, int numer, int denom) {}

    public static PointerBuffer glfwGetMonitors() {
        PointerBuffer buf = BufferUtils.createPointerBuffer(1);
        buf.put(0, PRIMARY_MONITOR);
        return buf;
    }
    public static long glfwGetPrimaryMonitor() { return PRIMARY_MONITOR; }
    public static String glfwGetMonitorName(long monitor) { return "MCW Android Display"; }
    public static GLFWVidMode glfwGetVideoMode(long monitor) {
        int sw = McwGlfwNative.nativeGetWidth();
        int sh = McwGlfwNative.nativeGetHeight();
        return GLFWVidMode.of(sw > 0 ? sw : windowWidth, sh > 0 ? sh : windowHeight, 8, 8, 8, 60);
    }
    public static GLFWVidMode.Buffer glfwGetVideoModes(long monitor) {
        int sw = McwGlfwNative.nativeGetWidth();
        int sh = McwGlfwNative.nativeGetHeight();
        return GLFWVidMode.ofSingle(sw > 0 ? sw : windowWidth, sh > 0 ? sh : windowHeight, 8, 8, 8, 60);
    }
    public static void glfwGetMonitorPos(long monitor, IntBuffer x, IntBuffer y) {
        if (x != null && x.hasRemaining()) x.put(x.position(), 0);
        if (y != null && y.hasRemaining()) y.put(y.position(), 0);
    }
    public static void glfwGetMonitorPos(long monitor, int[] x, int[] y) {
        if (x != null && x.length > 0) x[0] = 0;
        if (y != null && y.length > 0) y[0] = 0;
    }
    public static void glfwGetMonitorWorkarea(long monitor, IntBuffer x, IntBuffer y, IntBuffer w, IntBuffer h) {
        if (x != null && x.hasRemaining()) x.put(x.position(), 0);
        if (y != null && y.hasRemaining()) y.put(y.position(), 0);
        glfwGetFramebufferSize(MAIN_WINDOW, w, h);
    }
    public static void glfwGetMonitorWorkarea(long monitor, int[] x, int[] y, int[] w, int[] h) {
        if (x != null && x.length > 0) x[0] = 0;
        if (y != null && y.length > 0) y[0] = 0;
        glfwGetFramebufferSize(MAIN_WINDOW, w, h);
    }
    public static void glfwGetMonitorContentScale(long monitor, FloatBuffer x, FloatBuffer y) {
        if (x != null && x.hasRemaining()) x.put(x.position(), 1.0f);
        if (y != null && y.hasRemaining()) y.put(y.position(), 1.0f);
    }
    public static void glfwGetMonitorContentScale(long monitor, float[] x, float[] y) {
        if (x != null && x.length > 0) x[0] = 1.0f;
        if (y != null && y.length > 0) y[0] = 1.0f;
    }
    public static void glfwGetMonitorPhysicalSize(long monitor, IntBuffer widthMM, IntBuffer heightMM) {
        if (widthMM != null && widthMM.hasRemaining()) widthMM.put(widthMM.position(), 150);
        if (heightMM != null && heightMM.hasRemaining()) heightMM.put(heightMM.position(), 70);
    }
    public static void glfwGetMonitorPhysicalSize(long monitor, int[] widthMM, int[] heightMM) {
        if (widthMM != null && widthMM.length > 0) widthMM[0] = 150;
        if (heightMM != null && heightMM.length > 0) heightMM[0] = 70;
    }
    public static long glfwGetMonitorUserPointer(long monitor) {
        Long p = monitorUserPointers.get(monitor);
        return p == null ? 0L : p;
    }
    public static void glfwSetMonitorUserPointer(long monitor, long pointer) {
        monitorUserPointers.put(monitor, pointer);
    }
    public static GLFWGammaRamp glfwGetGammaRamp(long monitor) { return null; }
    public static void glfwSetGamma(long monitor, float gamma) {}
    public static void glfwSetGammaRamp(long monitor, GLFWGammaRamp ramp) {}

    public static void glfwSetInputMode(long window, int mode, int value) {
        if (mode == GLFW_CURSOR) {
            cursorMode = value;
            McwGlfwNative.nativeSetCursorGrabbed(value == GLFW_CURSOR_DISABLED);
        }
    }
    public static int glfwGetInputMode(long window, int mode) {
        return mode == GLFW_CURSOR ? cursorMode : GLFW_FALSE;
    }
    public static boolean glfwRawMouseMotionSupported() { return false; }

    public static void glfwGetCursorPos(long window, DoubleBuffer x, DoubleBuffer y) {
        if (x != null && x.hasRemaining()) x.put(x.position(), cursorX);
        if (y != null && y.hasRemaining()) y.put(y.position(), cursorY);
    }
    public static void glfwGetCursorPos(long window, double[] x, double[] y) {
        if (x != null && x.length > 0) x[0] = cursorX;
        if (y != null && y.length > 0) y[0] = cursorY;
    }
    public static void glfwSetCursorPos(long window, double x, double y) { cursorX = x; cursorY = y; }
    public static long glfwCreateStandardCursor(int shape) { return 1L; }
    public static long glfwCreateCursor(GLFWImage image, int xhot, int yhot) { return 1L; }
    public static void glfwSetCursor(long window, long cursor) {}
    public static void glfwDestroyCursor(long cursor) {}

    public static double glfwGetTime() { return (System.nanoTime() / 1_000_000_000.0) - timeOriginSec; }
    public static void glfwSetTime(double time) { timeOriginSec = (System.nanoTime() / 1_000_000_000.0) - time; }
    public static long glfwGetTimerValue() { return System.nanoTime(); }
    public static long glfwGetTimerFrequency() { return 1_000_000_000L; }

    public static int glfwGetKey(long window, int key) {
        return key >= 0 && key < keyStates.length ? keyStates[key] : GLFW_RELEASE;
    }
    public static int glfwGetMouseButton(long window, int button) {
        return button >= 0 && button < mouseStates.length ? mouseStates[button] : GLFW_RELEASE;
    }
    public static String glfwGetKeyName(int key, int scancode) { return null; }
    public static int glfwGetKeyScancode(int key) { return key; }

    public static String glfwGetClipboardString(long window) { return clipboard; }
    public static void glfwSetClipboardString(long window, CharSequence string) {
        clipboard = string == null ? "" : string.toString();
    }
    public static void glfwSetClipboardString(long window, ByteBuffer string) {
        String s = MemoryUtil.memUTF8Safe(string);
        clipboard = s == null ? "" : s;
    }

    public static String glfwGetVersionString() { return "3.3.3 MCW-Android-Bridge"; }
    public static int glfwGetError(PointerBuffer description) { return 0; }
    public static long glfwGetProcAddress(CharSequence procname) {
        return McwGlfwNative.nativeGetGlProcAddress(procname == null ? "" : procname.toString());
    }
    public static long glfwGetProcAddress(ByteBuffer procname) {
        String s = MemoryUtil.memUTF8Safe(procname);
        return glfwGetProcAddress(s == null ? "" : s);
    }

    public static boolean glfwJoystickPresent(int jid) { return false; }
    public static boolean glfwJoystickIsGamepad(int jid) { return false; }
    public static FloatBuffer glfwGetJoystickAxes(int jid) { return null; }
    public static ByteBuffer glfwGetJoystickButtons(int jid) { return null; }
    public static ByteBuffer glfwGetJoystickHats(int jid) { return null; }
    public static String glfwGetJoystickName(int jid) { return null; }
    public static String glfwGetJoystickGUID(int jid) { return null; }
    public static String glfwGetGamepadName(int jid) { return null; }
    public static long glfwGetJoystickUserPointer(int jid) {
        Long p = joystickUserPointers.get(jid);
        return p == null ? 0L : p;
    }
    public static void glfwSetJoystickUserPointer(int jid, long pointer) {
        joystickUserPointers.put(jid, pointer);
    }
    public static boolean glfwUpdateGamepadMappings(ByteBuffer string) { return false; }
    public static boolean glfwGetGamepadState(int jid, GLFWGamepadState state) { return false; }

    private static int currentMods() {
        int m = 0;
        if (keyStates[GLFW_KEY_LEFT_SHIFT] == GLFW_PRESS || keyStates[GLFW_KEY_RIGHT_SHIFT] == GLFW_PRESS) {
            m |= GLFW_MOD_SHIFT;
        }
        if (keyStates[GLFW_KEY_LEFT_CONTROL] == GLFW_PRESS || keyStates[GLFW_KEY_RIGHT_CONTROL] == GLFW_PRESS) {
            m |= GLFW_MOD_CONTROL;
        }
        if (keyStates[GLFW_KEY_LEFT_ALT] == GLFW_PRESS || keyStates[GLFW_KEY_RIGHT_ALT] == GLFW_PRESS) {
            m |= GLFW_MOD_ALT;
        }
        return m;
    }

    public static GLFWErrorCallback glfwSetErrorCallback(GLFWErrorCallbackI cb) {
        GLFWErrorCallback prev = errorCallback;
        errorCallback = cb == null ? null : (cb instanceof GLFWErrorCallback ? (GLFWErrorCallback) cb : GLFWErrorCallback.create(cb));
        return prev;
    }
    public static GLFWKeyCallback glfwSetKeyCallback(long w, GLFWKeyCallbackI cb) {
        GLFWKeyCallback prev = keyCallback;
        keyCallback = cb == null ? null : (cb instanceof GLFWKeyCallback ? (GLFWKeyCallback) cb : GLFWKeyCallback.create(cb));
        return prev;
    }
    public static GLFWCharCallback glfwSetCharCallback(long w, GLFWCharCallbackI cb) {
        GLFWCharCallback prev = charCallback;
        charCallback = cb == null ? null : (cb instanceof GLFWCharCallback ? (GLFWCharCallback) cb : GLFWCharCallback.create(cb));
        return prev;
    }
    public static GLFWCharModsCallback glfwSetCharModsCallback(long w, GLFWCharModsCallbackI cb) {
        GLFWCharModsCallback prev = charModsCallback;
        charModsCallback = cb == null ? null : (cb instanceof GLFWCharModsCallback ? (GLFWCharModsCallback) cb : GLFWCharModsCallback.create(cb));
        return prev;
    }
    public static GLFWCursorPosCallback glfwSetCursorPosCallback(long w, GLFWCursorPosCallbackI cb) {
        GLFWCursorPosCallback prev = cursorPosCallback;
        cursorPosCallback = cb == null ? null : (cb instanceof GLFWCursorPosCallback ? (GLFWCursorPosCallback) cb : GLFWCursorPosCallback.create(cb));
        return prev;
    }
    public static GLFWMouseButtonCallback glfwSetMouseButtonCallback(long w, GLFWMouseButtonCallbackI cb) {
        GLFWMouseButtonCallback prev = mouseButtonCallback;
        mouseButtonCallback = cb == null ? null : (cb instanceof GLFWMouseButtonCallback ? (GLFWMouseButtonCallback) cb : GLFWMouseButtonCallback.create(cb));
        return prev;
    }
    public static GLFWScrollCallback glfwSetScrollCallback(long w, GLFWScrollCallbackI cb) {
        GLFWScrollCallback prev = scrollCallback;
        scrollCallback = cb == null ? null : (cb instanceof GLFWScrollCallback ? (GLFWScrollCallback) cb : GLFWScrollCallback.create(cb));
        return prev;
    }
    public static GLFWFramebufferSizeCallback glfwSetFramebufferSizeCallback(long w, GLFWFramebufferSizeCallbackI cb) {
        GLFWFramebufferSizeCallback prev = framebufferSizeCallback;
        framebufferSizeCallback = cb == null ? null : (cb instanceof GLFWFramebufferSizeCallback ? (GLFWFramebufferSizeCallback) cb : GLFWFramebufferSizeCallback.create(cb));
        if (cb != null) pendingSizeSync = true;
        return prev;
    }
    public static GLFWWindowSizeCallback glfwSetWindowSizeCallback(long w, GLFWWindowSizeCallbackI cb) {
        GLFWWindowSizeCallback prev = windowSizeCallback;
        windowSizeCallback = cb == null ? null : (cb instanceof GLFWWindowSizeCallback ? (GLFWWindowSizeCallback) cb : GLFWWindowSizeCallback.create(cb));
        if (cb != null) pendingSizeSync = true;
        return prev;
    }
    public static GLFWWindowPosCallback glfwSetWindowPosCallback(long w, GLFWWindowPosCallbackI cb) {
        GLFWWindowPosCallback prev = windowPosCallback;
        windowPosCallback = cb == null ? null : (cb instanceof GLFWWindowPosCallback ? (GLFWWindowPosCallback) cb : GLFWWindowPosCallback.create(cb));
        return prev;
    }
    public static GLFWWindowCloseCallback glfwSetWindowCloseCallback(long w, GLFWWindowCloseCallbackI cb) {
        GLFWWindowCloseCallback prev = windowCloseCallback;
        windowCloseCallback = cb == null ? null : (cb instanceof GLFWWindowCloseCallback ? (GLFWWindowCloseCallback) cb : GLFWWindowCloseCallback.create(cb));
        return prev;
    }
    public static GLFWWindowIconifyCallback glfwSetWindowIconifyCallback(long w, GLFWWindowIconifyCallbackI cb) {
        GLFWWindowIconifyCallback prev = windowIconifyCallback;
        windowIconifyCallback = cb == null ? null : (cb instanceof GLFWWindowIconifyCallback ? (GLFWWindowIconifyCallback) cb : GLFWWindowIconifyCallback.create(cb));
        return prev;
    }
    public static GLFWWindowMaximizeCallback glfwSetWindowMaximizeCallback(long w, GLFWWindowMaximizeCallbackI cb) {
        GLFWWindowMaximizeCallback prev = windowMaximizeCallback;
        windowMaximizeCallback = cb == null ? null : (cb instanceof GLFWWindowMaximizeCallback ? (GLFWWindowMaximizeCallback) cb : GLFWWindowMaximizeCallback.create(cb));
        return prev;
    }
    public static GLFWWindowContentScaleCallback glfwSetWindowContentScaleCallback(long w, GLFWWindowContentScaleCallbackI cb) {
        GLFWWindowContentScaleCallback prev = windowContentScaleCallback;
        windowContentScaleCallback = cb == null ? null : (cb instanceof GLFWWindowContentScaleCallback ? (GLFWWindowContentScaleCallback) cb : GLFWWindowContentScaleCallback.create(cb));
        return prev;
    }
    public static GLFWWindowRefreshCallback glfwSetWindowRefreshCallback(long w, GLFWWindowRefreshCallbackI cb) {
        GLFWWindowRefreshCallback prev = windowRefreshCallback;
        windowRefreshCallback = cb == null ? null : (cb instanceof GLFWWindowRefreshCallback ? (GLFWWindowRefreshCallback) cb : GLFWWindowRefreshCallback.create(cb));
        return prev;
    }
    public static GLFWWindowFocusCallback glfwSetWindowFocusCallback(long w, GLFWWindowFocusCallbackI cb) {
        GLFWWindowFocusCallback prev = windowFocusCallback;
        windowFocusCallback = cb == null ? null : (cb instanceof GLFWWindowFocusCallback ? (GLFWWindowFocusCallback) cb : GLFWWindowFocusCallback.create(cb));
        return prev;
    }
    public static GLFWCursorEnterCallback glfwSetCursorEnterCallback(long w, GLFWCursorEnterCallbackI cb) {
        GLFWCursorEnterCallback prev = cursorEnterCallback;
        cursorEnterCallback = cb == null ? null : (cb instanceof GLFWCursorEnterCallback ? (GLFWCursorEnterCallback) cb : GLFWCursorEnterCallback.create(cb));
        return prev;
    }
    public static GLFWDropCallback glfwSetDropCallback(long w, GLFWDropCallbackI cb) {
        GLFWDropCallback prev = dropCallback;
        dropCallback = cb == null ? null : (cb instanceof GLFWDropCallback ? (GLFWDropCallback) cb : GLFWDropCallback.create(cb));
        return prev;
    }
    public static GLFWMonitorCallback glfwSetMonitorCallback(GLFWMonitorCallbackI cb) {
        GLFWMonitorCallback prev = monitorCallback;
        monitorCallback = cb == null ? null : (cb instanceof GLFWMonitorCallback ? (GLFWMonitorCallback) cb : GLFWMonitorCallback.create(cb));
        return prev;
    }
    public static GLFWJoystickCallback glfwSetJoystickCallback(GLFWJoystickCallbackI cb) {
        GLFWJoystickCallback prev = joystickCallback;
        joystickCallback = cb == null ? null : (cb instanceof GLFWJoystickCallback ? (GLFWJoystickCallback) cb : GLFWJoystickCallback.create(cb));
        return prev;
    }
}
