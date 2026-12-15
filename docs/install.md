# Installing

- [With a coding agent](#with-a-coding-agent)
- [By hand](#by-hand)
- [Which build you get](#which-build-you-get)
- [Requirements for compiling](#requirements-for-compiling)
- [Updating](#updating)
- [Uninstalling](#uninstalling)

herdr-dictate runs on Linux with Herdr 0.9.0 or later. On macOS and Windows the install stops and says so.

## With a coding agent

Give the agent the skill's address, so it reads the steps rather than guessing them:

> Install herdr-dictate by following https://raw.githubusercontent.com/abhishekrana/herdr-dictate/main/skills/herdr-dictate/SKILL.md

It follows [`skills/herdr-dictate/SKILL.md`](../skills/herdr-dictate/SKILL.md): it installs the plugin, binds the keys, fetches
the model, and works through `doctor`'s report until the model runs on your GPU. It asks before it writes Herdr's
config or runs anything with `sudo`, and offers a [desktop key](usage.md#desktop-key) only if you want one.

To keep the skill around for later updates and fixes:

```sh
npx skills add abhishekrana/herdr-dictate --skill herdr-dictate -g
```

## By hand

```sh
herdr plugin install abhishekrana/herdr-dictate
herdr plugin pane open --plugin abhishekrana.dictate --entrypoint setup
```

Herdr plugins cannot register their own keys, so `setup` offers to add them to Herdr's `config.toml`: `prefix+v`
dictates, `prefix+shift+v` dictates and submits, `prefix+alt+v` turns live typing on or off. It backs the file up and
appends rather than rewriting, so comments survive. It then downloads the model, so the first dictation does not wait
for it, and ends with `doctor`'s report: the microphone, the model, and whether it runs on the GPU. Follow the `->` line
under anything that is not `ok`.

## Which build you get

The install downloads a prebuilt binary when one fits: the GPU build, for an x86-64 CPU from 2013 on (AVX2) with the
Vulkan loader installed. Otherwise it compiles, with GPU support when the Vulkan headers are there. Either way it says
which it did and why.

One Vulkan build serves AMD, Intel and NVIDIA GPUs, integrated ones included, and falls back to the CPU when there is
no GPU. The GPU is several times faster, so `doctor`'s `engine.device` line warns when you have one the model cannot
use, and names the fix: usually a Vulkan driver (`mesa-vulkan-drivers` for AMD and Intel, NVIDIA's own driver for
NVIDIA), then `herdr-dictate serve-stop`.

## Requirements for compiling

On Debian and Ubuntu, `scripts/install-deps.sh` installs everything the fastest build needs, Mesa's Vulkan driver
included on an AMD or Intel GPU.

| what                                     | Debian and Ubuntu package                                     | for                                  |
| ---------------------------------------- | ------------------------------------------------------------- | ------------------------------------ |
| Rust 1.88 or newer                       | [rustup](https://rustup.rs)                                   | everything                           |
| a C and C++ compiler, CMake, pkg-config  | `build-essential`, `cmake`, `pkg-config`                      | transcribe.cpp                       |
| ALSA headers                             | `libasound2-dev`                                              | the microphone                       |
| Vulkan headers and loader, `glslc`       | `libvulkan-dev`, `glslc`                                      | the GPU build                        |
| SPIRV-Headers                            | `spirv-headers`                                               | the GPU build                        |
| a Vulkan driver for the GPU              | `mesa-vulkan-drivers` for AMD and Intel; NVIDIA's own driver  | running on the GPU                   |
| OpenBLAS, optional                       | `libopenblas-dev`                                             | the CPU decoder; linked when present |

Without the GPU rows the build runs on the CPU only. OpenBLAS made no measurable difference to dictation-length clips,
on the GPU or the CPU, so the script leaves it out; install it yourself to try it.

## Updating

```sh
herdr plugin update abhishekrana.dictate
```

Needs Herdr 0.9.4 or later. A running model server keeps the old binary until it idles out; `herdr-dictate
serve-stop` ends it now, and the next dictation starts the new one.

## Uninstalling

```sh
herdr plugin uninstall abhishekrana.dictate
```

The key bindings stay in Herdr's `config.toml`, in the block headed `# Added by abhishekrana.dictate setup.`, and the
downloaded model stays in `~/.local/state/herdr/plugins/abhishekrana.dictate/models/`. A desktop key is undone with
`scripts/desktop-key.sh --remove` before uninstalling.
