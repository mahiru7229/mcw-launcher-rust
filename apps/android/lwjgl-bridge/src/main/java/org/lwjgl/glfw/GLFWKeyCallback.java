package org.lwjgl.glfw;

public abstract class GLFWKeyCallback implements GLFWKeyCallbackI, AutoCloseable {
    public GLFWKeyCallback set(long window) { return GLFW.glfwSetKeyCallback(window, this); }
    public void free() {}
    @Override public void close() { free(); }
    public static GLFWKeyCallback create(final GLFWKeyCallbackI d) {
        return new GLFWKeyCallback() {
            @Override public void invoke(long w, int k, int s, int a, int m) { d.invoke(w, k, s, a, m); }
        };
    }
}
