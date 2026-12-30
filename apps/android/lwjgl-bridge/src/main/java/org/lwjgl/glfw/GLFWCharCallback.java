package org.lwjgl.glfw;

public abstract class GLFWCharCallback implements GLFWCharCallbackI, AutoCloseable {
    public GLFWCharCallback set(long window) { return GLFW.glfwSetCharCallback(window, this); }
    public void free() {}
    @Override public void close() { free(); }
    public static GLFWCharCallback create(final GLFWCharCallbackI d) {
        return new GLFWCharCallback() {
            @Override public void invoke(long w, int cp) { d.invoke(w, cp); }
        };
    }
}
