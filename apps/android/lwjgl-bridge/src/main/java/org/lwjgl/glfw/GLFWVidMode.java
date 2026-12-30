package org.lwjgl.glfw;

import java.nio.ByteBuffer;
import java.util.Arrays;
import java.util.Iterator;

public class GLFWVidMode {
    private final int width;
    private final int height;
    private final int redBits;
    private final int greenBits;
    private final int blueBits;
    private final int refreshRate;

    public GLFWVidMode(int width, int height, int redBits, int greenBits, int blueBits, int refreshRate) {
        this.width = width;
        this.height = height;
        this.redBits = redBits;
        this.greenBits = greenBits;
        this.blueBits = blueBits;
        this.refreshRate = refreshRate;
    }

    public int width() { return width; }
    public int height() { return height; }
    public int redBits() { return redBits; }
    public int greenBits() { return greenBits; }
    public int blueBits() { return blueBits; }
    public int refreshRate() { return refreshRate; }

    public ByteBuffer container() { return null; }

    public static class Buffer implements Iterable<GLFWVidMode>, AutoCloseable {
        private final GLFWVidMode[] modes;
        private int pos = 0;

        public Buffer(GLFWVidMode[] modes) {
            this.modes = modes == null ? new GLFWVidMode[0] : modes;
        }

        public int limit() { return modes.length; }
        public int remaining() { return Math.max(0, modes.length - pos); }
        public int position() { return pos; }

        public Buffer position(int newPosition) {
            if (newPosition < 0 || newPosition > modes.length) {
                throw new IllegalArgumentException("Invalid position: " + newPosition);
            }
            this.pos = newPosition;
            return this;
        }

        public GLFWVidMode get() {
            return modes[pos++];
        }

        public GLFWVidMode get(int index) {
            return modes[index];
        }

        public int width() { return modes[pos].width(); }
        public int height() { return modes[pos].height(); }
        public int redBits() { return modes[pos].redBits(); }
        public int greenBits() { return modes[pos].greenBits(); }
        public int blueBits() { return modes[pos].blueBits(); }
        public int refreshRate() { return modes[pos].refreshRate(); }

        @Override
        public Iterator<GLFWVidMode> iterator() {
            return Arrays.asList(modes).iterator();
        }

        public void free() {}

        @Override
        public void close() { free(); }
    }
}
