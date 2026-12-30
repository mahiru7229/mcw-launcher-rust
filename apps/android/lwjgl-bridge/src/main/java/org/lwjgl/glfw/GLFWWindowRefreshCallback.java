package org.lwjgl.glfw;

public abstract class GLFWWindowRefreshCallback implements GLFWWindowRefreshCallbackI, AutoCloseable {
    public GLFWWindowRefreshCallback set(long window) { return GLFW.glfwSetWindowRefreshCallback(window, this); }
    public void free() {}
    @Override public void close() { free(); }
    public static GLFWWindowRefreshCallback create(final GLFWWindowRefreshCallbackI d) {
        return new GLFWWindowRefreshCallback() {
            @Override public void invoke(long w) { d.invoke(w); }
        };
    }
}
