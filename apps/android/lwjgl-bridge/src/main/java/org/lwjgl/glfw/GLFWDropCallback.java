package org.lwjgl.glfw;

public abstract class GLFWDropCallback implements GLFWDropCallbackI, AutoCloseable {
    public GLFWDropCallback set(long window) { return GLFW.glfwSetDropCallback(window, this); }
    public void free() {}
    @Override public void close() { free(); }
    public static GLFWDropCallback create(final GLFWDropCallbackI d) {
        return new GLFWDropCallback() {
            @Override public void invoke(long w, int c, long n) { d.invoke(w, c, n); }
        };
    }
}
