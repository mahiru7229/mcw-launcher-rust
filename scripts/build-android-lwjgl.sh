#!/usr/bin/env bash
set -euo pipefail

# Builds upstream open-source Android arm64-v8a native libraries for LWJGL 3 + OpenAL Soft
# into a separate cache directory so libmcw_android.so is never masked by cached artifacts.
#   - OpenAL Soft (LGPL-2.1, dynamically linked): kcat/openal-soft 1.24.2
#   - LWJGL 3 (BSD-3-Clause): PojavLauncherTeam/lwjgl3 wip/rebase_3.3.3

CACHE_DIR="${1:-.android-natives-cache/arm64-v8a}"
DEST_DIR="${2:-apps/android/app/src/main/jniLibs/arm64-v8a}"

mkdir -p "$CACHE_DIR" "$DEST_DIR"
CACHE_DIR="$(cd "$CACHE_DIR" && pwd)"
DEST_DIR="$(cd "$DEST_DIR" && pwd)"

if [[ -f "$CACHE_DIR/liblwjgl.so" && -f "$CACHE_DIR/libopenal.so" && -f "$CACHE_DIR/libjnidispatch.so" ]]; then
  echo "Reusing cached Android LWJGL3/OpenAL/JNA natives from $CACHE_DIR"
  cp -f "$CACHE_DIR"/*.so "$DEST_DIR/"
  exit 0
fi

# Prefer an NDK that still ships API 21 clang wrappers (upstream LWJGL3 defaults to API 21).
NDK_DIR=""
if [[ -n "${ANDROID_NDK_HOME:-}" && -x "${ANDROID_NDK_HOME}/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android21-clang" ]]; then
  NDK_DIR="${ANDROID_NDK_HOME}"
fi
if [[ -z "$NDK_DIR" ]]; then
  for candidate in $(ls -d /usr/local/lib/android/sdk/ndk/* 2>/dev/null | sort -V); do
    if [[ -x "$candidate/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android21-clang" ]]; then
      NDK_DIR="$candidate"
      break
    fi
  done
fi
if [[ -z "$NDK_DIR" ]]; then
  if [[ -n "${ANDROID_NDK_HOME:-}" && -d "${ANDROID_NDK_HOME}" ]]; then
    NDK_DIR="${ANDROID_NDK_HOME}"
  elif [[ -n "${ANDROID_NDK_LATEST_HOME:-}" && -d "${ANDROID_NDK_LATEST_HOME}" ]]; then
    NDK_DIR="${ANDROID_NDK_LATEST_HOME}"
  else
    NDK_DIR="$(ls -d /usr/local/lib/android/sdk/ndk/* 2>/dev/null | sort -V | tail -n1 || true)"
  fi
fi

if [[ -z "$NDK_DIR" || ! -d "$NDK_DIR" ]]; then
  echo "Error: could not locate Android NDK" >&2
  exit 1
fi

NDK_BIN="$NDK_DIR/toolchains/llvm/prebuilt/linux-x86_64/bin"
NDK_API=21
if [[ ! -x "$NDK_BIN/aarch64-linux-android21-clang" ]]; then
  lowest_api="$(ls -1 "$NDK_BIN"/aarch64-linux-android*-clang 2>/dev/null | sed -E 's/.*aarch64-linux-android([0-9]+)-clang$/\1/' | sort -n | head -n1 || true)"
  if [[ -n "$lowest_api" ]]; then
    NDK_API="$lowest_api"
  fi
fi

export ANDROID_NDK_HOME="$NDK_DIR"
export ANDROID_NDK="$NDK_DIR"

WORK_DIR="$(mktemp -d)"
trap 'rm -rf "$WORK_DIR"' EXIT

echo "Using Android NDK: $NDK_DIR (API $NDK_API)"
echo "1/2 Building OpenAL Soft 1.24.2 (arm64-v8a)..."
git clone --depth 1 --branch 1.24.2 https://github.com/kcat/openal-soft.git "$WORK_DIR/openal-soft"
cmake -S "$WORK_DIR/openal-soft" -B "$WORK_DIR/openal-build" -G Ninja \
  -DCMAKE_TOOLCHAIN_FILE="$NDK_DIR/build/cmake/android.toolchain.cmake" \
  -DANDROID_ABI=arm64-v8a \
  -DANDROID_PLATFORM=android-24 \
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
# Keep our OpenAL Soft 1.24.2 build (avoid GNU wget -nc exit 1 when destination exists),
# drop the unnecessary release JAR target, and align NDK API level if API 21 is absent.
sed -i '/libopenal\.so/d' ci_build_android.bash
sed -i 's/wget -nc /wget -q /g' ci_build_android.bash
sed -i 's/yes | ant /ant /g' ci_build_android.bash
sed -i 's/compile compile-native release/compile compile-native/g' ci_build_android.bash
sed -i '/find bin\/RELEASE/d' ci_build_android.bash
if [[ "$NDK_API" != "21" ]]; then
  sed -i "s/21-clang/${NDK_API}-clang/g" ci_build_android.bash
  sed -i "s/name=\"ndk.abi\" value=\"21\"/name=\"ndk.abi\" value=\"${NDK_API}\"/g" config/linux/build.xml
fi
export LWJGL_BUILD_ARCH=arm64
bash ci_build_android.bash </dev/null
cp -f bin/out/*.so "$CACHE_DIR/"
popd >/dev/null

echo "3/3 Downloading Android Bionic JNA 5.19.1 libjnidispatch.so (arm64-v8a)..."
wget -q -O "$CACHE_DIR/libjnidispatch.so" \
  "https://raw.githubusercontent.com/ZalithLauncher/ZalithLauncher2/main/ZalithLauncher/src/main/assets/runtimes/jna/5.19.1/natives/arm64-v8a/libjnidispatch.so"

test -f "$CACHE_DIR/liblwjgl.so"
test -f "$CACHE_DIR/libopenal.so"
test -f "$CACHE_DIR/libjnidispatch.so"
cp -f "$CACHE_DIR"/*.so "$DEST_DIR/"
ls -lh "$DEST_DIR"
