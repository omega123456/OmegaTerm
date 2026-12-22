#!/bin/bash
set -euo pipefail

source_folder="/root/source"
build_folder="/root/build"
output_folder="$1"
patch_file="$2"
msys_compiler_flags="-O2 -pipe -D__MSYS__"

configure_build() {
  (cd "$source_folder/winsup" && ./autogen.sh)
  mkdir -p "$build_folder"
  cd "$build_folder"
  CFLAGS="-O2 -pipe" CXXFLAGS="-O2 -pipe" "$source_folder/configure" \
    --target=x86_64-pc-cygwin --prefix=/usr --sysconfdir=/etc --disable-doc --disable-dumper --with-cross-bootstrap \
    --with-msys2-runtime-commit="$(git -C "$source_folder" rev-parse HEAD)"
}

build_library() {
  make -C "$build_folder" -j"$(nproc)" all-target-newlib
  make -C "$build_folder" -j"$(nproc)" all-target-winsup \
    CFLAGS_FOR_TARGET="$msys_compiler_flags" CXXFLAGS_FOR_TARGET="$msys_compiler_flags"
}

save_library() {
  local library
  library="$(find "$build_folder" -name 'new-msys-2.0.dll' | head -1)"
  x86_64-pc-cygwin-strip -g -o "$output_folder/$1" "$library"
}

configure_build
build_library
save_library msys-2.0-unpatched.dll
patch -d "$source_folder" -p1 < "$patch_file"
build_library
save_library msys-2.0.dll
