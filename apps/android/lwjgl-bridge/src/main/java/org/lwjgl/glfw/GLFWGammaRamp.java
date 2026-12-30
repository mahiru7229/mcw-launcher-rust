package org.lwjgl.glfw;

import org.lwjgl.BufferUtils;
import org.lwjgl.system.MemoryStack;
import org.lwjgl.system.MemoryUtil;
import org.lwjgl.system.NativeResource;
import org.lwjgl.system.Struct;

import java.nio.ByteBuffer;
import java.nio.ShortBuffer;

public class GLFWGammaRamp extends Struct<GLFWGammaRamp> implements NativeResource {
    public static final int SIZEOF = 32;
    public static final int ALIGNOF = 8;

    public static final int RED = 0;
    public static final int GREEN = 8;
    public static final int BLUE = 16;
    public static final int SIZE = 24;

    protected GLFWGammaRamp(long address, ByteBuffer container) {
        super(address, container);
    }

    public GLFWGammaRamp(ByteBuffer container) {
        super(MemoryUtil.memAddress(container), __checkContainer(container, SIZEOF));
    }

    @Override
    protected GLFWGammaRamp create(long address, ByteBuffer container) {
        return new GLFWGammaRamp(address, container);
    }

    @Override
    public int sizeof() { return SIZEOF; }

    public static GLFWGammaRamp malloc() {
        return new GLFWGammaRamp(MemoryUtil.nmemAllocChecked(SIZEOF), null);
    }

    public static GLFWGammaRamp malloc(MemoryStack stack) {
        return new GLFWGammaRamp(stack.nmalloc(ALIGNOF, SIZEOF), null);
    }

    public static GLFWGammaRamp calloc() {
        return new GLFWGammaRamp(MemoryUtil.nmemCallocChecked(1, SIZEOF), null);
    }

    public static GLFWGammaRamp calloc(MemoryStack stack) {
        return new GLFWGammaRamp(stack.ncalloc(ALIGNOF, 1, SIZEOF), null);
    }

    public static GLFWGammaRamp create() {
        return new GLFWGammaRamp(BufferUtils.createByteBuffer(SIZEOF));
    }

    public static GLFWGammaRamp create(long address) {
        return new GLFWGammaRamp(address, null);
    }

    public static GLFWGammaRamp createSafe(long address) {
        return address == 0L ? null : new GLFWGammaRamp(address, null);
    }

    public int size() { return MemoryUtil.memGetInt(address() + SIZE); }
    public GLFWGammaRamp size(int value) {
        MemoryUtil.memPutInt(address() + SIZE, value);
        return this;
    }

    public ShortBuffer red() { return MemoryUtil.memShortBufferSafe(MemoryUtil.memGetAddress(address() + RED), size()); }
    public ShortBuffer green() { return MemoryUtil.memShortBufferSafe(MemoryUtil.memGetAddress(address() + GREEN), size()); }
    public ShortBuffer blue() { return MemoryUtil.memShortBufferSafe(MemoryUtil.memGetAddress(address() + BLUE), size()); }
}
