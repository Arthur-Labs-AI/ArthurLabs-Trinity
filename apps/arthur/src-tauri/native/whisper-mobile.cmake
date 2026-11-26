if(PROJECT_IS_TOP_LEVEL AND PROJECT_NAME STREQUAL "whisper.cpp"
   AND CMAKE_SYSTEM_NAME MATCHES "^(Android|iOS)$")
    # Use the CPU backend on mobile, including older iOS devices.
    set(GGML_BLAS OFF CACHE BOOL "" FORCE)
    set(GGML_ACCELERATE OFF CACHE BOOL "" FORCE)

    # whisper-rs-sys 0.15.0 requests ggml-blas based on the build host.
    if(CMAKE_HOST_SYSTEM_NAME STREQUAL "Darwin")
        file(WRITE "${CMAKE_BINARY_DIR}/libggml-blas.a" "!<arch>\n")
    endif()
endif()
