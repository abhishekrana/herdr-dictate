# Using herdr-dictate

- [Dictating](#dictating)
- [Live typing](#live-typing)
- [Actions](#actions)
- [Desktop key](#desktop-key)
- [Status chip](#status-chip)
- [Watching from elsewhere](#watching-from-elsewhere)
- [Saved machines](#saved-machines)

## Dictating

Press the key, speak, then press it again. Or stop talking: a couple of seconds of silence ends the recording on its
own. The words go to the pane that had focus when you started, even if you move away while speaking.

## Live typing

The words are typed while you speak. Each time you pause for most of a second after five seconds or more of speech,
what you said so far is transcribed and typed, so when you stop only the last few seconds are left, and they arrive
in about a tenth of a second. Short passes are also more accurate than one long one: on recorded dictations of 35 s to
160 s, live typing made 7% word errors where one pass over the whole recording made 10%. A pause inside a sentence can
end it with a full stop.

Live typing runs on the model server. A dictation that finds none starts it as recording begins, and its first words
wait for the model to load. With `[server]` off, words are typed whole when you stop. `toggle-chunking` turns live
typing off and on again; it stays as set across restarts, and a dictation already running keeps the mode it began in.

## Actions

| action            | key              | what it does                                         |
| ----------------- | ---------------- | ---------------------------------------------------- |
| `toggle`          | `prefix+v`       | start recording, or stop and insert the transcript   |
| `toggle-send`     | `prefix+shift+v` | the same, then press Enter once the transcript lands |
| `toggle-chunking` | `prefix+alt+v`   | turn live typing off or on; a toast says which       |
| `doctor`          |                  | check every dependency and say what to do about it   |

Any of them runs from a shell too: `herdr plugin action invoke abhishekrana.dictate.toggle-send`.

## Desktop key

Herdr's keys work while Herdr has focus. A desktop-wide key starts and stops a dictation whichever window has focus, and
submits the words once they land. `scripts/desktop-key.sh`, in [the plugin's
directory](install.md#the-plugins-own-commands), binds one on GNOME. Nothing is bound until you name the key: `copilot`
for the Copilot key, or any key in GNOME's notation:

```sh
scripts/desktop-key.sh copilot       # the Copilot key
scripts/desktop-key.sh Pause         # any other key
scripts/desktop-key.sh --test        # press the key within 30 seconds: says whether it arrived
scripts/desktop-key.sh --status      # what is bound
scripts/desktop-key.sh --remove      # undo
```

The Copilot key sends Shift+Super+F23, which older keyboard data names `XF86TouchpadOff` and newer data `F23`; both are
bound, so whichever this system produces fires. A key another shortcut already holds is refused, unless that shortcut
already runs dictation. `--toggle` binds the action that does not press Enter.

On another desktop the script writes nothing and prints the command to bind there:

```sh
/full/path/to/herdr plugin action invoke abhishekrana.dictate.toggle-send
```

Name `herdr` by its full path: a shortcut does not run with a login shell's `PATH`.

## Status chip

`status` prints one chip for Herdr's tab bar, so the state shows in every workspace: `○` idle, `●` recording, `◌`
while the model runs. `doctor` prints the line to paste, with your home directory in the path:

```toml
# ~/.config/herdr/config.toml, under [ui]
tab_bar_right = [
  { type = "command", command = "/home/you/.local/state/herdr/plugins/abhishekrana.dictate/herdr-dictate status", interval_seconds = 1 },
]
```

That path is a link the plugin keeps pointed at the binary Herdr runs, so the chip keeps working through updates; the
binary's own path changes with each one. `doctor` warns when the chip names a path an update would remove.

## Watching from elsewhere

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

## Saved machines

Select a machine in Herdr's sidebar and a dictation goes to the pane you are looking at there. The microphone, the
model and the GPU stay on this machine; only the transcript crosses.

The plugin runs only on the machine you are sitting at; it is never installed on the far end. It needs an `ssh`
client and non-interactive key authentication to that host: `ssh -o BatchMode=yes <host> true` must succeed without a
prompt, and a passphrased key needs `ssh-add`. Herdr puts its own binary on the host when you add the machine, and
that is the only thing required there. `doctor` reports all of it.

While a dictation runs, that pane's label says so, and `remote.json` in the host's plugin state directory
(`~/.local/state/herdr/plugins/abhishekrana.dictate/`) holds its phase, its pane and an expiry in the host's clock, for
anything there - a status line - to show:

```json
{ "phase": "recording", "pane": "w1:p2", "until": 1790176000 }
```

It is refreshed well inside that expiry and removed when the dictation ends, so a file past `until` is a dictation
that lost its connection.

A pane whose agent has exited is back at a shell prompt, so a transcript is typed there but never submitted. Turn the
whole thing off with `enabled = false` under `[remote]` in the [configuration](configuration.md). How delivery works
is in [remote-delivery.md](remote-delivery.md).
