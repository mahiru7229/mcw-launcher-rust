package org.lwjgl.glfw;

public abstract class GLFWErrorCallback implements GLFWErrorCallbackI, AutoCloseable {
    public GLFWErrorCallback set() { return GLFW.glfwSetErrorCallback(this); }
    public void free() {}
    @Override public void close() { free(); }

    public static GLFWErrorCallback create(final GLFWErrorCallbackI delegate) {
        return new GLFWErrorCallback() {
            @Override public void invoke(int error, long description) {
                delegate.invoke(error, description);
            }
        };
    }

    public static GLFWErrorCallback createPrint() {
        return createPrint(System.err);
    }

    public static GLFWErrorCallback createPrint(final java.io.PrintStream stream) {
        return new GLFWErrorCallback() {
            @Override public void invoke(int error, long description) {
                stream.println("[GLFW Error 0x" + Integer.toHexString(error) + "] " + getDescription(description));
            }
        };
    }

    public static String getDescription(long description) {
        return GLFW.getErrorDescription(description);
    }
}
