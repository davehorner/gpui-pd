// Replay automation on the current editor-demo patch.
pd.start();
pd.scheduleMessage(0, "js-demo-gate", "float", [1]);
const notes = [220, 277.18, 329.63, 440, 392, 329.63, 293.66, 246.94, 220, 440, 349.23, 261.63, 329.63, 293.66, 220];
for (let second = 0; second < 15; second++) {
  pd.scheduleMessage(second * 1000, "js-demo-frequency", "float", [notes[second]]);
  pd.scheduleMessage(second * 1000, "js-demo-trigger", "bang");
}
pd.scheduleMessage(15000, "js-demo-frequency", "float", [220]);
pd.scheduleMessage(15000, "js-demo-gate", "float", [0]);
pd.print("Editor demo: 15 seconds of frequency and trigger automation, then silence.");
