# Troubleshooting

Start with these two:

```sh
herdr plugin action invoke abhishekrana.dictate.doctor
herdr plugin log list --plugin abhishekrana.dictate
```

`doctor` names each dependency, what it found, and under anything not `ok` a `->` line with the fix. The log holds
every invocation Herdr made, with its exit status and output.

| symptom                                    | where to look                                                                    |
| ------------------------------------------ | -------------------------------------------------------------------------------- |
| the key does nothing                       | `config.bindings` in doctor; no log entry means Herdr never ran the action       |
| transcription is slow                      | `engine.device` in doctor: a GPU the model cannot use names its fix              |
| the recording never stops on its own       | `audio.level` in doctor: the room is louder than `threshold`, so raise it        |
| `no speech` in the log                     | the `loudest` value; see below                                                   |
| words went missing                         | `undelivered.txt` in the plugin's state directory                                |
| a saved machine's pane gets nothing        | the `remote.*` checks; `ssh -o BatchMode=yes <host> true` must not prompt        |
| the model server misbehaves                | `server.log` in the plugin's state directory, emptied each time a server starts  |

The plugin's state directory is `~/.local/state/herdr/plugins/abhishekrana.dictate/`.

`doctor` listens briefly to compare the room against the speech threshold. If the room is louder than `threshold`, a
recording never hears silence, so it will not stop on its own until you raise that number.

Each dictation logs a `recorded` line: its length, what stopped it, and its loudest moment against `threshold`, and
with live typing a `chunk` line per chunk with its length and how long the model took. A `no speech` that follows a
loudness well under `threshold` is a quiet or wrong microphone. One well over it is sound the model heard as no words;
with a Whisper model, `whisper heard no words` shows what it made of it.

`HERDR_DICTATE_LOG=debug` raises the log level. At the default level the log never carries what you said.
