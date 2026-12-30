#!/usr/bin/env bash
set -euo pipefail

# Builds upstream open-source Android arm64-v8a native libraries for LWJGL 3 + OpenAL Soft
# into a separate cache directory so libmcw_android.so is never masked by cached artifacts.
#   - OpenAL Soft (LGPL-2.1, dynamically linked): kcat/openal-soft 1.24.2
#   - LWJGL 3 (BSD-3-Clause): PojavLauncherTeam/lwjgl3 wip/rebase_3.3.3

CACHE_DIR="${1:-.android-natives-cache/arm64-v8a}"
DEST_DIR="${2:-apps/android/app/src/main/jniLibs/arm64-v8a}"

mkdir -p "$CACHE_DIR" "$DEST_DIR"

if [[ -f "$CACHE_DIR/liblwjgl.so" && -f "$CACHE_DIR/libopenal.so" ]]; then
  echo "Reusing cached Android LWJGL3/OpenAL natives from $CACHE_DIR"
  cp -f "$CACHE_DIR"/*.so "$DEST_DIR/"
  exit 0
fi

NDK_DIR="${ANDROID_NDK_LATEST_HOME:-${ANDROID_NDK_HOME:-}}"
if [[ -z "$NDK_DIR" ]]; then
  NDK_DIR="$(ls -d /usr/local/lib/android/sdk/ndk/* | sort -V | tail -n1)"
fi
export ANDROID_NDK_HOME="$NDK_DIR"
export ANDROID_NDK="$NDK_DIR"

WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT

echo "Using Android NDK: $NDK_DIR"
echo "1/2 Building OpenAL Soft 1.24.2 (arm64-v8a)..."
git clone --depth 1 --branch 1.24.2 https://github.com/kcat/openal-soft.git "$WORK_DIR/openal-soft"
cmake -S "$WORK_DIR/openal-soft" -B "$WORK_DIR/openal-build" -G Ninja \
  -DCMAKE_TOOLCHAIN_FILE="$NDK_DIR/build/cmake/android.toolchain.cmake" \
  -DANDROID_ABI=arm64-v8a \
  -DANDROID_PLATFORM=android-26 \
  -DCMAKE_BUILD_TYPE=Release \
  -DLIBTYPE=SHARED \
  -DALSOFT_UTILS=OFF \
  -DALSOFT_EXAMPLES=OFF \
  -DALSOFT_TESTS=OFF \
  -DALSOFT_BACKEND_OPENSL=ON \
  -DALSOFT_BACKEND_OBOE=OFF \
  -DALSOFT_BACKEND_SDL2=OFF
cmake --build "$WORK_DIR/openal-build" -j"$(nproc)"
cp -f "$WORK_DIR/openal-build/libopenal.so" "$CACHE_DIR/libopenal.so"

echo "2/2 Building LWJGL 3.3.3 Android arm64 natives..."
git clone --depth 1 --branch wip/rebase_3.3.3 https://github.com/PojavLauncherTeam/lwjgl3.git "$WORK_DIR/lwjgl3"
LWJGL_NATIVE="$WORK_DIR/lwjgl3/bin/libs/native/linux/arm64/org/lwjgl"
mkdir -p "$LWJGL_NATIVE/openal"
cp -f "$CACHE_DIR/libopenal.so" "$LWJGL_NATIVE/openal/libopenal.so"

pushd "$WORK_DIR/lwjgl3" >/dev/null
export LWJGL_BUILD_ARCH=arm64
bash ci_build_android.bash
cp -f bin/out/*.so "$OLDPWD/$CACHE_DIR/"
popd >/dev/null

cp -f "$CACHE_DIR"/*.so "$DEST_DIR/"
ls -lh "$DEST_DIR"
