package org.lwjgl.glfw;

import org.lwjgl.system.MemoryStack;

import java.nio.ByteBuffer;

public class GLFWImage implements AutoCloseable {
    private int width;
    private int height;
    private ByteBuffer pixels;

    public static GLFWImage malloc() { return new GLFWImage(); }
    public static GLFWImage malloc(MemoryStack stack) { return new GLFWImage(); }
    public static GLFWImage calloc() { return new GLFWImage(); }
    public static GLFWImage calloc(MemoryStack stack) { return new GLFWImage(); }
    public static GLFWImage create() { return new GLFWImage(); }

    public static Buffer malloc(int capacity) { return new Buffer(capacity); }
    public static Buffer malloc(int capacity, MemoryStack stack) { return new Buffer(capacity); }
    public static Buffer calloc(int capacity) { return new Buffer(capacity); }
    public static Buffer calloc(int capacity, MemoryStack stack) { return new Buffer(capacity); }
    public static Buffer create(int capacity) { return new Buffer(capacity); }

    public GLFWImage width(int value) { this.width = value; return this; }
    public GLFWImage height(int value) { this.height = value; return this; }
    public GLFWImage pixels(ByteBuffer value) { this.pixels = value; return this; }
    public GLFWImage set(int width, int height, ByteBuffer pixels) {
        this.width = width;
        this.height = height;
        this.pixels = pixels;
        return this;
    }

    public int width() { return width; }
    public int height() { return height; }
    public ByteBuffer pixels() { return pixels; }

    public void free() {}

    @Override
    public void close() { free(); }

    public static class Buffer implements AutoCloseable {
        private final GLFWImage[] items;
        private int pos = 0;

        public Buffer(int capacity) {
            this.items = new GLFWImage[Math.max(0, capacity)];
            for (int i = 0; i < this.items.length; i++) {
                this.items[i] = new GLFWImage();
            }
        }

        public int position() { return pos; }
        public int limit() { return items.length; }
        public int remaining() { return Math.max(0, items.length - pos); }

        public Buffer position(int newPosition) {
            if (newPosition < 0 || newPosition > items.length) {
                throw new IllegalArgumentException("Invalid position: " + newPosition);
            }
            this.pos = newPosition;
            return this;
        }

        public Buffer width(int value) { items[pos].width(value); return this; }
        public Buffer height(int value) { items[pos].height(value); return this; }
        public Buffer pixels(ByteBuffer value) { items[pos].pixels(value); return this; }

        public int width() { return items[pos].width(); }
        public int height() { return items[pos].height(); }
        public ByteBuffer pixels() { return items[pos].pixels(); }

        public GLFWImage get() { return items[pos++]; }
        public GLFWImage get(int index) { return items[index]; }

        public void free() {}

        @Override
        public void close() { free(); }
    }
}
