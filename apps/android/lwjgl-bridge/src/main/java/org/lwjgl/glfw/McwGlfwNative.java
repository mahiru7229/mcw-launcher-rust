package org.lwjgl.glfw;

import java.io.File;

public final class McwGlfwNative {
    static {
        try {
            String dir = System.getProperty("mcw.native.dir");
            if (dir == null || dir.isEmpty()) {
                dir = System.getenv("MCW_NATIVE_DIR");
            }
            if (dir != null && !dir.isEmpty()) {
                File so = new File(dir, "libmcw_gamehost.so");
                if (so.isFile()) {
                    System.load(so.getAbsolutePath());
                } else {
                    System.loadLibrary("mcw_gamehost");
                }
            } else {
                System.loadLibrary("mcw_gamehost");
            }
        } catch (UnsatisfiedLinkError err) {
            System.err.println("[MCW-GLFW] Failed to load libmcw_gamehost.so: " + err.getMessage());
        }
    }

    private McwGlfwNative() {}

    public static native boolean nativeInitEgl(int width, int height);
    public static native boolean nativeMakeCurrent(boolean bind);
    public static native void nativeSwapBuffers();
    public static native void nativeSwapInterval(int interval);
    public static native void nativeDestroyEgl();
    public static native int nativeGetWidth();
    public static native int nativeGetHeight();
    public static native void nativeSetCursorGrabbed(boolean grabbed);
    public static native boolean nativePollEvent(int[] outInts, double[] outDoubles);
    public static native long nativeGetGlProcAddress(String name);
}
