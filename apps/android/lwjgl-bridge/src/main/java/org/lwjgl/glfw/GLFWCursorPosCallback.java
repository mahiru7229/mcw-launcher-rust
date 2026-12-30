package org.lwjgl.glfw;

public abstract class GLFWCursorPosCallback implements GLFWCursorPosCallbackI, AutoCloseable {
    public GLFWCursorPosCallback set(long window) { return GLFW.glfwSetCursorPosCallback(window, this); }
    public void free() {}
    @Override public void close() { free(); }
    public static GLFWCursorPosCallback create(final GLFWCursorPosCallbackI d) {
        return new GLFWCursorPosCallback() {
            @Override public void invoke(long w, double x, double y) { d.invoke(w, x, y); }
        };
    }
}
