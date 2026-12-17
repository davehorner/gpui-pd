---
name: gpui-pd-visible-editing
description: Create or change a live Pure Data patch through the assistant while showing every object edit and cable connection on screen with the virtual pointer.
---

# Visible patch editing

Inspect the current source, objects, controls and screenshot before editing. A request to create a new patch authorizes `new` for an empty in-memory document; a request to modify the current patch keeps that document. Use add for each object, edit-object for a single object's text, select plus delete for one object at a time, and connect/disconnect for cables. Do not replace source, load a complete prebuilt patch, use JavaScript to bypass the editing tools, or batch hidden structural changes. Never save or overwrite upstream help files unless requested.

The host places the pointer at the actual edited object and shows its yellow reference and source record. For connect/disconnect it measures the real outlet and inlet, animates a pressed pointer between them with a temporary cable, and commits only after reaching the visible destination. Do not simulate this with narration about a connection after silently creating it. Use the measured tool behavior, not guessed port coordinates. Verify the current graph and relevant source records after changes. Use narration to explain important steps and the code lines shown; do not read large Pd listings aloud.

Whole-source replacement is rejected for assistant editing. If it is rejected, continue with the visible object and connection tools instead of trying another bulk-loading path. User edits made directly in the Source tab remain supported. Undo/redo are available for requested history operations. Stop cancels pending animations and leaves any uncommitted cable absent; already completed changes remain available to undo.

External MCP clients using the low-level pd_command API must perform the same visible workflow explicitly: query wire-geometry, set agent-wire, animate the pressed agent-pointer outlet-to-inlet, then connect/disconnect and clear the preview. The embedded pd_editor assistant tool performs that sequence automatically. Low-level scripting APIs remain programmatic.

After visible edits, check the Pd console and acknowledge new runtime errors in the explanation. A successful editor command can still produce an engine error. Do not claim success until diagnostics have been checked. Comment commas must be stored using Pd escaping; do not add fake canvas methods to handle words accidentally interpreted as selectors. Error overlays float over the bottom of the document; use console state geometry and keep the virtual pointer above that occlusion.

Parallel batches may perform independent incremental edits in different visible documents using document pane keys, with one pointer per document and the configured concurrency limit. They must use the same visible add/connect/interact behavior as sequential editing, never bulk source replacement. Same-document operations are serialized. Workspace navigation remains coordinated; edits may continue while document speech plays.

Document narration is independent: each document owns a voice, speech generation, playback, pointer and highlights. Workers may use narrate concurrently; narrate starts speech and returns so the worker can continue relevant pointer movement and incremental edits while explaining how they work. The next narration waits for the previous speech in that document; use wait:true for a descriptive tour that must hold position. Keep movement and references related to the current explanation. Never use speech enabled or stop-all from a worker; the coordinator owns global voice preferences and global Stop. A global Stop cancels every voice, pending synthesis, pointer and model worker.
