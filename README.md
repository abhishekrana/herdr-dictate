<div align="center">

# herdr-dictate

**Speak into any pane.** Local speech-to-text for [Herdr](https://herdr.dev): press a key, talk, and the words are
typed where you were looking, a sentence or two at a time while you speak.

[![ci](https://github.com/abhishekrana/herdr-dictate/actions/workflows/ci.yml/badge.svg)](https://github.com/abhishekrana/herdr-dictate/actions/workflows/ci.yml)
[![release](https://img.shields.io/github/v/release/abhishekrana/herdr-dictate)](https://github.com/abhishekrana/herdr-dictate/releases)
[![license](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
![herdr](https://img.shields.io/badge/herdr-%E2%89%A5%200.9.0-8A2BE2)
![platform](https://img.shields.io/badge/platform-linux-lightgrey)

</div>

![talking to Claude Code through Herdr](assets/demo.gif)

- **Private.** Audio never leaves your machine: the model runs locally, with nothing else to install or run.
- **Fast.** Words appear as you pause, on your GPU when you have one: AMD, Intel or NVIDIA, integrated included.
- **Hands-free.** Stop talking and it stops listening. Optionally, one desktop key dictates into any window.

## Install

Ask your coding agent:

> Install herdr-dictate by following https://raw.githubusercontent.com/abhishekrana/herdr-dictate/main/skills/herdr-dictate/SKILL.md

It reads [the install skill](skills/herdr-dictate/SKILL.md), picks the fastest build your machine runs, and asks
before it changes your config or uses `sudo`. Or by hand:

```sh
herdr plugin install abhishekrana/herdr-dictate
herdr plugin pane open --plugin abhishekrana.dictate --entrypoint setup
```

`setup` adds the keys, downloads the model and checks everything. Linux only, Herdr 0.9.0 or later.
[More on installing](docs/install.md): which build you get, the GPU, updating.

## Use

| key              | what it does                                          |
| ---------------- | ----------------------------------------------------- |
| `prefix+v`       | start dictating; press again, or go quiet, to stop    |
| `prefix+shift+v` | the same, then press Enter                            |
| `prefix+alt+v`   | type at each pause, or only once you stop             |

[More on using it](docs/usage.md): a desktop-wide key such as the Copilot key, the tab bar chip, saved machines.

## Configure

Optional, in `config.toml` under `herdr plugin config-dir abhishekrana.dictate`:

```toml
[[engine.replace]]       # a word the model keeps getting wrong
from = "work tree"
to = "worktree"

[silence]
trailing_secs = 2.0      # seconds of silence that end a recording
```

[Every setting](docs/configuration.md), and the other models.

## Troubleshoot

```sh
herdr plugin action invoke abhishekrana.dictate.doctor
```

It checks the microphone, the model, the GPU and the keys, and says how to fix what it finds.
[More on troubleshooting](docs/troubleshooting.md).

## License

MIT - see [LICENSE](LICENSE).
