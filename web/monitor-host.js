// Access the existing host; never create a second audio engine.
export function readEditorLevels(){return globalThis.pdHost?.levels?.()??new Float32Array([0,0,-100,-100,-100,-100,1]);}
export function setEditorMute(value){globalThis.pdHost?.mute?.(value);}
export function setEditorVolume(value){globalThis.pdHost?.volume?.(value);}
