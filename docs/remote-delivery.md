# Remote delivery

Dictating into a pane on a saved SSH machine. The microphone, model and GPU stay on the client; only the transcript
crosses.

## Problem

A dictation resolves the focused pane from local context and writes it through the local socket. When a saved machine
is selected, the key is still handled by the client, which runs the local plugin against the local server, so the
words land locally. Selecting a machine retargets nothing: the local server's focused pane is unchanged by it.

## Why not in-band

Verified against Herdr 0.9.0, and again against 0.9.5:

- The socket API is single-server. Nothing in its schema addresses another machine. Pane ids are meaningful only to
  the server that issued them. Since 0.9.1 the CLI can forward a command to a saved machine; see
  [Herdr's machine forwarding](#herdrs-machine-forwarding).
- Herdr does not copy plugins or executables onto SSH hosts. Plugins advertised by the selected server run there,
  which for dictation is the machine without a microphone.
- There is no client-side input injection. The input routing that follows selection is the terminal path, which has
  no API surface.

Delivery therefore leaves the process over SSH, the way Herdr reaches its own remote servers.

## Options

Measured against a host at 22.8 ms round-trip; the local socket is today's baseline.

| Option                                       | Per delivery | Needs on the remote  | Outcome    |
| -------------------------------------------- | ------------ | -------------------- | ---------- |
| Local socket (today)                         | 0.13 ms      | -                    | -          |
| Plugin installed remotely                    | -            | microphone, model    | Rejected   |
| Client-side input routing                    | -            | -                    | Rejected   |
| SSH exec driving the remote CLI              | 61 ms        | nothing new          | **Chosen** |
| Persistent stdio bridge to the remote socket | 23 ms        | this binary          | Rejected   |
| `ssh -L` socket forward                      | 23 ms        | streamlocal or socat | Rejected   |

The first two are impossible rather than slow. The remote spawn is not the cost - driving the remote CLI measured
61.6 ms against 61.4 ms for a bare remote `true` - so the overhead is SSH exec channel setup.

### Herdr's machine forwarding

Herdr 0.9.1 added `herdr --machine <label-or-id> <command>`, which sends one API request to a saved machine's
session over SSH. It handles what this design does by hand - the remote binary's path, the session name, the SSH
options - but it does not replace that design, for three reasons:

- **Latency.** Measured on Herdr 0.9.5 against a host where a multiplexed `ssh host true` takes 10 ms, each of
  three forwarded calls in a row took 300 ms.
- **One request per call.** Checking the pane's occupant and delivering become two calls, about 600 ms, with a gap
  between them in which the agent can exit. The SSH script does both in one invocation.
- **API only.** It cannot write `remote.json` on the host, which the remote indicator needs.

## Decision

Drive the remote Herdr CLI over SSH exec, resolving the target from scratch every dictation.

The deciding property is statelessness, not speed. A held-open bridge owns reconnect, health, backoff and teardown,
and caches a view that goes stale when the remote server restarts. Re-resolving has none of that: a dropped
connection leaves nothing to recover.

A warm channel is an optimisation, never a dependency - the rule this codebase already applies to the model server.
Warm, a delivery costs about 61 ms and a latch about 79 ms; cold, about 512 ms each. All are invisible against
seconds of speech and transcription. Only a cold connect on the keypress path is perceptible, so the channel is
warmed from a startup hook and held with `ControlPersist`, and its loss degrades latency rather than failing the
dictation.

## Resolving

Per dictation, nothing cached:

1. `herdr machine list --json` on the client. The entry with `selected` true gives the SSH target and the profile's
   session name. This tracks the sidebar live, so it is the only source of truth for which machine is meant.
2. One invocation on that machine returning everything the latch needs: the snapshot's `focused_pane_id` and the
   agent list.

The remote half must be a single invocation. Each SSH exec channel costs a round trip or three, so the same three
queries issued separately measured 1550 ms cold against 76 ms batched and warm.

Two details the remote half depends on:

- **Sessions have separate sockets.** A profile may name a session other than the default, and a bare CLI call hits
  the default one. `herdr --session <name>` selects it, so every remote call carries that flag. A name with no server
  behind it reports `server_not_running` rather than answering for the wrong session.
- **The remote binary needs an absolute path.** It commonly lives under the user's home, which a non-interactive
  shell does not have on PATH, so a bare `herdr` fails. The resolve looks in the usual places each time, and
  `[remote.machines."<id>"] herdr` names it where they miss.

With no machine selected, this collapses to the existing local path.

## Delivering

An agent pane takes `herdr agent prompt <name>`: it submits text and Enter as one operation honouring bracketed
paste, and refuses with `agent_blocked` at an approval dialog, so a transcript is never typed into a prompt as stray
keys. Target it by pane id: an agent started by hand carries no name at all, and agent commands accept the pane
that hosts one.

Anything else takes `herdr pane send-text`, then `herdr pane send-keys <pane> enter` when submitting.

**Re-verify the occupant before submitting.** An agent that exits leaves its pane alive at a shell prompt. Submitting
a transcript into that pane would execute it as a command. If the occupant changed between latch and delivery,
deliver the text without Enter, or refuse.

Both verbs take the text as argv, so quoting is the hazard. The remote command is a fixed `/bin/sh -s` reading its
script from stdin, and every value interpolated into that script - transcript, pane, session, binary path - is
single-quoted. Pinning the interpreter is what makes the quoting provable: `ssh host cmd args...` joins argv and
hands the result to the remote login shell, whose rules differ.

## Indicator

The recording indicator is a pane label with a TTL, refreshed for the duration of the recording, so a remote target
means a round trip every few seconds while the user speaks. Set it on the remote pane, best effort. Failures are
logged as warnings and swallowed, since a dictation that shows nothing reads as a dead key; recording never blocks on
it.

## Failure handling

Never fall back to local delivery. A selected machine that is disabled or unreachable fails the latch visibly.
Silently delivering locally would reproduce the bug this design exists to fix - words landing on the wrong machine.

## Latching and disconnects

The target is latched at record start and never recomputed, as the local pane is today - `(target, pane)` rather than
`pane`. The resolve round trips overlap with speech, so they cost nothing perceptible.

`focused_pane_id` is last known rather than live: a server with no client attached still reports one. That is safe
because it is only consulted while that machine is selected, and worth stating so it is not trusted elsewhere.

The remote server owns the panes and their agents, which survive the client disconnecting and the SSH dropping; pane
ids stay valid because that server does not restart. If it does, ids are not reused, so a stale target fails visibly
rather than delivering into an unrelated pane. If the connection dies between latch and delivery, reconnect and
deliver to the latched target.

## SSH options

Herdr's own, rather than a new set:

```
-T -o BatchMode=yes -o NumberOfPasswordPrompts=0 -o StrictHostKeyChecking=yes
-o ConnectTimeout=10 -o ConnectionAttempts=1 -o ServerAliveInterval=15 -o ServerAliveCountMax=4
-S <control-path> -o ControlMaster=auto -o ControlPersist=<control_persist_secs>
```

`control_persist_secs` is 300 by default; 0 turns sharing off.

Non-interactive key auth is a precondition; a passphrased key needs an agent.

## Doctor

- `remote.machine`: which machine is selected, if any.
- `remote.ssh`: `ssh -o BatchMode=yes <target> true` succeeds without a prompt.
- `remote.herdr`: the remote Herdr binary resolves to an absolute path.
- `remote.session`: the pane a dictation would land in, and whether an agent holds it.
- `remote.control`: the shared ssh connection is usable.

## Non-goals

Standalone `herdr --remote`, where plugin actions come from the remote server, which has no copy of this plugin.
Saved machines are the supported topology.

Words still being decoded. Live typing delivers each chunk once it is transcribed, one message per chunk; finer
streaming would change only the transport.

## Accepted trade-off

Focus is per-server, not per-client. With two clients attached to one remote session, the last to focus wins, and
`focused_pane_id` may name a pane another client is driving. Agent panes and shells alike are targeted by pane id, so
last-focus-wins is accepted for both.
