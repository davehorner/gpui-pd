import { View, div } from 'gpui-kit';
import { v_flex } from 'gpui-base';
import { Button } from 'gpui-component';
import { command } from 'pd';

export default class PdScripts extends View {
  init() { this.result = 'JavaScript tools · GPUI Shell'; }
  render(cx) {
    return v_flex().gap(8).p(12)
      .child(div().child(this.result))
      .child(Button.new('add-oscillator').label('Add oscillator').on_click((_event,cx) => {
        command('add', JSON.stringify({kind:'obj',text:'osc~ 440',x:360,y:180}));
        this.result = 'Added osc~ 440'; cx.notify();
      }))
      .child(Button.new('inspect').label('Inspect patch').on_click((_event,cx) => {
        const patch = JSON.parse(command('snapshot',''));
        this.result = `${patch.nodes.length} objects · ${patch.wires.length} connections`; cx.notify();
      }));
  }
}
