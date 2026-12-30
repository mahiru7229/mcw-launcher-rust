package org.lwjgl.glfw;

public abstract class GLFWCharModsCallback implements GLFWCharModsCallbackI, AutoCloseable {
    public GLFWCharModsCallback set(long window) { return GLFW.glfwSetCharModsCallback(window, this); }
    public void free() {}
    @Override public void close() { free(); }
    public static GLFWCharModsCallback create(final GLFWCharModsCallbackI d) {
        return new GLFWCharModsCallback() {
            @Override public void invoke(long w, int cp, int m) { d.invoke(w, cp, m); }
        };
    }
}
