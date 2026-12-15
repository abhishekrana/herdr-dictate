# Configuration

- [The common settings](#the-common-settings)
- [Models](#models)
- [Fixing a word the model gets wrong](#fixing-a-word-the-model-gets-wrong)
- [Every setting](#every-setting)

Everything is optional. The file is `config.toml` in the directory `herdr plugin config-dir abhishekrana.dictate`
prints; a misspelt key is an error rather than silently ignored.

## The common settings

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

## Models

Models download during setup, or on first use, and are checked against a known hash. The default, `parakeet-ultra`,
is 740 MB: [Moondream's post-trained Parakeet](https://huggingface.co/moondream/parakeet-ultra)
(CC-BY-4.0), in [the Q8_0 GGUF build](https://huggingface.co/handy-computer/parakeet-ultra-gguf). Its wait after you
stop talking grows with what you said: on an integrated GPU a short command came back in about 0.2 s and a sentence in
0.4 s, where `small.en-q8_0` took about a second either way. On silence and noise it writes nothing.

The Whisper models take a `prompt` that biases their vocabulary. `small.en-q8_0` is 264 MB; `tiny.en` is 78 MB and
noticeably worse. A `q8_0` model is a compressed build of the same size class: half the download, faster, and no
accuracy difference observed.

## Fixing a word the model gets wrong

Parakeet takes no prompt, so a term it hears wrong is fixed with a replacement instead. Each `[[engine.replace]]`
entry rewrites `from` to `to` wherever `from` is a whole word or phrase. A lowercase `from` matches any casing; one with
a capital matches only as written, so `Herder` leaves the ordinary word alone. A match at a sentence start keeps its
capital. Add an entry when a term comes out wrong, with `from` spelt the way the model wrote it.

## Every setting

With their defaults:

```toml
[engine]
kind = "bundled"             # transcribe.cpp, compiled in; the only engine
language = "en"              # or "auto" to detect it
threads = 0                  # CPU threads; 0 lets transcribe.cpp choose, at most 8
# prompt = "Terms: worktree, kubectl, herdr."   # Whisper models only, biasing the vocabulary; no default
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
ssh = "ssh"                  # the local ssh client
herdr = ""                   # the local herdr binary; empty finds it
connect_timeout_secs = 10
control_persist_secs = 300   # how long a shared ssh connection outlives its last use; 0 to reconnect every time
timeout_secs = 20            # the longest one remote call may take, for a host that accepts and stalls

[remote.machines."<id or label from herdr machine list>"]
herdr = "/abs/path/to/herdr" # only when that machine keeps herdr somewhere discovery misses
```

`name`, `path` and `url` are alternatives; set exactly one.
