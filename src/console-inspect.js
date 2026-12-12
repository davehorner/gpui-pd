// Inspect the current patch without changing it.
const patch = pd.current();
pd.print(`${patch.nodes.length} objects, ${patch.wires.length} connections`);
