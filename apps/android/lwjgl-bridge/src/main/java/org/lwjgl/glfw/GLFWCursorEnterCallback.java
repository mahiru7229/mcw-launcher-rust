package org.lwjgl.glfw;

public abstract class GLFWCursorEnterCallback implements GLFWCursorEnterCallbackI, AutoCloseable {
    public GLFWCursorEnterCallback set(long window) { return GLFW.glfwSetCursorEnterCallback(window, this); }
    public void free() {}
    @Override public void close() { free(); }
    public static GLFWCursorEnterCallback create(final GLFWCursorEnterCallbackI d) {
        return new GLFWCursorEnterCallback() {
            @Override public void invoke(long w, boolean entered) { d.invoke(w, entered); }
        };
    }
}
