package org.lwjgl.glfw;

public final class McwGlfwNative {
    static {
        try {
            System.loadLibrary("mcw_gamehost");
        } catch (UnsatisfiedLinkError ignored) {
            // Already loaded in-process by GameActivity (:game).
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
