cmake_minimum_required(VERSION 3.22.1)
project(mcw_gamehost C CXX)

add_library(mcw_gamehost SHARED mcw_gamehost.c)
set_target_properties(mcw_gamehost PROPERTIES LINKER_LANGUAGE CXX)

target_link_libraries(
    mcw_gamehost
    android
    log
    dl
    EGL
    GLESv3
)
