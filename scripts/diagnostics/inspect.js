// Only the diagnostics bundle loads this script. F8 freezes the inspector, not the game.
(() => {
  const ring = [], history = [], query = new URLSearchParams(location.search);
  const timing = query.has('startup-timing');
  let bytes = 0, frozen, index, panel, last, firstWindow, firstHud;
  const title = ['Continue','Descend','Deeds','Handbook','Records','Options','Quit','Friends'];
  function path(screen, id) {
    return screen + '/' + ((screen === 'Title' && title[id]) || (screen === 'Choose' && id === 21 && 'Go down') || id);
  }
  function show() {
    panel?.remove();
    if (!frozen) return;
    const f = frozen[index], box = document.querySelector('#game').getBoundingClientRect();
    panel = document.createElement('div');
    panel.style.cssText = 'position:fixed;inset:0;pointer-events:none;z-index:2147483647;color:white;font:14px monospace';
    for (const [nodes, color] of [[f.previous,'orange'],[f.controls,'cyan']]) for (const n of nodes) {
      const [x,y,w,h] = n.seen, label = document.createElement('div');
      label.style.cssText = 'position:absolute;outline:1px solid ' + (n.id === f.winner ? 'lime' : color);
      Object.assign(label.style, {left:box.left+x*box.width/f.ui[0]+'px', top:box.top+y*box.height/f.ui[1]+'px',
        width:w*box.width/f.ui[0]+'px', height:h*box.height/f.ui[1]+'px'});
      label.textContent = n.id + ' ' + n.source;
      panel.append(label);
    }
    const text = document.createElement('pre');
    text.style.cssText = 'background:#111e;width:fit-content;padding:10px';
    text.textContent = ['F8 close | ← → history | orange previous, cyan current, green winner',
      'frame '+f.attempt+' · '+f.outcome+' · '+f.screen+' · tick '+f.tick+' · layout '+f.layout,
      'pointer '+f.pointer+' → ['+f.candidates+'] → '+path(f.from,f.winner)+' → accepted '+f.accepted+' → '+f.actions,
      'focus '+f.focus+' · grab '+f.captured+' → '+f.grab+' · stale '+f.stale+' · draw faults '+f.faults].join('\n');
    panel.append(text);
    document.body.append(panel);
  }
  function freeze() { frozen = ring.slice(); index = frozen.length-1; show(); }
  addEventListener('keydown', e => {
    if (!ring.length) return;
    if (e.key === 'F8') { if (frozen) { frozen = null; show(); } else freeze(); }
    else if (frozen && ['ArrowLeft','ArrowRight'].includes(e.key)) {
      index = Math.max(0, Math.min(frozen.length-1,index+(e.key==='ArrowLeft'?-1:1))); show();
    } else return;
    e.preventDefault(); e.stopImmediatePropagation();
  }, true);
  window.__etherFrame = raw => {
    const f = JSON.parse(raw);
    if (timing && f.windows && f.outcome === 'Window') {
      if (!firstWindow) { firstWindow = true; performance.mark('ether:first-window'); }
      if (!firstHud && f.screen === 'Hud' && !f.preparing && f.fade < .05) {
        firstHud = true;
        performance.mark('ether:first-clear-hud');
      }
    }
    f.from = last?.screen ?? f.screen;
    f.size = raw.length;
    ring.push(f); bytes += f.size;
    while (ring.length > 1 && (ring.length > 600 || bytes > 8000000)) bytes -= ring.shift().size;
    if (!last || f.from !== f.screen || f.down || f.up || f.accept || f.actions.length || f.preparing !== last.preparing || f.outcome !== last.outcome || f.generation !== last.generation) {
      history.push(f);
      if (history.length > 96) history.shift();
      window.etherObserved?.(f);
    }
    last = f;
    if (!frozen && query.has('break-miss') && f.up && f.accepted < 0 && f.previous.length) freeze();
  };
  window.etherInspect = { get current() { return last; }, history, ring };
})();
