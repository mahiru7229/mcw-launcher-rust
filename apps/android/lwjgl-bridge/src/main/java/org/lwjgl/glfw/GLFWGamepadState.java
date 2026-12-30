package org.lwjgl.glfw;

import org.lwjgl.BufferUtils;
import org.lwjgl.system.MemoryStack;
import org.lwjgl.system.MemoryUtil;
import org.lwjgl.system.NativeResource;
import org.lwjgl.system.Struct;

import java.nio.ByteBuffer;
import java.nio.FloatBuffer;

public class GLFWGamepadState extends Struct<GLFWGamepadState> implements NativeResource {
    public static final int SIZEOF = 40;
    public static final int ALIGNOF = 4;

    public static final int BUTTONS = 0;
    public static final int AXES = 16;

    protected GLFWGamepadState(long address, ByteBuffer container) {
        super(address, container);
    }

    public GLFWGamepadState(ByteBuffer container) {
        super(MemoryUtil.memAddress(container), __checkContainer(container, SIZEOF));
    }

    @Override
    protected GLFWGamepadState create(long address, ByteBuffer container) {
        return new GLFWGamepadState(address, container);
    }

    @Override
    public int sizeof() { return SIZEOF; }

    public static GLFWGamepadState malloc() {
        return new GLFWGamepadState(MemoryUtil.nmemAllocChecked(SIZEOF), null);
    }

    public static GLFWGamepadState malloc(MemoryStack stack) {
        return new GLFWGamepadState(stack.nmalloc(ALIGNOF, SIZEOF), null);
    }

    public static GLFWGamepadState calloc() {
        return new GLFWGamepadState(MemoryUtil.nmemCallocChecked(1, SIZEOF), null);
    }

    public static GLFWGamepadState calloc(MemoryStack stack) {
        return new GLFWGamepadState(stack.ncalloc(ALIGNOF, 1, SIZEOF), null);
    }

    public static GLFWGamepadState create() {
        return new GLFWGamepadState(BufferUtils.createByteBuffer(SIZEOF));
    }

    public static GLFWGamepadState create(long address) {
        return new GLFWGamepadState(address, null);
    }

    public ByteBuffer buttons() { return MemoryUtil.memByteBuffer(address() + BUTTONS, 15); }
    public byte buttons(int index) { return MemoryUtil.memGetByte(address() + BUTTONS + index); }
    public FloatBuffer axes() { return MemoryUtil.memFloatBuffer(address() + AXES, 6); }
    public float axes(int index) { return MemoryUtil.memGetFloat(address() + AXES + (long) index * 4L); }
}
