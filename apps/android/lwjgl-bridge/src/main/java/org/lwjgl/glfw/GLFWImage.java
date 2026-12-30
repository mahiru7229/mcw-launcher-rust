package org.lwjgl.glfw;

import org.lwjgl.BufferUtils;
import org.lwjgl.system.Checks;
import org.lwjgl.system.MemoryStack;
import org.lwjgl.system.MemoryUtil;
import org.lwjgl.system.NativeResource;
import org.lwjgl.system.Struct;
import org.lwjgl.system.StructBuffer;

import java.nio.ByteBuffer;

public class GLFWImage extends Struct<GLFWImage> implements NativeResource {
    public static final int SIZEOF = 16;
    public static final int ALIGNOF = 8;

    public static final int WIDTH = 0;
    public static final int HEIGHT = 4;
    public static final int PIXELS = 8;

    protected GLFWImage(long address, ByteBuffer container) {
        super(address, container);
    }

    public GLFWImage(ByteBuffer container) {
        super(MemoryUtil.memAddress(container), __checkContainer(container, SIZEOF));
    }

    @Override
    protected GLFWImage create(long address, ByteBuffer container) {
        return new GLFWImage(address, container);
    }

    @Override
    public int sizeof() { return SIZEOF; }

    public static GLFWImage malloc() {
        return new GLFWImage(MemoryUtil.nmemAllocChecked(SIZEOF), null);
    }

    public static GLFWImage malloc(MemoryStack stack) {
        return new GLFWImage(stack.nmalloc(ALIGNOF, SIZEOF), null);
    }

    public static GLFWImage calloc() {
        return new GLFWImage(MemoryUtil.nmemCallocChecked(1, SIZEOF), null);
    }

    public static GLFWImage calloc(MemoryStack stack) {
        return new GLFWImage(stack.ncalloc(ALIGNOF, 1, SIZEOF), null);
    }

    public static GLFWImage create() {
        return new GLFWImage(BufferUtils.createByteBuffer(SIZEOF));
    }

    public static GLFWImage create(long address) {
        return new GLFWImage(address, null);
    }

    public static GLFWImage createSafe(long address) {
        return address == 0L ? null : new GLFWImage(address, null);
    }

    public static Buffer malloc(int capacity) {
        return new Buffer(MemoryUtil.nmemAllocChecked(__checkMalloc(capacity, SIZEOF)), capacity);
    }

    public static Buffer malloc(int capacity, MemoryStack stack) {
        return new Buffer(stack.nmalloc(ALIGNOF, capacity * SIZEOF), capacity);
    }

    public static Buffer calloc(int capacity) {
        return new Buffer(MemoryUtil.nmemCallocChecked(capacity, SIZEOF), capacity);
    }

    public static Buffer calloc(int capacity, MemoryStack stack) {
        return new Buffer(stack.ncalloc(ALIGNOF, capacity, SIZEOF), capacity);
    }

    public static Buffer create(int capacity) {
        return new Buffer(__create(capacity, SIZEOF));
    }

    public static Buffer create(long address, int capacity) {
        return new Buffer(address, capacity);
    }

    public static Buffer createSafe(long address, int capacity) {
        return address == 0L ? null : new Buffer(address, capacity);
    }

    @Deprecated public static GLFWImage mallocStack() { return malloc(MemoryStack.stackGet()); }
    @Deprecated public static GLFWImage callocStack() { return calloc(MemoryStack.stackGet()); }
    @Deprecated public static GLFWImage mallocStack(MemoryStack stack) { return malloc(stack); }
    @Deprecated public static GLFWImage callocStack(MemoryStack stack) { return calloc(stack); }
    @Deprecated public static Buffer mallocStack(int capacity) { return malloc(capacity, MemoryStack.stackGet()); }
    @Deprecated public static Buffer callocStack(int capacity) { return calloc(capacity, MemoryStack.stackGet()); }
    @Deprecated public static Buffer mallocStack(int capacity, MemoryStack stack) { return malloc(capacity, stack); }
    @Deprecated public static Buffer callocStack(int capacity, MemoryStack stack) { return calloc(capacity, stack); }

    public static int nwidth(long struct) { return MemoryUtil.memGetInt(struct + WIDTH); }
    public static int nheight(long struct) { return MemoryUtil.memGetInt(struct + HEIGHT); }
    public static ByteBuffer npixels(long struct, int capacity) {
        return MemoryUtil.memByteBufferSafe(MemoryUtil.memGetAddress(struct + PIXELS), capacity);
    }
    public static void nwidth(long struct, int value) { MemoryUtil.memPutInt(struct + WIDTH, value); }
    public static void nheight(long struct, int value) { MemoryUtil.memPutInt(struct + HEIGHT, value); }
    public static void npixels(long struct, ByteBuffer value) {
        MemoryUtil.memPutAddress(struct + PIXELS, MemoryUtil.memAddressSafe(value));
    }
    public static void validate(long struct) {
        Checks.check(MemoryUtil.memGetAddress(struct + PIXELS));
    }

    public GLFWImage set(GLFWImage src) {
        MemoryUtil.memCopy(src.address(), address(), SIZEOF);
        return this;
    }

    public GLFWImage width(int value) {
        MemoryUtil.memPutInt(address() + WIDTH, value);
        return this;
    }

    public GLFWImage height(int value) {
        MemoryUtil.memPutInt(address() + HEIGHT, value);
        return this;
    }

    public GLFWImage pixels(ByteBuffer value) {
        MemoryUtil.memPutAddress(address() + PIXELS, MemoryUtil.memAddressSafe(value));
        return this;
    }

    public GLFWImage set(int width, int height, ByteBuffer pixels) {
        width(width);
        height(height);
        pixels(pixels);
        return this;
    }

    public int width() { return MemoryUtil.memGetInt(address() + WIDTH); }
    public int height() { return MemoryUtil.memGetInt(address() + HEIGHT); }

    public ByteBuffer pixels() {
        return MemoryUtil.memByteBufferSafe(MemoryUtil.memGetAddress(address() + PIXELS), width() * height() * 4);
    }

    public ByteBuffer pixels(int capacity) {
        return MemoryUtil.memByteBufferSafe(MemoryUtil.memGetAddress(address() + PIXELS), capacity);
    }

    public static class Buffer extends StructBuffer<GLFWImage, Buffer> implements NativeResource {
        private static final GLFWImage ELEMENT_FACTORY = GLFWImage.create(-1L);

        public Buffer(ByteBuffer container) {
            super(container, container.remaining() / SIZEOF);
        }

        public Buffer(long address, int cap) {
            super(address, null, -1, 0, cap, cap);
        }

        Buffer(long address, ByteBuffer container, int mark, int pos, int lim, int cap) {
            super(address, container, mark, pos, lim, cap);
        }

        @Override
        protected Buffer self() { return this; }

        @Override
        protected GLFWImage getElementFactory() { return ELEMENT_FACTORY; }

        public int width() { return MemoryUtil.memGetInt(address() + WIDTH); }
        public int height() { return MemoryUtil.memGetInt(address() + HEIGHT); }

        public ByteBuffer pixels() {
            return MemoryUtil.memByteBufferSafe(MemoryUtil.memGetAddress(address() + PIXELS), width() * height() * 4);
        }

        public ByteBuffer pixels(int capacity) {
            return MemoryUtil.memByteBufferSafe(MemoryUtil.memGetAddress(address() + PIXELS), capacity);
        }

        public Buffer width(int value) {
            MemoryUtil.memPutInt(address() + WIDTH, value);
            return this;
        }

        public Buffer height(int value) {
            MemoryUtil.memPutInt(address() + HEIGHT, value);
            return this;
        }

        public Buffer pixels(ByteBuffer value) {
            MemoryUtil.memPutAddress(address() + PIXELS, MemoryUtil.memAddressSafe(value));
            return this;
        }
    }
}
