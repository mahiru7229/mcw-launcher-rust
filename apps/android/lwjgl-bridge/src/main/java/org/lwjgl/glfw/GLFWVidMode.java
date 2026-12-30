package org.lwjgl.glfw;

import java.nio.ByteBuffer;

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
}
