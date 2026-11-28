#!/usr/bin/env bash
set -euo pipefail

VERSION=${1:?protobuf version, e.g. 36.2}
ROOT=${LAIKA_DEPS_ROOT:-$HOME/.cache/laika-deps}
PREFIX=$ROOT/protobuf-$VERSION
SRC=$ROOT/src/protobuf-$VERSION
BUILD=$ROOT/build/protobuf-$VERSION
JOBS=${MINITEST_JOBS:-4}

[[ -f "$PREFIX/.laika-deps-ok" ]] && exit 0

# a prebuilt prefix from github.com/petrasvestartas/laika_deps when it has one for this platform
case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) PLATFORM=linux-x64 ;;
    Darwin-arm64) PLATFORM=macos-arm64 ;;
    Darwin-x86_64) PLATFORM=macos-x64 ;;
    MINGW*-x86_64 | MSYS*-x86_64 | CYGWIN*-x86_64) PLATFORM=windows-x64 ;;
    *) PLATFORM= ;;
esac
mkdir -p "$ROOT"
ARCHIVE=$ROOT/protobuf-$VERSION-$PLATFORM.tar.gz
if [[ -n $PLATFORM ]] && curl -fsSL -o "$ARCHIVE" "https://github.com/petrasvestartas/laika_deps/releases/download/protobuf-$VERSION/protobuf-$VERSION-$PLATFORM.tar.gz"; then
    rm -rf "$PREFIX" && mkdir -p "$PREFIX" && tar -xzf "$ARCHIVE" -C "$PREFIX" && rm -f "$ARCHIVE"
    [[ -f "$PREFIX/.laika-deps-ok" ]] && exit 0
fi

# a clone without its marker was interrupted: start it again
clone() {
    [[ -f "$3/.laika-deps-clone-ok" ]] && return 0
    rm -rf "$3"
    git clone -q --depth 1 --branch "$2" "$1" "$3"
    touch "$3/.laika-deps-clone-ok"
}

clone https://github.com/protocolbuffers/protobuf.git "v$VERSION" "$SRC"
ABSL_VERSION=$(sed -n 's/^set(abseil-cpp-version "\(.*\)")/\1/p' "$SRC/cmake/dependencies.cmake")
ABSL=$ROOT/src/abseil-cpp-$ABSL_VERSION
clone https://github.com/abseil/abseil-cpp.git "$ABSL_VERSION" "$ABSL"

LAUNCHER=()
command -v sccache >/dev/null && LAUNCHER=(-DCMAKE_C_COMPILER_LAUNCHER=sccache -DCMAKE_CXX_COMPILER_LAUNCHER=sccache)
GENERATOR=()
command -v ninja >/dev/null && GENERATOR=(-G Ninja)

# Same switches as laika_cpp/CMakeLists.txt, plus protoc/libprotoc and PIC so one prefix serves the kernel, regen and Python bindings.
cmake -S "$SRC" -B "$BUILD" "${GENERATOR[@]}" "${LAUNCHER[@]}" \
    -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_INSTALL_PREFIX="$PREFIX" \
    -DCMAKE_INSTALL_LIBDIR=lib \
    -DCMAKE_CXX_STANDARD=23 \
    -DCMAKE_POSITION_INDEPENDENT_CODE=ON \
    -DABSL_PROPAGATE_CXX_STD=ON \
    -Dprotobuf_BUILD_TESTS=OFF \
    -Dprotobuf_BUILD_EXAMPLES=OFF \
    -Dprotobuf_WITH_ZLIB=OFF \
    -Dprotobuf_BUILD_SHARED_LIBS=OFF \
    -Dprotobuf_BUILD_PROTOC_BINARIES=ON \
    -Dprotobuf_BUILD_LIBPROTOC=ON \
    -Dprotobuf_INSTALL=ON \
    -Dprotobuf_FORCE_FETCH_DEPENDENCIES=ON \
    -DFETCHCONTENT_SOURCE_DIR_ABSL="$ABSL"
cmake --build "$BUILD" --parallel "$JOBS"
cmake --install "$BUILD"
touch "$PREFIX/.laika-deps-ok"

# description: download protobuf <version> with abseil from laika_deps, else build it once, and install it where laika_cpp/CMakeLists.txt looks first.
#
# directory: cd ~/code/code_cpp/wood_research/laika
# run: timeout 10m systemd-run --user --scope -p MemoryMax=6G bash/deps_protobuf.sh 36.2
# result: ~/.cache/laika-deps/protobuf-36.2, found by laika_cpp on its own (elsewhere via LAIKA_DEPS_ROOT, then pass LAIKA_DEPS_PREFIX); rm -rf it to rebuild.
