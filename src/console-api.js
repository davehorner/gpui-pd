(() => {
  const command = (name, argument = '') => __pdCommand(name, argument);
  const print = (...values) => __pdPrint(values.map(value => typeof value === 'string' ? value : JSON.stringify(value)).join(' '));
  globalThis.console = Object.freeze({log: print, info: print, warn: print, error: print});
  globalThis.pd = Object.freeze({
    scheduleMessage: (delay,receiver,selector,values=[]) => command("schedule-message",JSON.stringify({delay,receiver,selector,values})),
    scheduleCommand: (delay,name,argument='') => command('schedule-command',JSON.stringify({delay,command:name,argument:typeof argument==='string'?argument:JSON.stringify(argument)})),
    chrome:options=>JSON.parse(command('chrome',options===undefined?'':JSON.stringify(options))),
    sidebar: options => JSON.parse(command('sidebar',options===undefined?'':JSON.stringify(typeof options==='boolean'?{visible:options}:options))),
    status: () => JSON.parse(command('status')),
    sourceLine:line=>JSON.parse(command('source-line',line===undefined?'state':String(line))),
    assist:options=>JSON.parse(command('assist',options===undefined?'':JSON.stringify(options))),
    speech:options=>JSON.parse(command('speech',options===undefined?'':JSON.stringify(options))), stopAssistant:()=>command('assistant-stop'),
    reference:options=>JSON.parse(command('agent-reference',options===undefined?'':JSON.stringify(options))),
    fit:()=>JSON.parse(command('canvas-view','fit')), unfit:()=>JSON.parse(command('canvas-view','unfit')), canvasView:()=>JSON.parse(command('canvas-view','')),
    setStatus: (text,options={}) => JSON.parse(command('status',JSON.stringify({...options,text,progress:options.progress??null}))),
    dock: options => JSON.parse(command('dock',options===undefined?'':JSON.stringify(options))),
    fullwindow: options => JSON.parse(command('fullwindow',options===undefined?'':JSON.stringify(options))),
    fullscreen_controls: (enabled=true) => JSON.parse(command("fullscreen",JSON.stringify({enabled,fullscreen_controls:true}))),
    fullscreen: enabled => JSON.parse(command('fullscreen',enabled===undefined?'':JSON.stringify(enabled))),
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
