package org.lwjgl.glfw;

public abstract class GLFWWindowPosCallback implements GLFWWindowPosCallbackI, AutoCloseable {
    public GLFWWindowPosCallback set(long window) { return GLFW.glfwSetWindowPosCallback(window, this); }
    public void free() {}
    @Override public void close() { free(); }
    public static GLFWWindowPosCallback create(final GLFWWindowPosCallbackI d) {
        return new GLFWWindowPosCallback() {
            @Override public void invoke(long w, int x, int y) { d.invoke(w, x, y); }
        };
    }
}
