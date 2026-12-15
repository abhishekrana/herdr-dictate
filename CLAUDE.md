# CLAUDE.md

Guidance for Claude Code working in this repository.

## What this is

A [Herdr](https://herdr.dev) plugin: local speech-to-text dictation into the focused pane. One Rust crate, one binary,
no sidecar — transcribe.cpp is compiled in, the model is downloaded and verified by this code, and the model server
is this same binary. Linux only (macOS needs a resampler). Audio never leaves the machine.

## Commands

The loop, cheapest first. Each step subsumes the one above it, so run only as far as the change warrants.

```sh
cargo check                               # logic only, no codegen
cargo test                                # inline tests; `cargo test session::` for one module
cargo build --release --features vulkan   # what Herdr runs
scripts/check.sh                          # the gate, before committing
```

`scripts/check.sh` is the gate: a clean local run means a clean CI run, and CI runs this same script. Missing tools are
reported as skipped rather than failing. `SKIP_DOCKER=1` skips the container step, which rebuilds only when `src/` or
the manifests change.

```sh
scripts/install-deps.sh        # build deps, and Mesa's Vulkan driver on an AMD or Intel GPU; Debian/Ubuntu
scripts/install-dev-tools.sh   # cargo-deny, git-cliff, MSRV toolchain; pinned in scripts/versions.env
scripts/desktop-key.sh         # bind a desktop-wide key to dictation, GNOME; the binary never touches the desktop
```

Acceleration features (`vulkan`, `cuda`, `metal`, `rocm`) are mutually exclusive — never `--all-features`. One
Vulkan build serves AMD, Intel and NVIDIA; it needs `spirv-headers` as well as the Vulkan headers, and
`fetch-or-build.sh` and `deploy.sh` build for the CPU when either is missing. `lto` is off: the work is in
transcribe.cpp, which it does not reach. `scripts/check.sh` builds for the CPU only; the Docker step and
`release.yml` build `--features vulkan`.

`doctor`, `fetch`, `record --out FILE`, `transcribe FILE` (16 kHz mono WAV), `setup --print` and `watch` run outside
Herdr; `toggle` and `deliver` need a live socket. `HERDR_DICTATE_LOG=debug` raises the level; all logging goes to
stderr, which Herdr captures into `herdr plugin log list --plugin abhishekrana.dictate`; the model server writes
`server.log` in the state directory. Info level never carries a transcript: lines name lengths, levels and outcomes.

## Architecture

`src/lib.rs` holds everything; `src/main.rs` is a thin clap shell whose every subcommand is a plain function over the
library, so each stage is testable without a terminal, a microphone or a running Herdr.

**A dictation is two invocations of `toggle`.** The first latches the target - a pane, and the machine it belongs to
when one is selected - writes `session::state_path()`, and records until SIGTERM or trailing silence. The second finds
that state file and signals the first. Nothing is a daemon; the only long-lived process is the optional model server.

- `context` — parses `HERDR_PLUGIN_CONTEXT_JSON`. The focused pane comes from Herdr and is **never recomputed**; it is
  latched at record start so words land where the user was looking. Absent context is not an error (a global hotkey
  arrives with none); `ipc::Client::focused_pane` then asks the server.
- `capture` → `audio` — `capture` is the single platform boundary (cpal/ALSA), opened at 16 kHz mono so nothing
  resamples; `toggle --from-wav` swaps the microphone for a WAV played in real time. `audio` is pure functions over
  buffers, which is where recording-end decisions are tested. Loudness is taken around each window's mean: some
  microphones sit about 1,000 counts off zero, which plain RMS reads as speech.
- `chunk` → `live` — live typing. `chunk::Chunker` is pure: Myna's rule (5 s arm, 0.8 s pause, 25 s ceiling at the
  longest pause) over Myna's adaptive voice detector on 30 ms frames; a chunk of silence is skipped. `live::Live`
  feeds it from the capture loop and hands each chunk to one worker thread that transcribes and types it, which is
  what keeps the order. The mode is decided once per dictation: on when `[chunking] enabled` (or the
  `toggle-chunking` override in the state dir) and `[server] enabled`; otherwise the whole-recording path. A live
  dictation that finds no server spawns one as it starts, and its chunks wait for that server rather than load a
  second copy, unless it exits. After the first failure nothing more is typed, and the rest goes to `undelivered.txt`.
- `engine` — the `Engine` trait plus `engine::build`; `engine::bundled` is transcribe.cpp, and the loaded model's
  architecture picks its `Family`. Parakeet (the default, `parakeet-ultra`) takes the text as decoded. Whisper takes
  the prompt, a no-speech gate, `strip_non_speech` and the retry: transcribe.cpp suppresses whisper's silence labels,
  so without the gate noise comes out as "Thank you.". `strip_non_speech` drops annotations by *shape* (bracketed, no
  lowercase), not a name list. Every family collapses whitespace, which stops a dictated newline from submitting a
  prompt. `engine::replace` then applies the user's `[[engine.replace]]` table, whole words only, in one pass.
  transcribe.cpp's diagnostics reach `tracing` through the `log` facade under the `transcribe_cpp` target, filtered
  to warnings by default. `threads = 0` leaves the count to transcribe.cpp (at most 8): one per core oversubscribes a
  busy machine and quadrupled the wait when measured.
- `model` — a model is named three ways (`name` / `path` / `url` + `sha256`), so an unknown model needs no code
  change. Downloads land in `.part` and are renamed only after the digest matches, under `models/` in the plugin's
  state directory, so `fetch` from a shell fills the cache a dictation reads.
- `server` — holds the engine resident between presses. Spawned lazily: **after** delivering on the whole-recording
  path, and as a live dictation starts, whose chunks wait for it; either way two copies never load at once.
  Unreachable is never an error: that press transcribes in-process. The socket is bound only once the
  engine is ready, so connectability *is* readiness. Length-prefixed binary wire format, separate from Herdr's JSON.
- `link` — `herdr-dictate` in the state directory, a symlink to the binary Herdr last ran. Herdr installs each version
  into its own directory, so anything outside Herdr that runs the binary, the tab bar chip above all, names the link.
  Every run Herdr starts, and every run of a binary in Herdr's plugin directory, repoints it; a checkout build run by
  hand leaves it alone.
- `ipc` — Herdr's socket API, one JSON object per line over `HERDR_SOCKET_PATH`. Spoken to directly rather than by
  spawning `herdr`, keeping process spawns off the delivery path. Errors carry Herdr's own codes.
- `machine` — the saved SSH machine the sidebar has selected, read from `herdr machine list --json`, whose `selected`
  field tracks the sidebar live. One subprocess; the parsing beside it is pure.
- `remote` — reaching another machine's Herdr over ssh. Exactly one function touches the OS (`run`), so quoting, argv
  and script building are tested without a host. Every interpolated value is single-quoted for a pinned `/bin/sh -s`:
  `ssh host cmd args…` joins argv and hands it to the remote *login* shell, whose rules differ. Resolving is one
  invocation because exec channel setup, not the remote work, is what costs.
- `sink` — where a dictation lands, local or remote. The surface is the plugin's intent (`deliver`), not Herdr's RPCs,
  which is what lets the remote arm fuse checking the pane's occupant with delivering into a single round trip. An
  agent that has exited leaves a live shell, so that case types the words and refuses to submit them.
- `indicator` — the pane label during a dictation, refreshed by a worker thread so a killed recorder leaves nothing
  stale; cleared on `Drop`, before the words arrive. The sink sets the cadence, since a remote refresh costs a round
  trip. It waits on a condvar rather than sleeping, so `Drop` does not hold delivery back for the rest of an interval.
  A remote label also writes `remote.json` on that host: the phase, the pane and an expiry in its clock, never a pid,
  since the recorder is not a process there.
- `config` + `setup` — Herdr plugins cannot register their own keys, so `setup` appends them to the user's
  `config.toml`. It **appends text rather than re-serialising** (a round-trip would drop comments and ordering), backs
  up, writes atomically, refuses invalid TOML, and matches by action so a rebound key is not offered twice.
  `config::BINDINGS` is the single source of truth. Unless printing, it then fetches the model and runs `doctor`, so
  the setup pane - and `setup --apply` for an agent - takes an install to ready in one command.
- `settings` — the plugin's own `config.toml`. Every section is `#[serde(default, deny_unknown_fields)]`, so a missing
  file is all defaults and a misspelt key is an error rather than silence.
- `session` — the state file behind the two-invocation toggle. Written whole via temp + rename, and `peek` never
  writes, so `status` polling cannot destroy a running dictation. `live` is `peek` filtered to `Phase::Recording`, so
  a press during transcription does not signal the model. `end` only clears a file that still names its own pid.
- `watch` — the state as JSON lines for anything drawing it outside Herdr. Each watcher binds a datagram socket in
  `$XDG_RUNTIME_DIR/<plugin id>/watchers/` (else the state dir's `watchers/`), created 0700; `session::Active` sends
  every phase change and, from the capture loop, a level (log scale, at most 20 a second) to each, non-blocking, and
  removes a socket that refuses. A phase line names the pane, and the machine when it is a saved remote one; a level
  line names neither. Watchers re-read the state files once a second, which covers a recorder that died and
  `remote.json`.
- `doctor` — one named `Check` per thing that can break, each with a remedy; exits non-zero on any `Fail`.
  `engine.device` compares the GPUs the kernel lists with the devices transcribe.cpp can compute on, so an unused GPU
  is a warning naming the missing driver or the CPU-only build.

### Environment contract

Herdr injects `HERDR_SOCKET_PATH`, `HERDR_BIN_PATH`, `HERDR_PLUGIN_CONTEXT_JSON`, `HERDR_PANE_ID`,
`HERDR_PLUGIN_CONFIG_DIR` and `HERDR_PLUGIN_STATE_DIR`. Every lookup treats empty as unset and falls back to the path
Herdr would have given, so the binary stays runnable outside Herdr — the tab bar chip runs exactly that way.
`HERDR_CONFIG_PATH` overrides the user config location. The model server's socket and the watchers' live under
`XDG_RUNTIME_DIR`.

## Rules

- **Self-sufficient.** No external server, script, font or runtime the user has to install. The only programs this
  binary starts are itself, and - when a saved machine is selected - `ssh` and the Herdr CLI, both of which Herdr's
  own remote support already requires. It assumes no particular terminal, theme or dotfiles.
- **Nothing personal or work-related in this repository.** The public identity this project is published under is the
  exception and the whole of it: the owner name in `LICENSE`, and the GitHub handle in the plugin id, URLs and the
  commit identity. Everything else stays out — employer, colleagues, hostnames, addresses, home directory paths,
  machine names, credentials — in code, comments, fixtures and commit messages alike. The git identity is repo-local;
  CI runs gitleaks over the tree and the full history.
- **Build dependencies are user dependencies.** `herdr plugin install` compiles on the user's machine, so anything the
  build needs belongs in the requirements table in `docs/install.md`.
- **Herdr colours nothing for a plugin.** A tab bar segment is text with no style, and the API exposes no colour
  anywhere, so the chip always takes the tab bar's own colour.

`docs/` holds the user guides the README links to - install, usage, configuration, troubleshooting - and
`remote-delivery.md`, the remote design as built; a new setting goes in `configuration.md`'s "Every setting".
`skills/herdr-dictate/` is the Agent Skill a coding agent follows to install, update and troubleshoot the plugin; its
commands are the user-facing CLI, so a renamed subcommand or flag is changed there too. `assets/` holds what the
README embeds and `.github/` what GitHub reads; the tooling that produces
both lives in `scripts/demo/`, which rebuilds `assets/demo.gif` and `.github/social-preview.png`
from nothing in one command.

## Deploy

Commit and push first, then make it live:

```sh
scripts/check.sh
git commit && git push
scripts/deploy.sh
```

`deploy.sh` refuses a dirty tree and unpushed commits, so what runs is what is on the branch. It builds with the GPU
backend when the toolchain allows, re-registers the plugin, stops the resident server so it reloads, and ends with
`doctor`.

Verifying without a microphone:

- `doctor` names every dependency and fails on any it cannot satisfy. `plugin.registration` catches a Herdr running a
  different build from the tree being edited.
- `herdr plugin log list --plugin abhishekrana.dictate` is every invocation Herdr made, with exit status.
- `herdr plugin action invoke abhishekrana.dictate.doctor` exercises the path an action really takes.
- `toggle --from-wav FILE` runs a whole dictation from a 16 kHz mono WAV in real time. Point `HERDR_SOCKET_PATH` at a
  stub that answers every request, and the scratch directories below, to see what would be typed and when.
- `transcribe FILE` from a build that is not the live one: point `HERDR_PLUGIN_CONFIG_DIR`, `HERDR_PLUGIN_STATE_DIR`
  and `XDG_RUNTIME_DIR` at scratch directories. Otherwise it reads the live config and hands the clip to the live
  model server, so the build under test never runs. Keep the scratch runtime path short: a Unix socket path is
  limited to 108 bytes. A microphone under a scratch `XDG_RUNTIME_DIR` also needs
  `PIPEWIRE_RUNTIME_DIR=/run/user/$(id -u)`, or ALSA's PipeWire plugin cannot reach the sound server.

Development registers the working tree; a release is consumed with `herdr plugin install abhishekrana/herdr-dictate`.
The two are mutually exclusive — unlink before installing.

## Cutting a release

Run in order, stop at the first failure.

1. **Preconditions.** `git status --porcelain` empty, `git fetch && git rev-list --count origin/main..main` is `0`.
2. **Gate.** `scripts/check.sh` passes with **nothing skipped**. A skip means a missing tool — install it rather than
   release unverified.
3. **CI green on `HEAD`.** Local success is not evidence. A cancelled run is not a pass; pushes cancel each other's.
   ```sh
   curl -s "https://api.github.com/repos/abhishekrana/herdr-dictate/actions/runs?head_sha=$(git rev-parse HEAD)" \
     | jq -r '.workflow_runs[] | "\(.name) \(.status)/\(.conclusion)"'
   ```
4. **Version.** `git tag --list 'v*' --sort=-v:refname | head -1` is the previous one. SemVer; on `0.x` a breaking
   change bumps the minor.
5. **Prepare.** `scripts/release.sh vX.Y.Z` sets both manifests and regenerates `CHANGELOG.md`.
6. **Review.** `git diff` — the changelog names every user-visible change, both manifests carry the new version.
7. **Commit and push.** `git commit -am "chore(release): vX.Y.Z" && git push`
8. **CI green on the release commit.** Repeat step 3, so the tag names a commit the runner has already passed.
9. **Tag.** `git tag -a vX.Y.Z -m "herdr-dictate X.Y.Z" && git push origin vX.Y.Z`
10. **Watch.** `gh run watch` — the tag triggers `release.yml`, which re-runs the gate, builds with `--features
    vulkan`, and publishes the tarball, its checksum and a provenance attestation.
11. **Verify.** `gh release view vX.Y.Z`, and `gh attestation verify <tarball> --repo abhishekrana/herdr-dictate`.

On failure, fix forward and cut the next patch. **A published tag is never moved or deleted** — installs resolve their
download by version.

## Conventions

- `#![forbid(unsafe_code)]`. Library errors are the `Error` enum in `lib.rs`; `main.rs` uses `anyhow` with context.
- Failures that cost only a nicety (an indicator, a reload, a server spawn) are logged and swallowed; only a lost
  transcript is an error. An indicator's are warnings, because a dictation that shows nothing reads as a dead key.
- Tests are inline `#[cfg(test)] mod tests`. Do not add integration tests needing a microphone or a Herdr server.
- Conventional Commits: `feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `build` reach `CHANGELOG.md`, and other
  `chore` commits as Maintenance; `ci` and `chore(release)` are filtered out.
- `Cargo.toml` and `herdr-plugin.toml` both carry the version and CI fails if they disagree.
- Three toolchain versions, deliberately distinct: `rust-version` in `Cargo.toml` is the floor users must have and is
  gated in CI; `RUST_VERSION` in `scripts/versions.env` is what lints run under, so a new clippy is adopted on
  purpose; builds and tests use whatever stable is installed. There is deliberately no `rust-toolchain.toml`.
- Adding a subcommand means a `Command` variant, a function in `main.rs`, and — if Herdr should expose it — an entry
  in `herdr-plugin.toml`.
