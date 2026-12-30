package org.lwjgl.glfw;

public abstract class GLFWFramebufferSizeCallback implements GLFWFramebufferSizeCallbackI, AutoCloseable {
    public GLFWFramebufferSizeCallback set(long window) { return GLFW.glfwSetFramebufferSizeCallback(window, this); }
    public void free() {}
    @Override public void close() { free(); }
    public static GLFWFramebufferSizeCallback create(final GLFWFramebufferSizeCallbackI d) {
        return new GLFWFramebufferSizeCallback() {
            @Override public void invoke(long w, int width, int height) { d.invoke(w, width, height); }
        };
    }
}
