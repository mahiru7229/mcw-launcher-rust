package org.lwjgl.glfw;

import org.lwjgl.BufferUtils;
import org.lwjgl.system.MemoryUtil;
import org.lwjgl.system.Struct;
import org.lwjgl.system.StructBuffer;

import java.nio.ByteBuffer;

public class GLFWVidMode extends Struct<GLFWVidMode> {
    public static final int SIZEOF = 24;
    public static final int ALIGNOF = 4;

    public static final int WIDTH = 0;
    public static final int HEIGHT = 4;
    public static final int REDBITS = 8;
    public static final int GREENBITS = 12;
    public static final int BLUEBITS = 16;
    public static final int REFRESHRATE = 20;

    protected GLFWVidMode(long address, ByteBuffer container) {
        super(address, container);
    }

    public GLFWVidMode(ByteBuffer container) {
        super(MemoryUtil.memAddress(container), __checkContainer(container, SIZEOF));
    }

    @Override
    protected GLFWVidMode create(long address, ByteBuffer container) {
        return new GLFWVidMode(address, container);
    }

    @Override
    public int sizeof() { return SIZEOF; }

    public static GLFWVidMode create(long address) {
        return new GLFWVidMode(address, null);
    }

    public static GLFWVidMode createSafe(long address) {
        return address == 0L ? null : new GLFWVidMode(address, null);
    }

    public static Buffer create(long address, int capacity) {
        return new Buffer(address, capacity);
    }

    public static Buffer createSafe(long address, int capacity) {
        return address == 0L ? null : new Buffer(address, capacity);
    }

    public static int nwidth(long struct) { return MemoryUtil.memGetInt(struct + WIDTH); }
    public static int nheight(long struct) { return MemoryUtil.memGetInt(struct + HEIGHT); }
    public static int nredBits(long struct) { return MemoryUtil.memGetInt(struct + REDBITS); }
    public static int ngreenBits(long struct) { return MemoryUtil.memGetInt(struct + GREENBITS); }
    public static int nblueBits(long struct) { return MemoryUtil.memGetInt(struct + BLUEBITS); }
    public static int nrefreshRate(long struct) { return MemoryUtil.memGetInt(struct + REFRESHRATE); }

    public static GLFWVidMode of(int w, int h, int r, int g, int b, int hz) {
        ByteBuffer buf = BufferUtils.createByteBuffer(SIZEOF);
        write(MemoryUtil.memAddress(buf), w, h, r, g, b, hz);
        return new GLFWVidMode(buf);
    }

    public static Buffer ofSingle(int w, int h, int r, int g, int b, int hz) {
        ByteBuffer buf = BufferUtils.createByteBuffer(SIZEOF);
        write(MemoryUtil.memAddress(buf), w, h, r, g, b, hz);
        return new Buffer(buf);
    }

    private static void write(long addr, int w, int h, int r, int g, int b, int hz) {
        MemoryUtil.memPutInt(addr + WIDTH, w);
        MemoryUtil.memPutInt(addr + HEIGHT, h);
        MemoryUtil.memPutInt(addr + REDBITS, r);
        MemoryUtil.memPutInt(addr + GREENBITS, g);
        MemoryUtil.memPutInt(addr + BLUEBITS, b);
        MemoryUtil.memPutInt(addr + REFRESHRATE, hz);
    }

    public int width() { return MemoryUtil.memGetInt(address() + WIDTH); }
    public int height() { return MemoryUtil.memGetInt(address() + HEIGHT); }
    public int redBits() { return MemoryUtil.memGetInt(address() + REDBITS); }
    public int greenBits() { return MemoryUtil.memGetInt(address() + GREENBITS); }
    public int blueBits() { return MemoryUtil.memGetInt(address() + BLUEBITS); }
    public int refreshRate() { return MemoryUtil.memGetInt(address() + REFRESHRATE); }

    public static class Buffer extends StructBuffer<GLFWVidMode, Buffer> {
        private static final GLFWVidMode ELEMENT_FACTORY = GLFWVidMode.create(-1L);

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
        protected GLFWVidMode getElementFactory() { return ELEMENT_FACTORY; }

        public int width() { return MemoryUtil.memGetInt(address() + WIDTH); }
        public int height() { return MemoryUtil.memGetInt(address() + HEIGHT); }
        public int redBits() { return MemoryUtil.memGetInt(address() + REDBITS); }
        public int greenBits() { return MemoryUtil.memGetInt(address() + GREENBITS); }
        public int blueBits() { return MemoryUtil.memGetInt(address() + BLUEBITS); }
        public int refreshRate() { return MemoryUtil.memGetInt(address() + REFRESHRATE); }
    }
}
