#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
: "${NDK_HOME:?Set NDK_HOME to the Android NDK installation}"
export ANDROID_NDK_ROOT="$NDK_HOME"
export CMAKE_SYSTEM_VERSION=24
export CMAKE_ANDROID_STL_TYPE=c++_shared
export WHISPER_DONT_GENERATE_BINDINGS=1

exec npm run tauri android build -- "$@"
