import fs from 'node:fs';
import path from 'node:path';

export function scenario(s) {
  const {name='title-to-play',backend='webgl',device='desktop',seed=7,fault='none',fixture='known-save'}=s;
  if (!['title-to-play','resume','satchel-resize'].includes(name) ||
      !['auto','webgl','webgpu'].includes(backend) || !['desktop','phone'].includes(device) ||
      !Number.isSafeInteger(seed) || seed<1 || seed>999999999 || fixture!=='known-save' ||
      !['none','wasm-404','bad-wasm','html-wasm','module','no-js','helper','stall','overlay','timeout','lost','lost-loop','device','context','freeze','crash'].includes(fault))
    throw Error('unsupported scenario');
  return {name,backend,device,seed,fault,fixture};
}

export function compare(a,b) {
  const marks=new Map();
  for (const {peer:p} of a) if (p?.mark) marks.set(p.mark.tick,p);
  let common=0;
  for (const {peer:p} of b) {
    const other=marks.get(p?.mark?.tick);
    if (!other || p.seat===other.seat) continue;
    if (p.mark.sum!==other.mark.sum) return {result:'failed',tick:p.mark.tick,expected:other.mark.sum,actual:p.mark.sum};
    common++;
  }
  return {result:common?'pass':'inconclusive',common};
}

export function startupReport(trace, marks) {
  if (!trace || trace.truncated || !Array.isArray(trace.spans) || !trace.spans.length) throw Error('missing or truncated startup spans');
  const times = Object.fromEntries(['rust-start', 'first-window', 'first-clear-hud', 'movement-input', 'movement-confirmed']
    .map(name => [name, marks.find(m => m.name === 'ether:' + name)?.startTime]));
  const ordered = Object.values(times);
  if (ordered.some((ms, i) => !Number.isFinite(ms) || ms < 0 || (i && ms < ordered[i - 1]))) throw Error('incomplete or unordered startup marks');

  const work = Object.create(null);
  for (const {work: name, at, ms} of trace.spans) {
    if (!Number.isFinite(at) || !Number.isFinite(ms) || at < 0 || ms < 0) throw Error('invalid startup span');
    const beforeHud = Math.min(ms, times['first-clear-hud'] - at);
    if (beforeHud <= 0) continue;
    const row = work[name] ??= {count: 0, totalMs: 0, worstMs: 0};
    row.count++;
    row.totalMs += beforeHud;
    row.worstMs = Math.max(row.worstMs, beforeHud);
  }
  if (!work['render-frame'] || !work['terrain-pages'] || !work['terrain-page-fill']) throw Error('startup had no recorded yard rendering');
  return {times, firstFiguresMs:trace.firstFiguresMs, work};
}

export function incident(dir, fields) {
  fs.mkdirSync(dir);
  const file=name=>path.join(dir,name);
  fs.writeFileSync(file('SAFE_TO_DELETE'),new Date().toISOString().slice(0,10)+' gem-dungeon diagnostics local evidence keep-until=review\n');
  const manifest={schema:1,started:new Date().toISOString(),result:'inconclusive',...fields};
  let id=0, last, ui;
  const trace=[], edges=[];
  function save() {
    fs.writeFileSync(file('manifest.tmp'),JSON.stringify(manifest,null,2));
    fs.renameSync(file('manifest.tmp'),file('manifest.json'));
  }
  save();
  function event(kind,data={}) {
    if (id>=4000 && kind!=='failure') { manifest.truncated=true; return; }
    const e={id:++id,ms:Math.round(performance.now()),kind,data};
    fs.appendFileSync(file('events.jsonl'),JSON.stringify(e)+'\n');
    trace.push({name:kind+' '+(data.screen??data.stage??''),ph:'i',s:'t',ts:e.ms*1000,pid:1,tid:1,args:{id:e.id,attempt:data.attempt}});
    if (kind==='frame') {
      ui=data;
      if (data.from!==data.screen || data.accepted>=0) edges.push([data.from,data.accepted,data.actions,data.screen,e.id]);
    }
    if (kind==='verified') { last=e.id; manifest.lastGood=e; save(); }
    return e;
  }
  function fail(actual,expected,owner,result='failed') {
    if (manifest.failure) return;
    manifest.failure={...event('failure',{actual,expected,owner}),last};
    manifest.result=result;
    save();
  }
  function finish() {
    if (!manifest.failure && !manifest.truncated) manifest.result='pass';
    if (ui) fs.writeFileSync(file('ui.json'),JSON.stringify(ui));
    fs.writeFileSync(file('timeline.json'),JSON.stringify({traceEvents:trace}));
    manifest.edges=edges;
    manifest.finished=new Date().toISOString();
    save();
    const safe=JSON.stringify(manifest,null,2).replaceAll('&','&amp;').replaceAll('<','&lt;');
    fs.writeFileSync(file('report.html'),'<!doctype html><meta charset=utf-8><title>Ether evidence</title><style>body{background:#121922;color:#eee;font:16px monospace}img{width:48%}pre{white-space:pre-wrap}</style><h1>Ether · '+manifest.result+'</h1>'+
      ['before.png','failure.png'].filter(n=>fs.existsSync(file(n))).map(n=>'<img alt="'+n+'" src="'+n+'">').join('')+'<pre>'+safe+'</pre>');
    console.log(manifest.result,file('manifest.json'),manifest.failure?.data??'');
    if (manifest.result!=='pass') process.exitCode=1;
  }
  return {manifest,event,fail,finish,file};
}
