plugins {
    id("java-library")
}

java {
    sourceCompatibility = JavaVersion.VERSION_1_8
    targetCompatibility = JavaVersion.VERSION_1_8
}

dependencies {
    compileOnly("org.lwjgl:lwjgl:3.3.3")
}

tasks.named<Jar>("jar") {
    archiveFileName.set("mcw-lwjgl-glfw.jar")
}
