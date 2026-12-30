package org.lwjgl.glfw;

public abstract class GLFWWindowIconifyCallback implements GLFWWindowIconifyCallbackI, AutoCloseable {
    public GLFWWindowIconifyCallback set(long window) { return GLFW.glfwSetWindowIconifyCallback(window, this); }
    public void free() {}
    @Override public void close() { free(); }
    public static GLFWWindowIconifyCallback create(final GLFWWindowIconifyCallbackI d) {
        return new GLFWWindowIconifyCallback() {
            @Override public void invoke(long w, boolean iconified) { d.invoke(w, iconified); }
        };
    }
}
