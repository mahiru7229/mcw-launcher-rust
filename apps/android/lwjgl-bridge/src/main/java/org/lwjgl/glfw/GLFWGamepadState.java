package org.lwjgl.glfw;

import org.lwjgl.system.MemoryStack;

import java.nio.ByteBuffer;
import java.nio.FloatBuffer;

public class GLFWGamepadState implements AutoCloseable {
    private final ByteBuffer buttons = ByteBuffer.allocateDirect(15);
    private final FloatBuffer axes = ByteBuffer.allocateDirect(6 * 4).asFloatBuffer();

    public static GLFWGamepadState malloc() { return new GLFWGamepadState(); }
    public static GLFWGamepadState malloc(MemoryStack stack) { return new GLFWGamepadState(); }
    public static GLFWGamepadState calloc() { return new GLFWGamepadState(); }
    public static GLFWGamepadState calloc(MemoryStack stack) { return new GLFWGamepadState(); }
    public static GLFWGamepadState create() { return new GLFWGamepadState(); }

    public ByteBuffer buttons() { return buttons; }
    public byte buttons(int index) { return buttons.get(index); }
    public FloatBuffer axes() { return axes; }
    public float axes(int index) { return axes.get(index); }

    public void free() {}

    @Override
    public void close() { free(); }
}
