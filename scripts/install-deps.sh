#!/bin/sh
# Everything the fastest build needs on Debian and Ubuntu: the build tools, and
# on a machine with an AMD or Intel GPU, Mesa's Vulkan driver, without which the
# model runs on the CPU. NVIDIA's driver brings its own Vulkan support and is
# left to the user, since which driver fits depends on the card.
#
# libopenblas-dev is optional: a source build links it when present, and on
# dictation-length clips it made no measurable difference.
set -eu

SUDO=sudo
[ "$(id -u)" -eq 0 ] && SUDO=

# PCI vendor ids of the display devices the kernel sees. A container sees the
# host's, so a build image sets SKIP_GPU_DRIVER=1 to stay the same everywhere.
vendors=
[ "${SKIP_GPU_DRIVER:-}" = 1 ] || vendors=$(cat /sys/class/drm/*/device/vendor 2>/dev/null | sort -u || true)
gpu_driver=
case "$vendors" in
*0x1002* | *0x8086*) gpu_driver=mesa-vulkan-drivers ;;
esac
case "$vendors" in
*0x10de*) echo "NVIDIA GPU: its Vulkan support comes with the NVIDIA driver, which this script does not install" ;;
esac

# A mirror that drops a download now and then is common; retrying beats failing the install.
$SUDO apt-get -o Acquire::Retries=3 update
# shellcheck disable=SC2086 # an empty $gpu_driver must vanish, not become ''
$SUDO apt-get -o Acquire::Retries=3 install -y --no-install-recommends \
    build-essential \
    cmake \
    glslc \
    libasound2-dev \
    libvulkan-dev \
    pkg-config \
    spirv-headers \
    $gpu_driver
