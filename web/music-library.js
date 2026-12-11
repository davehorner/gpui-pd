export function startupMessages(example,document){
  return example.startup.flatMap(action=>{
    const nodes=document.nodes.filter(node=>node.parent===0&&node.kind===action.kind&&(node.text===action.text||node.text.startsWith(action.text+' ')));
    if(!nodes.length||nodes.some(node=>!(node.flags&1)))throw new Error(`Missing playable control: ${action.text}`);
    return (action.all?nodes:nodes.slice(0,1)).map(node=>({type:'message',receiver:`__gpui_in_${node.id}`,selector:action.selector,values:action.values}));
  });
}
