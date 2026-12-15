# Installing

- [With a coding agent](#with-a-coding-agent)
- [By hand](#by-hand)
- [Which build you get](#which-build-you-get)
- [Requirements for compiling](#requirements-for-compiling)
- [The plugin's own commands](#the-plugins-own-commands)
- [Updating](#updating)
- [Uninstalling](#uninstalling)

herdr-dictate runs on Linux with Herdr 0.9.0 or later. On macOS and Windows the install stops and says so.

## With a coding agent

Give the agent the skill's address, so it reads the steps rather than guessing them:

> Install herdr-dictate by following https://raw.githubusercontent.com/abhishekrana/herdr-dictate/main/skills/herdr-dictate/SKILL.md

It follows [`skills/herdr-dictate/SKILL.md`](../skills/herdr-dictate/SKILL.md): it installs the plugin, binds the keys,
fetches the model, and works through `doctor`'s report until the model runs on your GPU. It asks before it writes
Herdr's config or runs anything with `sudo`, and offers a [desktop key](usage.md#desktop-key) only if you want one.

To keep the skill around for later updates and fixes:

```sh
npx skills add abhishekrana/herdr-dictate --skill herdr-dictate -g
```

## By hand

```sh
herdr plugin install abhishekrana/herdr-dictate
herdr plugin pane open --plugin abhishekrana.dictate --entrypoint setup
```

`setup` runs in a Herdr pane. Herdr plugins cannot register their own keys, so it offers to add them to Herdr's
`config.toml`: `prefix+v` dictates, `prefix+shift+v` dictates and submits, `prefix+alt+v` turns live typing on or off.
It backs the file up and appends rather than rewriting, so comments survive. It then downloads the model, so the first
dictation does not wait for it, and ends with `doctor`'s report: the microphone, the model, and whether it runs on the
GPU. Follow the `->` line under anything that is not `ok`.

## Which build you get

The install downloads a prebuilt binary when one fits: the GPU build, for an x86-64 CPU from 2013 on (AVX2) with the
Vulkan loader installed. Otherwise it compiles, with GPU support when the Vulkan headers, SPIRV-Headers and `glslc`
are there. `doctor`'s `engine.device` line then says whether the model runs on the GPU.

One Vulkan build serves AMD, Intel and NVIDIA GPUs, integrated ones included, and falls back to the CPU when there is
no GPU. The GPU is several times faster, so `doctor`'s `engine.device` line warns when you have one the model cannot
use, and names the fix: usually a Vulkan driver (`mesa-vulkan-drivers` for AMD and Intel, NVIDIA's own driver for
NVIDIA), then `serve-stop` so the model reloads on the GPU.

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

## The plugin's own commands

`herdr-dictate` and its scripts live in the plugin's directory, not on `PATH`. This finds it:

```sh
root=$(herdr plugin list --json --plugin abhishekrana.dictate | grep -o '"plugin_root":"[^"]*"' | cut -d'"' -f4)
"$root/target/release/herdr-dictate" doctor        # or setup --print, fetch, serve-stop, watch, status
"$root/scripts/desktop-key.sh" --status
```

Where these pages say `herdr-dictate`, that is `"$root/target/release/herdr-dictate"`. Once Herdr has run the plugin,
`~/.local/state/herdr/plugins/abhishekrana.dictate/herdr-dictate` is a link to the same binary that stays put through
updates, as the [status chip](usage.md#status-chip) uses it.

## Updating

```sh
herdr plugin update abhishekrana.dictate
```

Needs Herdr 0.9.4 or later. A running model server keeps the old binary until it idles out; `herdr-dictate
serve-stop` ends it now, and the next dictation starts the new one. Find `$root` again first: an update installs
into a new directory.

## Uninstalling

With `$root` found as [above](#the-plugins-own-commands):

```sh
"$root/scripts/desktop-key.sh" --remove      # only if you bound a desktop key
"$root/target/release/herdr-dictate" serve-stop
herdr plugin uninstall abhishekrana.dictate
```

The key bindings stay in Herdr's `config.toml`, in the block headed `# Added by abhishekrana.dictate setup.`, and the
downloaded model stays in `~/.local/state/herdr/plugins/abhishekrana.dictate/models/`.
