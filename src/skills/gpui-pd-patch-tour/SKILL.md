---
name: gpui-pd-patch-tour
description: Tour the current Pure Data document when the user asks "Show me around", what is interactive, or how to use this patch. Explain and reveal its controls with the virtual pointer; browse lessons only when explicitly requested.
---

# Tour the current patch

"Show me around" refers to the currently open Pd document. Keep that document selected. A lesson/catalog tour requires an explicit request to browse lessons or other documents; this shortcut alone does not authorize that navigation.

Inspect title, source/current, controls, canvas-view and a canvas screenshot. Identify the document's extent and actual interactive elements, including message boxes, bang triggers, toggles, sliders, number/symbol/list inputs, keyboards, arrays, and graph-on-parent controls. Distinguish those from comments, ordinary processing objects and subpatch/abstraction entry points. Explain labels, initial state, and connections from evidence; do not assume every box is clickable.

Start with a brief overview of this patch. Preserve the current zoom throughout a tour. Reveal the full document in readable sections by smoothly panning with canvas-space agent-pointer targets as you explain each region. Do not fit, unfit, reset, home or zoom as a tour shortcut, including at the end. Cover offscreen content in both axes. Use source/current coordinates and stable controls IDs, never guessed screen positions. Fit is an explicit user action, not an automatic part of Show me around. If the user separately requests a tour zoom/fit change, show the menu interaction with the virtual pointer before making it; otherwise keep panning at the existing scale.

For every region, check agent-pointer state and canvas/window screenshots to verify that the reader can see both the target and its context. If the dock obscures them, close or resize it and retry. Do not mistake an absent pointer for an obstruction. Keep the pointer unpressed during a descriptive tour. Explain what a control would do without changing values, starting audio or editing the patch; activate controls only when the user also asks for a demonstration. Inspect the resulting console/meters when demonstrating and report evidence rather than claiming to hear sound.

Finish with a short guide to the main entry controls and any relevant warnings or unknowns. Clear the pointer and leave the final section visible at the same zoom; do not jump back to the top. Preserve the patch source, document identity, and control values during a descriptive tour. Stop immediately on cancellation.


## Synchronized read aloud

Read the speech state supplied with the live context. For each tour region, use `narrate` with plain explanation text and its canvas x/y coordinates. It reveals and points at that region first, then speaks using the enabled device voice, and waits for speech completion before returning. It also adds the explanation to the chat; do not duplicate it as separate commentary. Keep the pointer at that control throughout its narration. Use short region-sized explanations, never one long narration followed by unrelated pointer movement. The same tool works silently when Read aloud is off. Do not enable speech without the user opting in. Stop cancels speech, movement and the remaining tour; the active virtual-pointer status button is also Stop. External MCP clients set the pointer, use narrate, and poll speech until speaking is false before moving again.


## Referenced objects and live source

Pass `objects: [current canvas node indices]` on narrate calls when referring to a group or a specific named object. The host highlights those actual objects with translucent yellow and displays their exact live Pd source records with line numbers, including connections between the referenced nodes. For a GOP child use agent-reference with its stable control ID; runtime-only control source is labeled rather than given an invented file line number. Inspect the returned reference state to confirm the highlighted targets and source records. These are live Source-tab line numbers, not a claim about the original upstream file. The source snippets are also retained in the chat transcript. The highlight is separate from Pd selection and does not activate controls. Stop clears references and pending cable previews.

## Recorded assists

A recorded tour must preserve device narration, yellow references and source lines, pointer motion, and the assistant transcript. Test those together during replay; do not substitute a silent object-creation test. Use assist record before the tour and export afterward. Report media export separately from timeline replay.
