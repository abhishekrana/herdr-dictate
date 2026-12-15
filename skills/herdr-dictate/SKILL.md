---
name: herdr-dictate
description: Installs, sets up, updates, troubleshoots and removes herdr-dictate, the Herdr plugin for local speech-to-text dictation into the focused pane. Use when the user asks to install, set up, update, check, fix or uninstall dictation, voice input or speech-to-text in Herdr, or points at the abhishekrana/herdr-dictate repository.
license: MIT
compatibility: Linux with Herdr 0.9.0 or later (0.9.4 or later to update), git, and a microphone.
---

# herdr-dictate

A Herdr plugin, id `abhishekrana.dictate`: press a key, speak, and the words are typed into the focused pane. The model
runs on this machine and audio never leaves it. Linux only.

Once installed, the plugin's binary is `$bin`, found by the line that opens each block below. Shell variables do not
carry over between separate commands, so keep that line with every command that uses `$bin`; it also finds the new
directory an update installs into.

Two writes always ask the user first, whatever step or `doctor` remedy leads to them: anything run with `sudo`, and any
change to Herdr's `config.toml`. A link such as `github.com/abhishekrana/herdr-dictate` is the source
`abhishekrana/herdr-dictate`.

## Install

Copy this checklist and work through it in order:

```
- [ ] 1. Preconditions
- [ ] 2. Install the plugin
- [ ] 3. Bind the keys (asks the user)
- [ ] 4. Fetch the model
- [ ] 5. Verify with doctor
- [ ] 6. Hand over
```

**1. Preconditions.** Stop at the first that fails and tell the user why.

- `uname -s` prints `Linux`. Any other system: the plugin does not run there yet, so stop.
- `herdr --version` is 0.9.0 or later. Older: Herdr updates itself with `herdr update`, which is the user's to run.
- `herdr plugin list --plugin abhishekrana.dictate` lists nothing. A `github:` entry means it is already installed: go
  to [Update](#update). A `local:` entry is a development checkout linked in its place, and Herdr refuses to install
  over it, so leave it and tell the user.

**2. Install.** The user asking for this plugin is the trust decision, so pass `--yes`: without a terminal Herdr cannot
show its confirmation preview.

```sh
herdr plugin install --yes abhishekrana/herdr-dictate
```

It downloads the release build when one fits the machine, and compiles otherwise. A missing Vulkan is not an error:
the build quietly falls back to the CPU. When the compile fails for a missing tool or header, show the user what is
needed and ask before installing it. On Debian and Ubuntu:

```sh
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
    build-essential cmake pkg-config libasound2-dev libvulkan-dev glslc spirv-headers
```

`libasound2-dev` is the microphone and is required. The last three are the GPU build: optional, but without them
transcription runs about eight times slower, so offer them with the rest. A missing `cargo` needs Rust 1.88 or newer
from https://rustup.rs. Then run the install command again.

**3. Bind the keys.** Herdr plugins cannot register keys, so the plugin appends three bindings to the user's Herdr
`config.toml`: `prefix+v` dictates, `prefix+shift+v` dictates and presses Enter, `prefix+alt+v` turns live typing on
or off. Show them first:

```sh
bin="$(herdr plugin list --json --plugin abhishekrana.dictate | grep -o '"plugin_root":"[^"]*"' | cut -d'"' -f4)/target/release/herdr-dictate"
"$bin" setup --print
```

Show the user that output and ask before writing it. On a yes:

```sh
bin="$(herdr plugin list --json --plugin abhishekrana.dictate | grep -o '"plugin_root":"[^"]*"' | cut -d'"' -f4)/target/release/herdr-dictate"
"$bin" setup --apply
```

It backs the file up, appends without rewriting, refuses to write invalid TOML, and reloads Herdr's config. A key the
user already uses elsewhere is theirs to choose: edit the `key` line it appended.

**4. Fetch the model.** About 740 MB, downloaded either way: now, or by the first key press, which would then wait for
it. No need to ask.

```sh
bin="$(herdr plugin list --json --plugin abhishekrana.dictate | grep -o '"plugin_root":"[^"]*"' | cut -d'"' -f4)/target/release/herdr-dictate"
"$bin" fetch
```

It verifies the download's SHA-256 and prints the model's path. A second run downloads nothing.

**5. Verify.**

```sh
bin="$(herdr plugin list --json --plugin abhishekrana.dictate | grep -o '"plugin_root":"[^"]*"' | cut -d'"' -f4)/target/release/herdr-dictate"
"$bin" doctor
```

One line per check: `ok`, `warn` or `FAIL`, a detail, and on a problem a `->` line with the remedy. Its remedies name
the binary `herdr-dictate`, which is `$bin`; `herdr-dictate setup` is step 3. Fix every `FAIL` and run it again; it
exits non-zero while any remain. From an agent's shell these warnings are expected and need nothing:

- `plugin.dirs`: `HERDR_PLUGIN_STATE_DIR unset`, which Herdr sets only for its own plugin invocations.
- `model.server`: `not running`. The model server starts with the first dictation.

`audio.level` listens for a moment. If it reports a room louder than the speech threshold, a recording never ends on
silence: raise `threshold` under `[silence]` in `config.toml` in `herdr plugin config-dir abhishekrana.dictate`.

**6. Hand over.** An agent cannot speak into the microphone, so the user makes the first dictation: tell them the keys
from step 3. A couple of seconds of silence also ends a recording.

## Update

Needs Herdr 0.9.4 or later; on an older Herdr, uninstall and install instead. The user asking for an update is the
decision, so pass `--yes`.

```sh
herdr plugin update --yes abhishekrana.dictate
bin="$(herdr plugin list --json --plugin abhishekrana.dictate | grep -o '"plugin_root":"[^"]*"' | cut -d'"' -f4)/target/release/herdr-dictate"
"$bin" serve-stop; "$bin" doctor
```

`serve-stop` ends the resident model server, which otherwise keeps the old binary until it idles out; the next
dictation starts the new one. An update that compiles can fail like an install: handle it as in step 2. A `doctor`
warning that a binding is unbound means a newer release added a key: that is step 3.

## Troubleshoot

Start with `doctor`, run as in step 5, then the log of every invocation Herdr made, with exit status and stderr:

```sh
herdr plugin log list --plugin abhishekrana.dictate
```

The state directory is `${XDG_STATE_HOME:-$HOME/.local/state}/herdr/plugins/abhishekrana.dictate`.

| symptom                             | where to look                                                             |
| ----------------------------------- | ------------------------------------------------------------------------- |
| the key does nothing                | `config.bindings` in doctor; no log entry means Herdr never ran it        |
| recording never stops on its own    | `audio.level` in doctor: raise `threshold`                                |
| `no speech` in the log              | `loudest` under `threshold`: a quiet or wrong microphone, `audio.device`  |
| words went missing                  | `undelivered.txt` in the state directory                                  |
| a saved machine's pane gets nothing | the `remote.*` checks; `ssh -o BatchMode=yes <host> true` must not prompt |
| the model server misbehaves         | `server.log` in the state directory                                       |

`HERDR_DICTATE_LOG=debug` before `"$bin"` raises the log level of a command run by hand. At the default level the log
never carries a transcript.

## Uninstall

```sh
bin="$(herdr plugin list --json --plugin abhishekrana.dictate | grep -o '"plugin_root":"[^"]*"' | cut -d'"' -f4)/target/release/herdr-dictate"
"$bin" serve-stop
herdr plugin uninstall abhishekrana.dictate
```

The key bindings stay in Herdr's `config.toml`, in the block headed `# Added by abhishekrana.dictate setup.` Ask
before removing them, then run `herdr server reload-config`. Herdr keeps the plugin's config and state, the
downloaded model included, under `models/` in the state directory.
