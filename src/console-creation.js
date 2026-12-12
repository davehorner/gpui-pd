// Delete the creation bang. Its label belongs to the same Pd GUI object.
const creation = pd.current().nodes.findIndex(node => node.text.includes('gpui-js-creation'));
if (creation < 0) throw new Error('No js creation trigger in this patch');
pd.select([creation]);
pd.delete();
pd.print('Deleted js creation and its label. Creating the connected demo.');
