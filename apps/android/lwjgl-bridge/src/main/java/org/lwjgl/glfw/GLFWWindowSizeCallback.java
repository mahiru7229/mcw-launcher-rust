package org.lwjgl.glfw;

public abstract class GLFWWindowSizeCallback implements GLFWWindowSizeCallbackI, AutoCloseable {
    public GLFWWindowSizeCallback set(long window) { return GLFW.glfwSetWindowSizeCallback(window, this); }
    public void free() {}
    @Override public void close() { free(); }
    public static GLFWWindowSizeCallback create(final GLFWWindowSizeCallbackI d) {
        return new GLFWWindowSizeCallback() {
            @Override public void invoke(long w, int width, int height) { d.invoke(w, width, height); }
        };
    }
}
