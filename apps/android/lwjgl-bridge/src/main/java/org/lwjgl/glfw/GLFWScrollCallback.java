package org.lwjgl.glfw;

public abstract class GLFWScrollCallback implements GLFWScrollCallbackI, AutoCloseable {
    public GLFWScrollCallback set(long window) { return GLFW.glfwSetScrollCallback(window, this); }
    public void free() {}
    @Override public void close() { free(); }
    public static GLFWScrollCallback create(final GLFWScrollCallbackI d) {
        return new GLFWScrollCallback() {
            @Override public void invoke(long w, double dx, double dy) { d.invoke(w, dx, dy); }
        };
    }
}
