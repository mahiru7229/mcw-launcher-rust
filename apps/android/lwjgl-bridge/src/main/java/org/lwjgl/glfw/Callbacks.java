package org.lwjgl.glfw;

public final class Callbacks {
    private Callbacks() {}

    public static void glfwFreeCallbacks(long window) {
        GLFW.glfwSetKeyCallback(window, null);
        GLFW.glfwSetCharCallback(window, null);
        GLFW.glfwSetCharModsCallback(window, null);
        GLFW.glfwSetCursorPosCallback(window, null);
        GLFW.glfwSetMouseButtonCallback(window, null);
        GLFW.glfwSetScrollCallback(window, null);
        GLFW.glfwSetFramebufferSizeCallback(window, null);
        GLFW.glfwSetWindowSizeCallback(window, null);
        GLFW.glfwSetWindowPosCallback(window, null);
        GLFW.glfwSetWindowCloseCallback(window, null);
        GLFW.glfwSetWindowIconifyCallback(window, null);
        GLFW.glfwSetWindowMaximizeCallback(window, null);
        GLFW.glfwSetWindowContentScaleCallback(window, null);
        GLFW.glfwSetWindowRefreshCallback(window, null);
        GLFW.glfwSetWindowFocusCallback(window, null);
        GLFW.glfwSetCursorEnterCallback(window, null);
        GLFW.glfwSetDropCallback(window, null);
    }
}
