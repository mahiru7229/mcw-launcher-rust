package org.lwjgl.glfw;

public abstract class GLFWJoystickCallback implements GLFWJoystickCallbackI, AutoCloseable {
    public GLFWJoystickCallback set() { return GLFW.glfwSetJoystickCallback(this); }
    public void free() {}
    @Override public void close() { free(); }
    public static GLFWJoystickCallback create(final GLFWJoystickCallbackI d) {
        return new GLFWJoystickCallback() {
            @Override public void invoke(int jid, int event) { d.invoke(jid, event); }
        };
    }
}
