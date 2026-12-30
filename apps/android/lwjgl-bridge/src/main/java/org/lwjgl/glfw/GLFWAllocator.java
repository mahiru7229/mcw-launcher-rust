package org.lwjgl.glfw;

import org.lwjgl.BufferUtils;
import org.lwjgl.system.MemoryStack;
import org.lwjgl.system.MemoryUtil;
import org.lwjgl.system.NativeResource;
import org.lwjgl.system.Struct;

import java.nio.ByteBuffer;

public class GLFWAllocator extends Struct<GLFWAllocator> implements NativeResource {
    public static final int SIZEOF = 32;
    public static final int ALIGNOF = 8;

    protected GLFWAllocator(long address, ByteBuffer container) {
        super(address, container);
    }

    public GLFWAllocator(ByteBuffer container) {
        super(MemoryUtil.memAddress(container), __checkContainer(container, SIZEOF));
    }

    @Override
    protected GLFWAllocator create(long address, ByteBuffer container) {
        return new GLFWAllocator(address, container);
    }

    @Override
    public int sizeof() { return SIZEOF; }

    public static GLFWAllocator malloc() {
        return new GLFWAllocator(MemoryUtil.nmemAllocChecked(SIZEOF), null);
    }

    public static GLFWAllocator malloc(MemoryStack stack) {
        return new GLFWAllocator(stack.nmalloc(ALIGNOF, SIZEOF), null);
    }

    public static GLFWAllocator calloc() {
        return new GLFWAllocator(MemoryUtil.nmemCallocChecked(1, SIZEOF), null);
    }

    public static GLFWAllocator calloc(MemoryStack stack) {
        return new GLFWAllocator(stack.ncalloc(ALIGNOF, 1, SIZEOF), null);
    }

    public static GLFWAllocator create() {
        return new GLFWAllocator(BufferUtils.createByteBuffer(SIZEOF));
    }

    public static GLFWAllocator create(long address) {
        return new GLFWAllocator(address, null);
    }

    public static GLFWAllocator createSafe(long address) {
        return address == 0L ? null : new GLFWAllocator(address, null);
    }
}
