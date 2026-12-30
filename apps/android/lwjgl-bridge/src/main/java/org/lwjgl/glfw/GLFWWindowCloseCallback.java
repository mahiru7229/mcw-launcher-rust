package org.lwjgl.glfw;

public abstract class GLFWWindowCloseCallback implements GLFWWindowCloseCallbackI, AutoCloseable {
    public GLFWWindowCloseCallback set(long window) { return GLFW.glfwSetWindowCloseCallback(window, this); }
    public void free() {}
    @Override public void close() { free(); }
    public static GLFWWindowCloseCallback create(final GLFWWindowCloseCallbackI d) {
        return new GLFWWindowCloseCallback() {
            @Override public void invoke(long w) { d.invoke(w); }
        };
    }
}
