---
name: herdr-dictate
description: Installs, sets up, updates, troubleshoots and removes herdr-dictate, the Herdr plugin for local speech-to-text dictation into the focused pane, choosing the fastest build the machine supports. Use when the user asks to install, set up, update, check, fix or uninstall dictation, voice input or speech-to-text in Herdr, or points at the abhishekrana/herdr-dictate repository.
license: MIT
compatibility: Linux with Herdr 0.9.0 or later (0.9.4 or later to update), git, and a microphone.
---

# herdr-dictate

A Herdr plugin, id `abhishekrana.dictate`: press a key, speak, and the words are typed into the focused pane. The model
runs on this machine, on its GPU when it has one. Linux only.

The plugin's own commands do the work and say what they did; this skill runs them in order and asks the user where they
must decide. Two things always ask first, whatever step or remedy leads to them: anything run with `sudo`, and any
change to Herdr's `config.toml`.

An agent's shell has no terminal, so `sudo` cannot ask for a password. After the user agrees, check `sudo -n true`: if
it succeeds, run the command; if not, give the user the exact command to run themselves (in Claude Code, typed as
`! <command>`) and carry on once they say it is done.

A link such as `github.com/abhishekrana/herdr-dictate` is the source
`abhishekrana/herdr-dictate`.

Once installed, the plugin's binary is `$bin`, found by the line that opens each block below. Shell variables do not
carry over between separate commands, so keep that line with every command that uses `$bin`; it also finds the new
directory an update or reinstall puts it in.

## Install

Copy this checklist and work through it in order:

```
- [ ] 1. Preconditions
- [ ] 2. Install the plugin
- [ ] 3. Set up: keys, model, checks (asks the user)
- [ ] 4. Apply doctor's remedies until the model runs on the GPU
- [ ] 5. Desktop key, optional (asks the user)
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

Herdr keeps the build's own output to itself, so which build was installed shows later, in `doctor`'s `engine.device`.
If the compile fails, the plugin is not installed, so fetch its dependency script, show it to the user, and on Debian or
Ubuntu ask to run it:

```sh
curl -fsSL https://raw.githubusercontent.com/abhishekrana/herdr-dictate/main/scripts/install-deps.sh -o /tmp/herdr-dictate-deps.sh
sh /tmp/herdr-dictate-deps.sh
```

It installs the build tools and, on an AMD or Intel GPU, Mesa's Vulkan driver. On another distribution, read the
package list in that script and ask to install the distribution's equivalents, for example with `dnf` on Fedora. A
missing `cargo` needs Rust 1.88 or newer from https://rustup.rs, which is the user's to install. Then run the install
command again. A compile works on any x86-64 CPU, including one too old for the prebuilt build.

**3. Set up.** Herdr plugins cannot register keys, so `setup` appends three bindings to Herdr's `config.toml`:
`prefix+v` dictates, `prefix+shift+v` dictates and presses Enter, `prefix+alt+v` turns live typing on or off. Show them:

```sh
bin="$(herdr plugin list --json --plugin abhishekrana.dictate | grep -o '"plugin_root":"[^"]*"' | cut -d'"' -f4)/target/release/herdr-dictate"
"$bin" setup --print
```

Show the user that output and ask before writing it. On a yes, `setup --apply` writes the bindings, downloads the model
(about 740 MB, verified by SHA-256) and ends with `doctor`'s report. The download can take minutes, so give the
command a timeout of 15 minutes or more; an interrupted download leaves only a `.part` file and starts again cleanly.

```sh
bin="$(herdr plugin list --json --plugin abhishekrana.dictate | grep -o '"plugin_root":"[^"]*"' | cut -d'"' -f4)/target/release/herdr-dictate"
"$bin" setup --apply
```

On a no, run `"$bin" fetch` and `"$bin" doctor` instead, so the model is still in place. If `setup` prints `Not
reloaded`, run `herdr server reload-config` so the new keys take effect.

**4. Apply doctor's remedies.** One line per check: `ok`, `warn` or `FAIL`, a detail, and on a problem a `->` line with
the fix. Apply each fix that is not `ok`, asking where it needs `sudo`, then run `"$bin" doctor` again. Reading the
remedies:

- `herdr-dictate` is `$bin`.
- A package to install goes through the system's package manager: `sudo apt-get install -y <package>` on Debian and
  Ubuntu, `sudo dnf install -y <package>` on Fedora.
- "Reinstall the plugin" means `herdr plugin uninstall abhishekrana.dictate`, then step 2. The key bindings and the
  model survive it, so step 3 is not repeated: run `"$bin" serve-stop` and `"$bin" doctor`.
- The NVIDIA driver is the user's to install, since which one fits depends on the card: tell them, and stop there.

Done when no `FAIL` remains and `engine.device` reads `GPU: …`, or `CPU: no GPU found` on a machine without one. A
`CPU` result on a machine with a GPU is not done, since that GPU is several times faster; if it still reads `CPU` after
its remedy, stop and give the user that line.

From an agent's shell these warnings are expected and need nothing:

- Any whose remedy says it is expected outside Herdr, such as `herdr.socket`, `herdr.pane` and `plugin.registration`
  when the agent's shell is not a Herdr pane.
- `plugin.dirs`: `HERDR_PLUGIN_STATE_DIR unset`, which Herdr sets only for its own plugin invocations.
- `model.server`: `not running`. The model server starts with the first dictation.
- `config.bindings`, after the user declined the bindings in step 3.
- `status.chip`: an optional tab bar chip. Its remedy edits Herdr's `config.toml`, so offer it rather than apply it.

**5. Desktop key.** Herdr's keys work only while Herdr has focus. A desktop-wide key starts and stops a dictation from
any window, and submits the words once they land. It changes the desktop's settings, so it is opt-in: ask whether the
user wants one and which key, and bind nothing without both answers. `copilot` names the Copilot key; any other key is
in GNOME's notation, alone or with modifiers: `F9`, `Pause`, `'<Super>d'`. With their key:

```sh
dk="$(herdr plugin list --json --plugin abhishekrana.dictate | grep -o '"plugin_root":"[^"]*"' | cut -d'"' -f4)/scripts/desktop-key.sh"
sh "$dk" copilot    # or the key they named: sh "$dk" F9
```

- Exit 0: bound, or that key already runs dictation through an existing shortcut, which the output names. `copilot`
  binds two entries, one for each name the system may give the key.
- Exit 1: another shortcut holds that key, and the output names it. Ask for another key; leave the user's shortcut
  alone unless they ask to remove it.
- Exit 2: the desktop is not GNOME and nothing was written. Give the user the printed command to bind in their
  desktop's keyboard settings, and run the test once they say it is bound.

Then prove the key works. `--test` watches only from the moment it starts, so tell the user first: "When the test
starts, press the key within 30 seconds and stay silent." Then run:

```sh
dk="$(herdr plugin list --json --plugin abhishekrana.dictate | grep -o '"plugin_root":"[^"]*"' | cut -d'"' -f4)/scripts/desktop-key.sh"
sh "$dk" --test
```

On exit 0, tell them to press the key again to stop; silence types nothing. On exit 1 the desktop does not deliver that
key under that name: ask for another key, which replaces this one, or have the user capture one in Settings > Keyboard
> Custom Shortcuts and tell you its name. `sh "$dk" --status` shows what is bound, and `sh "$dk" --remove` undoes it.

**6. Hand over.** An agent cannot speak into the microphone, so the user makes the first dictation: tell them the keys
from steps 3 and 5, and that a couple of seconds of silence also ends a recording. `prefix` is Herdr's prefix key:
`prefix` under `[keys]` in Herdr's `config.toml`, `ctrl+b` when unset; tell them theirs.

## Update

Needs Herdr 0.9.4 or later; on an older Herdr, uninstall and install instead. The user asking for an update is the
decision, so pass `--yes`.

```sh
herdr plugin update --yes abhishekrana.dictate
bin="$(herdr plugin list --json --plugin abhishekrana.dictate | grep -o '"plugin_root":"[^"]*"' | cut -d'"' -f4)/target/release/herdr-dictate"
"$bin" serve-stop; "$bin" doctor
```

`serve-stop` ends the resident model server, which otherwise keeps the old binary until it idles out. An update that
compiles can fail like an install: install the dependencies as in step 2, then run the update again. Then apply
`doctor`'s remedies as in step 4; an unbound key means a newer release added one, which is step 3.

## Troubleshoot

Start with `doctor`, run as in step 4, then the log of every invocation Herdr made, with exit status and stderr:

```sh
herdr plugin log list --plugin abhishekrana.dictate
```

The state directory is `${XDG_STATE_HOME:-$HOME/.local/state}/herdr/plugins/abhishekrana.dictate`.

| symptom                             | where to look                                                             |
| ----------------------------------- | ------------------------------------------------------------------------- |
| the key does nothing                | `config.bindings` in doctor; no log entry means Herdr never ran it        |
| slow transcription                  | `engine.device` in doctor                                                 |
| recording never stops on its own    | `audio.level` in doctor: raise `threshold` under `[silence]`              |
| `no speech` in the log              | `loudest` under `threshold`: a quiet or wrong microphone, `audio.device`  |
| words went missing                  | `undelivered.txt` in the state directory                                  |
| a saved machine's pane gets nothing | the `remote.*` checks; `ssh -o BatchMode=yes <host> true` must not prompt |
| the model server misbehaves         | `server.log` in the state directory                                       |

The plugin's settings are `config.toml` in `herdr plugin config-dir abhishekrana.dictate`. `HERDR_DICTATE_LOG=debug`
before `"$bin"` raises the log level of a command run by hand; at the default level the log never carries a transcript.

## Uninstall

```sh
dk="$(herdr plugin list --json --plugin abhishekrana.dictate | grep -o '"plugin_root":"[^"]*"' | cut -d'"' -f4)/scripts/desktop-key.sh"
sh "$dk" --remove
bin="$(herdr plugin list --json --plugin abhishekrana.dictate | grep -o '"plugin_root":"[^"]*"' | cut -d'"' -f4)/target/release/herdr-dictate"
"$bin" serve-stop
herdr plugin uninstall abhishekrana.dictate
```

`--remove` undoes only a desktop key this skill bound, and does nothing when there is none.

The key bindings stay in Herdr's `config.toml`, in the block headed `# Added by abhishekrana.dictate setup.` Ask
before removing them, then run `herdr server reload-config`. Herdr keeps the plugin's config and state, the
downloaded model included, under `models/` in the state directory.
