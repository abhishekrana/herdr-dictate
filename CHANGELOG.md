# Changelog

Notable changes, in [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) spirit and versioned with
[SemVer](https://semver.org/).

## [0.6.1] - 2026-12-15

### Build

- Retry apt downloads in install-deps.sh (c6c7110)

### Fixed

- Keep the tab bar chip working through plugin updates (e5767da)

## [0.6.0] - 2026-12-15

### Added

- Bind a desktop-wide key to dictation, opt-in (cd88057)
- **setup**: Fetch the model and run doctor after binding the keys (aff2a7e)
- **doctor**: Say whether the model runs on the GPU (f412bca)
- Fetch the model ahead of the first dictation, and report it in doctor (1cb950e)

### Build

- Install the GPU driver with the build deps, and say which build was installed (efd9b91)
- **deps**: Bump lockfile past RUSTSEC-2026-0381, 0382, 0486, 0649, 0650, 0659 (42059b1)

### Documentation

- Say where the build choice shows, and which doctor warnings an agent can expect (1c5c80c)
- Match the guides, the skill and the design notes to the code (41fb00a)
- Point an agent at the install skill by its raw URL (6bd9e01)
- A short README, with the details in linked guides (b14db3b)
- The skill runs the plugin's own commands, preferring the GPU build (014323a)
- An Agent Skill that installs, updates and troubleshoots the plugin (ff7b7c0)
- Note plugin update, and why remote delivery keeps its own ssh path (e620c2b)

### Fixed

- **install**: Keep only a release build that runs here, and let a release be proved first (9221ad0)
- Refuse to install on macOS and Windows, saying why (656fcf3)
- **release**: Build the release binary for x86-64-v3, not the runner's CPU (119d7f3)
- **model**: Cache models in the plugin's state directory outside Herdr too (a7747ef)

## [0.5.0] - 2026-10-17

### Added

- **watch**: Name the pane, and its saved machine, on every phase line (09a2a2d)
- **watch**: Stream the dictation phase and microphone level as JSON lines (90fd7bd)

### Build

- **deps**: Bump rustls to 0.23.46 for RUSTSEC-2026-0349 (45667ef)

### Fixed

- **watch**: Keep the watcher sockets in the runtime directory, private to the user (680d9d2)

## [0.4.0] - 2026-10-13

### Added

- **live**: A live dictation starts the model server rather than typing whole (b5c2b8c)
- **silence**: A recording may run for ten minutes (126e826)
- Dictation is typed at each pause while the user is still talking (b055007)
- **sink**: Submit presses Enter on words already typed (44f7143)
- **chunk**: A Chunker closes chunks at the speaker's pauses (e0e18e3)
- **capture**: Toggle --from-wav drives a dictation from a file instead of the microphone (49b8662)

### Fixed

- **settings**: An infinite or NaN duration in the config no longer panics (b25e827)
- **audio**: Loudness ignores a microphone's DC offset (248163a)

## [0.3.0] - 2026-10-11

### Added

- Language = "auto" detects the language, and replacements keep their spelling (523062d)
- Parakeet-ultra is the default model (7b11d56)
- A replacement table rewrites words the model keeps getting wrong (63ff2cb)
- Transcribe.cpp runs the models, in place of whisper.cpp (50bee3c)

### Documentation

- A test build's transcribe stays away from the live model server (dbbb482)

### Fixed

- Speech whisper collapses to a lone dash is recovered (4d33128)

## [0.2.1] - 2026-09-24

### Added

- A remote host shows the dictation, and the log says what was heard (7d03b02)

### Build

- Rustls 0.23.45 for RUSTSEC-2026-0285 (a3cae20)

### Documentation

- Indicator failures are warnings (9542ec0)

### Fixed

- A click no longer ends a dictation, and noise types nothing (d8dd710)

## [0.2.0] - 2026-09-12

### Added

- Trace every crossing of the machine boundary (5a6e519)
- Warm the ssh connection (caa93a3)
- **doctor**: Checks for remote delivery (0755cd7)
- Deliver to the selected machine (e6af83a)
- **session**: The state file names the machine (2f23452)
- **sink**: Local and remote delivery behind one enum (1189b41)
- **remote**: Resolve a machine's target in one round trip (029be92)
- **machine**: The machine the sidebar has selected (1638f6c)
- **remote**: Ssh transport primitives (5a4399b)
- **settings**: A [remote] section (f1cb57d)

### Build

- Require Herdr 0.9.0 (156ab70)

### Changed

- **indicator**: The sink sets the cadence (4a5f814)

### Documentation

- The new modules, and the remote settings in the README (e3798ef)
- Remote delivery as built (042198b)
- Close the open questions in the remote delivery design (e870cf1)
- Design for delivering dictations to a saved SSH machine (14bac13)

## [0.1.1] - 2026-09-12

### Added

- The tab bar chip's glyphs come from config (2f45592)
- The tab bar chip turns green while recording (d58a4b9)
- Deploy the working tree, and doctor reports which build Herdr runs (4be933a)
- A dictation chip for the tab bar, and a global hotkey (7fc6340)

### Build

- Docs do not rebuild the container, and CI keeps its layers (3fb5545)
- The secret scan reads the source, not the build output (98ced1b)
- A profile for iteration, without the release optimisation (11e8bc7)
- The container caches its dependency layer (e8d5299)

### Changed

- Assets holds the demo, scripts/demo builds it (3cdbcb5)
- The chip config holds whole strings (20b59c6)

### Documentation

- Generate the social preview card with the demo (8a46bd1)
- Render the demo at 2x, and keep the frames (3e0fb42)
- Cut the README to what a new reader needs (41feade)
- A recorded demo of the whole workflow (4ec551b)
- Restructure the README and add compatibility badges (35f5b04)
- Glyph appearance is the terminal's font choice (379902f)
- What deploy means for a linked plugin (b1f171f)
- The test loop, cheapest first (c90b63c)
- Trim the comments to what the code does (2a50bce)
- A bare modifier binds as a global hotkey (c575f1d)

### Fixed

- The gate lints the demo scripts too (43ff61b)
- The chip reads the state file the recorder writes (440b9d1)

### Performance

- Drop LTO, which the C++ hot path never sees (78fe8a2)

## [0.1.0] - 2026-09-11

### Added

- Install fetches the release build, and releases carry provenance (3445e0d)
- One gate script for both local runs and CI, on latest stable deps (b28cb2a)
- One command to prepare a release, and a check that versions agree (d7a61bb)
- Release workflow, dependency verification and supply-chain checks (b956c74)
- Quantised models, and small.en-q8_0 as the default (c786e70)
- Keep the model resident between dictations (dbb9e62)
- Opt-in GPU backends, and what they are actually worth (ef183da)
- The pane shows what a dictation is doing (7af9f94)
- Toggle records, transcribes and delivers (b7e7009)
- Speech engine with a bundled whisper.cpp backend (7589495)
- Doctor reports one named check per failure (7ae7378)
- Microphone capture at 16 kHz mono (36e6c31)
- Sample conversion and silence detection (77a6dc2)
- Setup action writes the keybindings (e22eb06)
- Plugin manifest and README (c964599)
- Socket client and transcript delivery (aa1a99b)

### Build

- Allow the two permissive licences the tree actually uses (96f7559)

### Documentation

- The runbook tags only a commit CI has passed (2fcf79d)
- Trim the README to what a user needs (42c080a)
- Put the GPU choice where the reader decides, without brittle numbers (6c0cdc7)
- Correct how the plugin is set up after installing (8614a6a)
- The gate and the rules a future change could get wrong (9a7cc2e)
- Build requirements, and one GPU build for every vendor (53480df)

### Fixed

- Pin the toolchain lints run under (4aaa01f)
- Install uses the GPU wherever it can, not only from a release (b37bdc4)
- Release notes come from the pinned git-cliff (0c55d3d)
- Identify our own process by its name, not by its path (4e69287)
- Serve-stop stops the server, and tighten the audit (04ed898)
- Ask whisper.cpp for the GPU, and stop retrying low-confidence windows (ed40a60)

