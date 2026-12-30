package org.lwjgl.glfw;

import org.lwjgl.PointerBuffer;

public final class GLFWVulkan {
    private GLFWVulkan() {}

    public static boolean glfwVulkanSupported() { return false; }
    public static PointerBuffer glfwGetRequiredInstanceExtensions() { return null; }
}
