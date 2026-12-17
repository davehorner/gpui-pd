# Per-document native audio routing

Each document has a separate stereo connection. Native audio uses one device
clock and 64 virtual channels for up to 32 stereo parts. Parts stay separate
through Scratch and are mixed inside Session.

```text
Drums  -> Scratch drum effects   -> Session inputs 1/2 -> master
Bass   -> Scratch bass effects  -> Session inputs 3/4 -> master
Melody -> Scratch melody effects -> Session inputs 5/6 -> master

Any document --------------------> its Session input pair (direct)
```

Actual channel assignments come from `session` routing; the example assumes
these three parts were registered in that order. Assigned channels stay stable
when selection, focus, or routes change. Arrangements save the assignments and
route destinations. Older arrangements default to per-part Scratch routing.

Scratch contains a named chain for every document: `adc~ L R` feeds a
`pd session-insert-<document>` subpatch with two `inlet~` and two `outlet~`
objects, then `dac~ L R` returns that part separately to Session. Insert effects
inside that part's subpatch. The other parts do not pass through those effects.
These are host-fed audio ports, not microphone inputs. Session has one `adc~`
pair per part and mixes them to its stereo device output. Master gain is applied
once, after mixing.

Session's **Scratch** switch on each document selects its effects path (on) or
its direct Session connection (off). A direct document is excluded from both
Scratch input and return, so Scratch effects and mute cannot affect it. If
Scratch is stopped or unavailable, routed parts bypass it. New parts add their
own chains without clearing existing Scratch work.

The coordinator can inspect and change connections using MCP `pd_command`:

```json
{"action":"session","argument":"{\"action\":\"routing\"}"}
{"action":"session","argument":"{\"action\":\"connect\",\"document\":2,\"to\":\"scratch\"}"}
{"action":"session","argument":"{\"action\":\"connect\",\"document\":2,\"to\":\"session\"}"}
```

A document worker uses `audio-route` with `{"action":"connect","to":"session"}`
or `to:"scratch"`; it can change only its own output. This is also available
through `document-command`. `action:"disconnect"` removes that document's
connection. Channel numbers in routing state are Pd's one-based numbers.

For shared transport, connect `r gpui-session-play` to local start/reset logic
and `r gpui-session-stop` to local stop/reset logic. These receiver names are
isolated by each document's Pd instance. Session starts DSP and sends the play
bang. Without explicit receivers it triggers bangs labelled PLAY/START/RUN or
sets a matching toggle to 1. Stop triggers STOP bangs and resets play toggles
before stopping DSP. Explicit receivers take precedence to prevent double fires.
Unrelated bangs remain untouched.

Use `session` with `{"action":"control","control":"start"}` for the whole
selected arrangement, and `control:"stop"` to stop. Add `key` to target a single
document. Session widgets do not re-send their saved values at startup, so
restoring an arrangement does not reapply a temporary mute.
