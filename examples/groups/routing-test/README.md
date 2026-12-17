# Independent Routing Test Group

Open `Group/pd-group.json` or `Independent Routing Test.pd-group.zip` with
**Open Group**, then press **Session → Master Play**. The three vanilla Pd parts
play a quiet 16-second song: Verse 0–6s, Chorus 6–12s, Outro 12–16s, then stop.

| Part | Scratch effect | Default connection |
|---|---|---|
| Drums | 60 Hz high-pass | Through Scratch |
| Bass | 350 Hz low-pass and 0.65 gain | Through Scratch |
| Melody | 180/260 ms stereo echoes | Direct to Session |

Scratch has a separate named stereo effects subpatch for each part, with real
`inlet~`/`outlet~` connections. Session's **Scratch** switch controls each part
independently. Enable it for Melody to hear the echoes; turn it off to return
that document directly to Session. Inspect `session` routing for the channel
numbers; no parts are summed before their effects.

Scratch and Session are generated starting points and remain editable Pd
documents. This example deliberately edits both. **Save Group** preserves those
edits as differences from their generated bases, alongside the three musical
parts. Adding a Group part extends their ports and controls without replacing
existing effect chains or custom notes. They are included automatically and
do not count as additional musical Group instances.

The `patches/` directory contains readable source copies from example creation.
The live editable Group is stored in `Group/pd-group.json` and its content-addressed
`assets/`; later in-app saves update that Group. The ZIP is a portable snapshot.
No audio samples or external Pd libraries are required.

`verification.json` records the playback levels and checks for all three
sections, archive reopening, and preservation of generated-document edits when
a fourth part is temporarily added. The example is left with its original
three parts, stopped and ready for Master Play.

To regenerate and verify in a disposable updated desktop (this replaces that
instance's open Group):

```powershell
python examples/groups/routing-test/build.py --url http://127.0.0.1:PORT/mcp
```

Optional assistant prompt: “Show the document overview, then delegate three
workers to explain and improve one part each. Keep their pointers moving while
they speak. Preserve the edited Scratch and Session documents, demonstrate the
Melody direct/effects switch, and verify the verse, chorus and outro.”
