<div align="center">

# herdr-dictate

**Speak into any pane.** Local speech-to-text for [Herdr](https://herdr.dev): press a key, talk, and
the words are typed where you were looking, a sentence or two at a time while you speak.

[![ci](https://github.com/abhishekrana/herdr-dictate/actions/workflows/ci.yml/badge.svg)](https://github.com/abhishekrana/herdr-dictate/actions/workflows/ci.yml)
[![release](https://img.shields.io/github/v/release/abhishekrana/herdr-dictate)](https://github.com/abhishekrana/herdr-dictate/releases)
[![license](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
![herdr](https://img.shields.io/badge/herdr-%E2%89%A5%200.8.0-8A2BE2)
![rust](https://img.shields.io/badge/rust-%E2%89%A5%201.88-orange)
![platform](https://img.shields.io/badge/platform-linux-lightgrey)

[Install](#install) · [Usage](#usage) · [Configuration](#configuration) ·
[Troubleshooting](#troubleshooting)

</div>

![talking to Claude Code through Herdr](assets/demo.gif)

Audio never leaves the machine. [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp) is
compiled in, the model is downloaded and verified by the plugin, and the model server is this same
binary - there is no sidecar to install and nothing to run yourself. A GPU is used automatically when
one is present, and the CPU otherwise. The default model is Parakeet; Whisper models remain a setting
away.

## Install

```sh
herdr plugin install abhishekrana/herdr-dictate
herdr plugin pane open --plugin abhishekrana.dictate --entrypoint setup
```

Herdr plugins cannot register their own keys, so `setup` offers to add them: `prefix+v` dictates,
`prefix+shift+v` dictates and submits, `prefix+alt+v` turns live typing on or off. It backs up `config.toml` and
appends rather than rewriting, so comments survive. It then downloads the model, so the first dictation does not wait
for it, and ends with `doctor`'s report: the microphone, the model, and whether it runs on the GPU.

Installing downloads a prebuilt binary when one fits this machine: the GPU build, on an x86-64 CPU from 2013 on with
the Vulkan loader installed. Otherwise it compiles, with GPU support when the Vulkan headers are there; it says which
it did and why. On Debian and Ubuntu, `scripts/install-deps.sh` installs everything the fastest build needs, Mesa's
Vulkan driver included on an AMD or Intel GPU.

A coding agent can do all of this: ask it to install the Herdr plugin `abhishekrana/herdr-dictate`. Agents follow
[`skills/herdr-dictate/SKILL.md`](skills/herdr-dictate/SKILL.md), which installs the plugin, binds the keys, fetches
the model and runs `doctor`, and asks before it writes Herdr's config or runs anything with `sudo`. To keep that skill
for later updates and fixes:

```sh
npx skills add abhishekrana/herdr-dictate --skill herdr-dictate -g
```

`herdr plugin update abhishekrana.dictate` moves to the latest release (Herdr 0.9.4 or later). A
running model server keeps the old binary until it idles out.

### Requirements for compiling

`scripts/install-deps.sh` installs these on Debian and Ubuntu.

| what | Debian and Ubuntu package | for |
| ---- | ------------------------- | --- |
| Rust 1.88 or newer | [rustup](https://rustup.rs) | everything |
| a C and C++ compiler, CMake, pkg-config | `build-essential`, `cmake`, `pkg-config` | transcribe.cpp |
| ALSA headers | `libasound2-dev` | the microphone |
| Vulkan headers and loader, `glslc` | `libvulkan-dev`, `glslc` | the GPU build |
| SPIRV-Headers | `spirv-headers` | the GPU build |
| a Vulkan driver for the GPU | `mesa-vulkan-drivers` for AMD and Intel; NVIDIA's own driver | running on the GPU |
| OpenBLAS, optional | `libopenblas-dev` | the CPU decoder; linked when present |

Without the three GPU rows the build runs on the CPU only. OpenBLAS made no measurable difference to
dictation-length clips, on the GPU or the CPU, so the script leaves it out; install it yourself to
try it.

## Usage

Press the key, speak, then press it again. Or just stop talking - a couple of seconds of silence
ends the recording on its own. The first dictation downloads the model, so it takes noticeably
longer than every one after it; `herdr-dictate fetch` downloads it ahead of time.

The words are typed while you speak. Each time you pause for most of a second after five seconds
or more of speech, what you said so far is transcribed and typed, so when you stop only the last
few seconds are left and they arrive in about a tenth of a second. Short passes are also more
accurate than one long one: on recorded dictations of 35 s to 160 s, live typing made 7% word
errors where one pass over the whole recording made 10%. A pause inside a sentence can end it with a
full stop.

Live typing runs on the model server. A dictation that finds none starts it as recording begins, and
its first words wait for the model to load. With `[server]` off, words are typed whole when you stop.
`toggle-chunking` turns live typing off and on again; it stays as set across restarts, and a
dictation already running keeps the mode it began in.

| action            | what it does                                          |
| ----------------- | ----------------------------------------------------- |
| `toggle`          | start recording, or stop and insert the transcript     |
| `toggle-send`     | the same, then press Enter once the transcript lands   |
| `toggle-chunking` | turn live typing off or on; a toast says which         |
| `doctor`          | check every dependency and say what to do about it     |

### Desktop key

A desktop-wide key starts and stops a dictation whichever window has focus, and submits the words once they land.
`scripts/desktop-key.sh`, in the plugin's directory (`herdr plugin list --plugin abhishekrana.dictate` shows it),
binds one on GNOME. Nothing is bound until you name the key: `copilot` for the Copilot key, or any key in GNOME's
notation:

```sh
scripts/desktop-key.sh copilot       # the Copilot key
scripts/desktop-key.sh Pause         # any other key
scripts/desktop-key.sh --test        # press the key within 30 seconds: says whether it arrived
scripts/desktop-key.sh --status      # what is bound
scripts/desktop-key.sh --remove      # undo
```

The Copilot key sends Shift+Super+F23, which older keyboard data names `XF86TouchpadOff` and newer names `F23`; both
are bound, so whichever this system produces fires. A key another shortcut already holds is refused, unless that
shortcut already runs dictation. `--toggle` binds
the action that does not press Enter.

On another desktop the script writes nothing and prints the command to bind there:

```sh
/full/path/to/herdr plugin action invoke abhishekrana.dictate.toggle-send
```

Name `herdr` by its full path: a shortcut does not run with a login shell's `PATH`.

### Status chip

`status` prints one chip for Herdr's tab bar, so the state shows in every workspace - `○` idle, `●`
recording, `◌` while the model runs. `doctor` prints the line to paste:

```toml
# ~/.config/herdr/config.toml, under [ui]
tab_bar_right = [
  { type = "command", command = "/path/to/herdr-dictate status", interval_seconds = 1 },
]
```

### Watching from elsewhere

`watch` prints the dictation state as one JSON object per line, each time it changes, until its stdout closes - for a
status line or anything else that draws it:

```json
{"phase":"idle"}
{"phase":"recording","pane":"w1:p2"}
{"phase":"recording","level":0.42}
{"phase":"transcribing","pane":"w1:p2","machine":"7339"}
```

The first line is the state when it starts. A recording or transcribing line names the pane the words are going to,
and `machine` the saved machine that pane is on when it is not this one, so something running in one pane can tell
its own dictation from another's; a new line comes whenever the phase, the pane or the machine changes. While
recording, level lines carry the microphone level, 0 to 1, up to 20 times a second, and belong to the pane named
before them. A dictation delivered here from another machine names its pane and no machine. It needs no Herdr and
costs the recording nothing: a watcher that stops reading misses lines rather than slowing it.

## Configuration

Optional, at `config.toml` in `herdr plugin config-dir abhishekrana.dictate`:

```toml
[engine.model]
name = "parakeet-ultra"      # or a Whisper model: tiny.en, base.en, base.en-q8_0, small.en-q8_0, small.en

[[engine.replace]]           # a word the model keeps getting wrong
from = "work tree"
to = "worktree"

[silence]
threshold = 300.0            # how loud audio must be to count as speech
trailing_secs = 2.0          # seconds of silence that end a recording; 0 to never stop on its own

[chunking]
enabled = true               # type at each pause; false types the whole dictation when you stop
```

Models download on first use and are checked against a known hash. The default, `parakeet-ultra`,
is 706 MB: [Moondream's post-trained Parakeet](https://huggingface.co/moondream/parakeet-ultra)
(CC-BY-4.0), in [the Q8_0 GGUF build](https://huggingface.co/handy-computer/parakeet-ultra-gguf).
Its wait after you stop talking grows with what you said: on an integrated GPU a short command came
back in about 0.2 s and a sentence in 0.4 s, where `small.en-q8_0` took about a second either way. On
silence and noise it writes nothing.

Parakeet takes no prompt, so a term it hears wrong is fixed with a replacement instead. Each
`[[engine.replace]]` entry rewrites `from` to `to` wherever `from` is a whole word or phrase. A
lowercase `from` matches any casing; one with a capital matches only as written, so `Herder` leaves
the ordinary word alone. A match at a sentence start keeps its capital. Add an entry when a term
comes out wrong, with `from` spelt the way the model wrote it.

The Whisper models take a `prompt` that biases their vocabulary. `small.en-q8_0` is 252 MB; `tiny.en`
is 74 MB and noticeably worse. A `q8_0` model is a compressed build of the same size class - half the
download, faster, and no accuracy difference observed.

<details>
<summary>Every setting, with defaults</summary>

```toml
[engine]
language = "en"              # or "auto" to detect it
threads = 0                  # CPU threads; 0 lets transcribe.cpp choose, at most 8
prompt = "Terms: worktree, kubectl, herdr."   # Whisper models only; biases the vocabulary
replace = []                 # the same entries as [[engine.replace]] above; use one form, not both

[engine.model]
name = "parakeet-ultra"
# path = "/models/parakeet-tdt-0.6b-v3-Q8_0.gguf"   # a local file, used as-is
# url = "https://.../model.gguf"                    # any GGUF or ggml model transcribe.cpp runs
# sha256 = "..."                                    # required with url

[silence]
threshold = 300.0
trailing_secs = 2.0
max_secs = 600.0            # a recording never runs longer than this
min_speech_secs = 0.2       # unbroken loudness that counts as speech; a key click is shorter

[chunking]                   # live typing
enabled = true               # toggle-chunking overrides this until toggled back
arm_secs = 5.0               # speech that must build up before a pause may close a chunk
pause_secs = 0.8             # the pause that closes a chunk
ceiling_secs = 25.0          # the longest chunk; one without a pause is cut at its longest shorter one

[server]
enabled = true
idle_secs = 300              # 0 keeps the model resident forever

[status]                     # what the tab bar chip reads, printed verbatim
idle = "○ dictate"
recording = "● dictate"
transcribing = "◌ dictate"

[remote]                     # dictating to the machine selected in Herdr's sidebar
enabled = true
control_persist_secs = 300   # how long a shared ssh connection outlives its last use; 0 to reconnect every time

[remote.machines."<id or label from herdr machine list>"]
herdr = "/abs/path/to/herdr" # only when that machine keeps herdr somewhere discovery misses
```

`name`, `path` and `url` are alternatives; set exactly one.

</details>

## Troubleshooting

```sh
herdr plugin action invoke abhishekrana.dictate.doctor
herdr plugin log list --plugin abhishekrana.dictate
```

`doctor` names each dependency, what it found and what to do about it. It listens briefly to
compare the room against the speech threshold: if it reports a room louder than `threshold`, the
recording never hears silence, so it will not stop on its own until you raise that number.

Each dictation logs a `recorded` line: its length, what stopped it, and its loudest moment against `threshold`, and with
live typing a `chunk` line per chunk with its length and how long the model took. Words that could not be typed
are kept in `undelivered.txt` in the plugin's state directory. A
`no speech` that follows a loudness well under `threshold` is a quiet or wrong microphone. One well over it is sound
the model heard as no words; with a Whisper model, `whisper heard no words` shows what it made of it. The model server logs to
`server.log` in the plugin's state directory, emptied each time a server starts. `HERDR_DICTATE_LOG=debug` increases
logging.

**Linux only** - the audio capture path does not handle macOS sample rates yet.

## Saved machines

Select a machine in Herdr's sidebar and a dictation goes to the pane you are looking at there. The microphone, the
model and the GPU stay on this machine; only the transcript crosses.

This plugin runs only on the machine you are sitting at - it is never installed on the far end, and does not need to
be. It needs an `ssh` client and non-interactive key authentication to that host: `ssh -o BatchMode=yes <host> true`
must succeed without a prompt, and a passphrased key needs `ssh-add`. Herdr puts its own binary on the host when you
add the machine, and that is the only thing required there. `doctor` reports all of it.

While a dictation runs, that pane's label says so, and `remote.json` in the host's plugin state directory
(`~/.local/state/herdr/plugins/abhishekrana.dictate/`) holds its phase, its pane and an expiry in the host's clock, for
anything there - a status line - to show:

```json
{ "phase": "recording", "pane": "w1:p2", "until": 1790176000 }
```

It is refreshed well inside that expiry and removed when the dictation ends, so a file past `until` is a dictation
that lost its connection.

A pane whose agent has exited is back at a shell prompt, so a transcript is typed there but never submitted. Turn the
whole thing off with:

```toml
[remote]
enabled = false
```

## License

MIT - see [LICENSE](LICENSE).
