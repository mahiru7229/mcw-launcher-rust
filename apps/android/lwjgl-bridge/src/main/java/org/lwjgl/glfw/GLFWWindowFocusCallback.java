package org.lwjgl.glfw;

public abstract class GLFWWindowFocusCallback implements GLFWWindowFocusCallbackI, AutoCloseable {
    public GLFWWindowFocusCallback set(long window) { return GLFW.glfwSetWindowFocusCallback(window, this); }
    public void free() {}
    @Override public void close() { free(); }
    public static GLFWWindowFocusCallback create(final GLFWWindowFocusCallbackI d) {
        return new GLFWWindowFocusCallback() {
            @Override public void invoke(long w, boolean focused) { d.invoke(w, focused); }
        };
    }
}
