#!/bin/bash
# Trimmed static FFmpeg for the macOS agent: the VideoToolbox H.264/HEVC
# encoders (zero copy from ScreenCaptureKit's IOSurfaces) and the decoders
# the native client uses. No other codec, no external library.
#
#   scripts/packaging/build-ffmpeg-macos.sh <prefix> [arch]
#
# arch: x86_64 or arm64 (default: this machine's). Build the agent with
#   FFMPEG_DIR=<prefix> MACOSX_DEPLOYMENT_TARGET=13.0 cargo build -p agent
# lunaris-media links the Apple frameworks FFmpeg needs (src/lib.rs).
set -euo pipefail

PREFIX="${1:?usage: $0 <prefix> [x86_64|arm64]}"
ARCH="${2:-$(uname -m)}"
FFMPEG_VERSION=n8.1
# ScreenCaptureKit's system sound needs macOS 13.
MIN_MACOS=13.0
WORK="${TMPDIR:-/tmp}/lunaris-ffmpeg-macos-$ARCH"

mkdir -p "$WORK" "$PREFIX"
cd "$WORK"
[ -d ffmpeg ] || git clone -q --depth 1 --branch "$FFMPEG_VERSION" https://github.com/FFmpeg/FFmpeg.git ffmpeg
cd ffmpeg

FLAGS="-arch $ARCH -mmacosx-version-min=$MIN_MACOS"
# bash 3.2 (macOS) calls an empty array unbound under set -u: expanded with +.
cross=()
if [ "$ARCH" != "$(uname -m)" ]; then
  cross=(--enable-cross-compile --target-os=darwin --arch="$ARCH")
fi

echo "== FFmpeg $FFMPEG_VERSION for macOS $ARCH (min $MIN_MACOS)"
./configure --prefix="$PREFIX" --libdir="$PREFIX/lib" ${cross[@]+"${cross[@]}"} \
  --cc="clang $FLAGS" --extra-ldflags="$FLAGS" \
  --enable-static --disable-shared --enable-pic \
  --disable-programs --disable-doc --disable-debug --disable-autodetect --disable-everything \
  --disable-x86asm \
  --enable-pthreads --enable-videotoolbox --enable-audiotoolbox \
  --enable-encoder=h264_videotoolbox,hevc_videotoolbox \
  --enable-decoder=h264,hevc \
  --enable-hwaccel=h264_videotoolbox,hevc_videotoolbox \
  --enable-parser=h264,hevc \
  --enable-bsf=extract_extradata,dump_extradata,h264_metadata,hevc_metadata,h264_mp4toannexb,hevc_mp4toannexb \
  --enable-filter=scale,format,hwupload,hwdownload \
  --enable-swscale >/dev/null || { tail -n 40 ffbuild/config.log; exit 1; }
make -j"$(sysctl -n hw.ncpu)" >/dev/null
make install >/dev/null
echo "FFmpeg installed in $PREFIX"
