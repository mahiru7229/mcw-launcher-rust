package org.lwjgl.glfw;

public abstract class GLFWWindowContentScaleCallback implements GLFWWindowContentScaleCallbackI, AutoCloseable {
    public GLFWWindowContentScaleCallback set(long window) { return GLFW.glfwSetWindowContentScaleCallback(window, this); }
    public void free() {}
    @Override public void close() { free(); }
    public static GLFWWindowContentScaleCallback create(final GLFWWindowContentScaleCallbackI d) {
        return new GLFWWindowContentScaleCallback() {
            @Override public void invoke(long w, float xscale, float yscale) { d.invoke(w, xscale, yscale); }
        };
    }
}
