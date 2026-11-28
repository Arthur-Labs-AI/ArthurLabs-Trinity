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

# Whisper and llama.cpp use different versions of ggml in the Mac App Store
# executable. Keep Whisper's ggml private in a single relocatable object.
if(PROJECT_IS_TOP_LEVEL AND PROJECT_NAME STREQUAL "whisper.cpp"
   AND CMAKE_SYSTEM_NAME STREQUAL "Darwin")
    set(GGML_NATIVE OFF CACHE BOOL "" FORCE)
    function(arthur_isolate_whisper)
        if(TARGET arthur_whisper_archive)
            return()
        endif()
        set(directory "${CMAKE_BINARY_DIR}/arthur-whisper")
        file(MAKE_DIRECTORY "${directory}")
        set(exports "${directory}/exports.txt")
        file(WRITE "${exports}" "_whisper_*\n")

        set(archives "")
        set(dependencies "")
        foreach(name whisper ggml ggml-base ggml-cpu ggml-blas)
            if(TARGET ${name})
                # Avoid the raw names searched by whisper-rs-sys after CMake.
                set_target_properties(${name} PROPERTIES OUTPUT_NAME "arthur-raw-${name}")
                list(APPEND archives "-force_load" "$<TARGET_FILE:${name}>")
                list(APPEND dependencies ${name})
            endif()
        endforeach()

        set(output "${directory}/libwhisper.a")
        set(object "${directory}/whisper.o")
        set(placeholders "")
        foreach(name ggml ggml-base ggml-cpu ggml-blas)
            list(APPEND placeholders "${directory}/lib${name}.a")
            file(WRITE "${directory}/lib${name}.a" "!<arch>\n")
        endforeach()
        add_custom_command(OUTPUT "${output}"
            COMMAND "${CMAKE_LINKER}" -r -arch "${CMAKE_OSX_ARCHITECTURES}"
                -platform_version macos "${CMAKE_OSX_DEPLOYMENT_TARGET}" "${CMAKE_OSX_DEPLOYMENT_TARGET}"
                -exported_symbols_list "${exports}" -o "${object}" ${archives}
            COMMAND "${CMAKE_AR}" crs "${output}" "${object}"
            DEPENDS ${dependencies} "${exports}"
            VERBATIM)
        add_custom_target(arthur_whisper_archive ALL DEPENDS "${output}")
        install(FILES "${output}" ${placeholders} DESTINATION lib)
    endfunction()
    cmake_language(DEFER CALL arthur_isolate_whisper)
endif()
