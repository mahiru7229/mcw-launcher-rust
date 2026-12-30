package org.lwjgl.glfw;

import java.nio.DoubleBuffer;
import java.nio.FloatBuffer;
import java.nio.IntBuffer;
import java.util.HashMap;
import java.util.Map;

/**
 * Clean-room MIT GLFW compatibility layer for Android SurfaceView + EGL ES 3 + MobileGlues.
 * Covers the org.lwjgl.glfw entrypoints used by Minecraft Java Edition 1.13-1.21/26.x.
 */
public final class GLFW {
    public static final int GLFW_TRUE = 1;
    public static final int GLFW_FALSE = 0;
    public static final int GLFW_RELEASE = 0;
    public static final int GLFW_PRESS = 1;
    public static final int GLFW_REPEAT = 2;

    public static final int GLFW_CURSOR = 0x00033001;
    public static final int GLFW_CURSOR_NORMAL = 0x00034001;
    public static final int GLFW_CURSOR_HIDDEN = 0x00034002;
    public static final int GLFW_CURSOR_DISABLED = 0x00034003;
    public static final int GLFW_RAW_MOUSE_MOTION = 0x00033005;

    public static final int GLFW_CLIENT_API = 0x00022001;
    public static final int GLFW_CONTEXT_VERSION_MAJOR = 0x00022002;
    public static final int GLFW_CONTEXT_VERSION_MINOR = 0x00022003;
    public static final int GLFW_OPENGL_FORWARD_COMPAT = 0x00022006;
    public static final int GLFW_OPENGL_PROFILE = 0x00022008;
    public static final int GLFW_OPENGL_API = 0x00030001;
    public static final int GLFW_OPENGL_CORE_PROFILE = 0x00032001;
    public static final int GLFW_VISIBLE = 0x00020004;
    public static final int GLFW_RESIZABLE = 0x00020003;
    public static final int GLFW_FOCUSED = 0x00020001;

    public static final int GLFW_MOUSE_BUTTON_LEFT = 0;
    public static final int GLFW_MOUSE_BUTTON_RIGHT = 1;
    public static final int GLFW_MOUSE_BUTTON_MIDDLE = 2;

    public static final int GLFW_MOD_SHIFT = 0x1;
    public static final int GLFW_MOD_CONTROL = 0x2;
    public static final int GLFW_MOD_ALT = 0x4;
    public static final int GLFW_MOD_SUPER = 0x8;

    public static final int GLFW_KEY_UNKNOWN = -1;
    public static final int GLFW_KEY_SPACE = 32;
    public static final int GLFW_KEY_ESCAPE = 256;
    public static final int GLFW_KEY_ENTER = 257;
    public static final int GLFW_KEY_TAB = 258;
    public static final int GLFW_KEY_BACKSPACE = 259;
    public static final int GLFW_KEY_LEFT_SHIFT = 340;
    public static final int GLFW_KEY_LEFT_CONTROL = 341;
    public static final int GLFW_KEY_RIGHT_SHIFT = 344;
    public static final int GLFW_KEY_RIGHT_CONTROL = 345;
    public static final int GLFW_KEY_LAST = 348;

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
    private static int cursorMode = GLFW_CURSOR_NORMAL;
    private static double cursorX = 0.0;
    private static double cursorY = 0.0;
    private static double timeOriginSec = System.nanoTime() / 1_000_000_000.0;
    private static String clipboard = "";
    private static final Map<Integer, Integer> hints = new HashMap<>();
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
    private static GLFWWindowFocusCallback windowFocusCallback;
    private static GLFWCursorEnterCallback cursorEnterCallback;
    private static GLFWDropCallback dropCallback;
    private static GLFWMonitorCallback monitorCallback;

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

    public static void glfwTerminate() {
        McwGlfwNative.nativeDestroyEgl();
        initialized = false;
    }

    public static void glfwDefaultWindowHints() { hints.clear(); }
    public static void glfwWindowHint(int hint, int value) { hints.put(hint, value); }
    public static void glfwWindowHintString(int hint, CharSequence value) {}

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
        return MAIN_WINDOW;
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
        if (sw > 0 && sh > 0 && (sw != windowWidth || sh != windowHeight)) {
            windowWidth = sw;
            windowHeight = sh;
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
    public static void glfwSetWindowIcon(long window, Object images) {}
    public static void glfwShowWindow(long window) {}
    public static void glfwHideWindow(long window) {}
    public static void glfwFocusWindow(long window) {
        if (windowFocusCallback != null) windowFocusCallback.invoke(window, true);
    }
    public static void glfwRequestWindowAttention(long window) {}
    public static void glfwSetWindowMonitor(long window, long monitor, int x, int y, int w, int h, int rate) {}
    public static int glfwGetWindowAttrib(long window, int attrib) {
        return attrib == GLFW_FOCUSED || attrib == GLFW_VISIBLE ? GLFW_TRUE : GLFW_FALSE;
    }

    public static void glfwGetFramebufferSize(long window, IntBuffer width, IntBuffer height) {
        int sw = McwGlfwNative.nativeGetWidth();
        int sh = McwGlfwNative.nativeGetHeight();
        if (sw > 0 && sh > 0) { windowWidth = sw; windowHeight = sh; }
        if (width != null && width.hasRemaining()) width.put(width.position(), windowWidth);
        if (height != null && height.hasRemaining()) height.put(height.position(), windowHeight);
    }
    public static void glfwGetFramebufferSize(long window, int[] width, int[] height) {
        if (width != null && width.length > 0) width[0] = windowWidth;
        if (height != null && height.length > 0) height[0] = windowHeight;
    }

    public static void glfwGetWindowSize(long window, IntBuffer width, IntBuffer height) {
        glfwGetFramebufferSize(window, width, height);
    }
    public static void glfwGetWindowPos(long window, IntBuffer x, IntBuffer y) {
        if (x != null && x.hasRemaining()) x.put(x.position(), 0);
        if (y != null && y.hasRemaining()) y.put(y.position(), 0);
    }
    public static void glfwSetWindowPos(long window, int x, int y) {}
    public static void glfwSetWindowSize(long window, int w, int h) { windowWidth = w; windowHeight = h; }
    public static void glfwSetWindowSizeLimits(long window, int minW, int minH, int maxW, int maxH) {}

    public static long glfwGetPrimaryMonitor() { return PRIMARY_MONITOR; }
    public static GLFWVidMode glfwGetVideoMode(long monitor) {
        int sw = McwGlfwNative.nativeGetWidth();
        int sh = McwGlfwNative.nativeGetHeight();
        return new GLFWVidMode(sw > 0 ? sw : windowWidth, sh > 0 ? sh : windowHeight, 8, 8, 8, 60);
    }
    public static void glfwGetMonitorPos(long monitor, IntBuffer x, IntBuffer y) {
        if (x != null && x.hasRemaining()) x.put(x.position(), 0);
        if (y != null && y.hasRemaining()) y.put(y.position(), 0);
    }
    public static void glfwGetMonitorContentScale(long monitor, FloatBuffer x, FloatBuffer y) {
        if (x != null && x.hasRemaining()) x.put(x.position(), 1.0f);
        if (y != null && y.hasRemaining()) y.put(y.position(), 1.0f);
    }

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
    public static void glfwSetCursorPos(long window, double x, double y) { cursorX = x; cursorY = y; }

    public static double glfwGetTime() { return (System.nanoTime() / 1_000_000_000.0) - timeOriginSec; }
    public static void glfwSetTime(double time) { timeOriginSec = (System.nanoTime() / 1_000_000_000.0) - time; }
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
    public static String glfwGetVersionString() { return "3.3.3 MCW-Android-Bridge"; }
    public static int glfwGetError(Object description) { return 0; }
    public static long glfwGetProcAddress(CharSequence procname) {
        return McwGlfwNative.nativeGetGlProcAddress(procname == null ? "" : procname.toString());
    }

    private static int currentMods() {
        int m = 0;
        if (keyStates[GLFW_KEY_LEFT_SHIFT] == GLFW_PRESS || keyStates[GLFW_KEY_RIGHT_SHIFT] == GLFW_PRESS) {
            m |= GLFW_MOD_SHIFT;
        }
        if (keyStates[GLFW_KEY_LEFT_CONTROL] == GLFW_PRESS || keyStates[GLFW_KEY_RIGHT_CONTROL] == GLFW_PRESS) {
            m |= GLFW_MOD_CONTROL;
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
        return prev;
    }
    public static GLFWWindowSizeCallback glfwSetWindowSizeCallback(long w, GLFWWindowSizeCallbackI cb) {
        GLFWWindowSizeCallback prev = windowSizeCallback;
        windowSizeCallback = cb == null ? null : (cb instanceof GLFWWindowSizeCallback ? (GLFWWindowSizeCallback) cb : GLFWWindowSizeCallback.create(cb));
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
}
