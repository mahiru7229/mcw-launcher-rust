package org.lwjgl.glfw;

public abstract class GLFWMonitorCallback implements GLFWMonitorCallbackI, AutoCloseable {
    public GLFWMonitorCallback set() { return GLFW.glfwSetMonitorCallback(this); }
    public void free() {}
    @Override public void close() { free(); }
    public static GLFWMonitorCallback create(final GLFWMonitorCallbackI d) {
        return new GLFWMonitorCallback() {
            @Override public void invoke(long m, int e) { d.invoke(m, e); }
        };
    }
}
