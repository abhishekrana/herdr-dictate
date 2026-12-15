#!/bin/sh
# Install the binary: fetch the release build for this version, or compile it.
#
# Run by herdr-plugin.toml's [[build]]. A fetch saves a C++ build and the
# toolchain it needs, and carries GPU support the source build would not have.
# A download that is missing, does not verify or does not run here falls through
# to cargo, which always works.
#
# The release build is the one for Cargo.toml's version, so an install from a
# commit after that release runs the release's binary with the newer scripts.
set -eu

version=$(grep -m1 '^version = ' Cargo.toml | cut -d'"' -f2)
target=$(uname -m)-$(uname -s)
out=target/release/herdr-dictate

# Build with the GPU backend when this machine can, since that is roughly eight
# times faster; otherwise plain, which builds anywhere.
# $1 says why the release build was passed over.
build() {
    echo "building from source: $1"
    if pkg-config --exists vulkan SPIRV-Headers 2>/dev/null && command -v glslc >/dev/null 2>&1; then
        echo "with the GPU backend (Vulkan)"
        exec cargo build --release --locked --features vulkan
    fi
    echo "for the CPU only: the Vulkan headers, SPIRV-Headers or glslc are missing." \
        "scripts/install-deps.sh installs them on Debian and Ubuntu; then reinstall for the GPU build."
    exec cargo build --release --locked
}

[ "$target" = "x86_64-Linux" ] || build "no release build for $target"

name="herdr-dictate-$version-x86_64-unknown-linux-gnu"
base="https://github.com/abhishekrana/herdr-dictate/releases/download/v$version"

command -v curl >/dev/null 2>&1 || build "curl is missing"
command -v sha256sum >/dev/null 2>&1 || build "sha256sum is missing"

# The release build links libvulkan; without it the binary would not start,
# while a source build runs anywhere.
# ldconfig lives in /sbin, which Debian leaves off an ordinary user's PATH.
{ ldconfig -p || /sbin/ldconfig -p; } 2>/dev/null | grep -q 'libvulkan\.so\.1' ||
    build "the Vulkan loader, libvulkan.so.1, is missing"

# The release build's CPU code assumes x86-64-v3, which release.yml pins; an
# older CPU would stop on an illegal instruction, so it compiles for itself.
for flag in avx2 fma f16c bmi2; do
    grep -qw "$flag" /proc/cpuinfo 2>/dev/null || build "this CPU lacks $flag, which the release build needs"
done

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# Timeouts keep a stalled network from hanging the install; the archive is tens
# of megabytes.
curl -fsSL --connect-timeout 10 --max-time 600 "$base/$name.tar.gz" -o "$tmp/archive.tar.gz" 2>/dev/null || build "no release build of v$version to download"
curl -fsSL --connect-timeout 10 --max-time 60 "$base/$name.tar.gz.sha256" -o "$tmp/archive.sha256" 2>/dev/null || build "no checksum for v$version"

# The published checksum names the file; check against what was downloaded.
expected=$(cut -d' ' -f1 <"$tmp/archive.sha256")
actual=$(sha256sum "$tmp/archive.tar.gz" | cut -d' ' -f1)
if [ "$expected" != "$actual" ]; then
    echo "checksum mismatch for $name.tar.gz: expected $expected, got $actual" >&2
    build "the download did not match its checksum"
fi

tar -xzf "$tmp/archive.tar.gz" -C "$tmp" "$name/herdr-dictate" || build "the download would not unpack"
mkdir -p "$(dirname "$out")"
cp "$tmp/$name/herdr-dictate" "$out"
chmod +x "$out"

# The release is built against the build machine's glibc; an older system
# cannot start it, and a binary that does not start is worse than a compile.
if ! "$out" --version >/dev/null 2>&1; then
    rm -f "$out"
    build "the release build does not run on this system"
fi
echo "installed the v$version release build, with the GPU backend (Vulkan)"
