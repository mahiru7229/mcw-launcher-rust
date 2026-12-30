cmake_minimum_required(VERSION 3.22.1)
project(mcw_gamehost C)

add_library(mcw_gamehost SHARED mcw_gamehost.c)

target_link_libraries(
    mcw_gamehost
    android
    log
    dl
    EGL
    GLESv3
)
