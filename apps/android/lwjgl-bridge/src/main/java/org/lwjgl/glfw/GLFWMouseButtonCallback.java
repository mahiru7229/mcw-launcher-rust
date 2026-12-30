package org.lwjgl.glfw;

public abstract class GLFWMouseButtonCallback implements GLFWMouseButtonCallbackI, AutoCloseable {
    public GLFWMouseButtonCallback set(long window) { return GLFW.glfwSetMouseButtonCallback(window, this); }
    public void free() {}
    @Override public void close() { free(); }
    public static GLFWMouseButtonCallback create(final GLFWMouseButtonCallbackI d) {
        return new GLFWMouseButtonCallback() {
            @Override public void invoke(long w, int b, int a, int m) { d.invoke(w, b, a, m); }
        };
    }
}
