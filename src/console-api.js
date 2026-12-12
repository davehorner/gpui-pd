(() => {
  const command = (name, argument = '') => __pdCommand(name, argument);
  const print = (...values) => __pdPrint(values.map(value => typeof value === 'string' ? value : JSON.stringify(value)).join(' '));
  globalThis.console = Object.freeze({log: print, info: print, warn: print, error: print});
  globalThis.pd = Object.freeze({
    scheduleMessage: (delay,receiver,selector,values=[]) => command("schedule-message",JSON.stringify({delay,receiver,selector,values})),
    command, print, source: () => command('source'), snapshot: () => JSON.parse(command('snapshot')), current: () => JSON.parse(command('current')),
    load: source => command('load', source), start: () => command('start'), stop: () => command('stop'),
    enter: index => command('enter', String(index)), parent: () => command('parent'), navigate: id => command('navigate', String(id)),
    add: (text, x = 300, y = 150, kind = 'obj') => Number(command('add', JSON.stringify({text, x, y, kind}))),
    connect: (from, outlet, to, inlet) => command('connect', JSON.stringify({from, outlet, to, inlet})), disconnect: index => command('disconnect', String(index)),
    undo: () => command('undo'), redo: () => command('redo'), select: indices => command('select', JSON.stringify(indices)), selection: () => JSON.parse(command('selection')),
    selectAll: () => command('select-all'), copy: () => command('copy'), cut: () => command('cut'), paste: source => command('paste', source ?? ''), duplicate: () => command('duplicate'), delete: () => command('delete'),
    nudge: (x,y) => command('nudge', JSON.stringify([x,y])), connectSelection: () => command('connect-selection'), triggerize: () => command('triggerize'), tidy: () => command('tidy'),
    meters: () => JSON.parse(command('meters')), sendFloat: (receiver,value) => command('message',JSON.stringify({receiver,selector:'float',values:[value]})), sendBang: receiver => command('message',JSON.stringify({receiver,selector:'bang',values:[]})), sendMessage: (receiver,selector,values=[]) => command('message',JSON.stringify({receiver,selector,values}))
  });
})();
