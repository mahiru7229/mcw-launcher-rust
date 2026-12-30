package org.lwjgl.glfw;

public abstract class GLFWWindowMaximizeCallback implements GLFWWindowMaximizeCallbackI, AutoCloseable {
    public GLFWWindowMaximizeCallback set(long window) { return GLFW.glfwSetWindowMaximizeCallback(window, this); }
    public void free() {}
    @Override public void close() { free(); }
    public static GLFWWindowMaximizeCallback create(final GLFWWindowMaximizeCallbackI d) {
        return new GLFWWindowMaximizeCallback() {
            @Override public void invoke(long w, boolean maximized) { d.invoke(w, maximized); }
        };
    }
}
