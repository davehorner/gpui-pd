# Autonomous song creation test

For concurrent document assistants with spoken teaching, run:

```powershell
python scripts/test-assistant-concurrent-song.py --url http://127.0.0.1:PORT/mcp --documents 3 --timeout 1200
```

The coordinator inspects tests, examples and help, then delegates drums, bass
and melody to independent document sessions. Workers explain signal flow using
their own document voices and visible pointers. The test samples worker status
and speech: it requires all requested workers to overlap, complete, and produce
observable speech and pointer movement during speech. Every worker document must contain the run marker, connected
objects, and Verse/Chorus/Outro labels. This verifies concurrency and speech
activity; the quality of explanations and music still needs human review.
Results are written to `target/assistant-concurrent-song-result.json`. The test
restores preferences afterward and leaves the in-memory composition available.
It requires an idle assistant and changes document selection in the disposable
desktop. No patch files are saved automatically.

Embedded `narrate` now starts document speech and returns so relevant pointer
movement and editing can continue during an explanation. A subsequent narration
waits for that document's preceding passage before starting. Descriptive tours
can pass `wait:true` to hold position until the passage ends. Each worker waits
for its final passage before reporting completion; global Stop cancels playback.

`scripts/test-assistant-autonomy.py` triggers the native embedded assistant to
operate the application itself. It requires a desktop built with `mcp`, a live
MCP endpoint, and a working Codex sign-in. Use a disposable editor instance.
This is a live model integration test; it consumes model usage and can fail if
catalog sources, the model backend, or the desktop are unavailable.

```powershell
$env:GPUI_PD_MCP_PORT = '0'
$env:GPUI_PD_MCP_INFO_FILE = "$PWD/target/autonomy-mcp-runtime.json"
cargo run --features shell-bindings,ext-else,ext-cyclone,mcp --bin gpui-pd
# In another terminal, use the URL written to the endpoint file:
python scripts/test-assistant-autonomy.py --url http://127.0.0.1:PORT/mcp --timeout 600
```

Running the command triggers song creation. To arm it for an external event,
add `--trigger-file target/create-song.trigger` and then create that file.
An existing file triggers immediately; the test does not delete it.

The assistant chooses source material from tests, examples, and help files,
then builds a short original song in Scratch with a verse, chorus, and outro.
It is asked to sequence all sections, audition the song, inspect audio and
console feedback, and stop playback. Existing documents and scratch content
are to be preserved, and no patch files are saved automatically.

The test asserts assistant completion, visible object creation and wiring,
control interaction, a unique run marker, and section labels. The JSON report
at `target/assistant-autonomy-result.json` includes the conversation and assist
timeline for reviewing source choices and musical behavior. These assertions
do not establish musical quality or prove that each section sounds different;
review the assistant's reported playback observations and audition the result.
