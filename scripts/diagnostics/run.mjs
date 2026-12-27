import fs from 'node:fs';
import path from 'node:path';
import { spawn, execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { setTimeout as sleep } from 'node:timers/promises';
import { chromium } from '../browser-safety.mjs';
import { freePort } from '../free-port.mjs';
import { newerThanDist } from '../fresh-dist.mjs';
import { decode, region } from './pixels.mjs';
import { incident, scenario, compare, startupReport } from './evidence.mjs';
import { preflight } from './adapter.mjs';

const args=process.argv.slice(2);
function arg(key,fallback) {
  const i=args.indexOf('--'+key);
  return i<0 ? fallback : args[i+1];
}
function read(file,max) {
  if (fs.statSync(file).size>max) throw Error('input too large');
  return fs.readFileSync(file,'utf8');
}
const replay=arg('replay') && JSON.parse(read(arg('replay'),1048576));
if (replay && (replay.schema!==1 || !replay.scenario)) throw Error('unknown replay format');
const s=scenario(replay?.scenario??{name:arg('case'),backend:arg('backend'),device:arg('device'),seed:Number(arg('seed',7)),fault:arg('fault'),fixture:arg('fixture')});
const revision=execFileSync('git',['rev-parse','HEAD'],{encoding:'utf8'}).trim();
if (arg('native') && replay) throw Error('native evidence cannot run a browser replay');
const startup=args.includes('--startup') || replay?.startupTiming===true;
if (startup && (arg('native') || s.name!=='title-to-play' || s.fault!=='none')) throw Error('startup timing uses a fresh title-to-play browser run');
const dir=path.resolve(arg('out','target/incident-'+Date.now()));
const {event,fail,finish,file,manifest}=incident(dir,{revision,scenario:s,mode:arg('native')?'native evidence':'browser',...(startup?{startupTiming:true}:{})});
let server,browser,context,page,crashed=false,closing=false,tracing=false,expected='fresh diagnostics build',owner='build',latest;
if (!arg('native')) manifest.reproduce='npm run diagnose -- --case '+s.name+' --backend '+s.backend+' --device '+s.device+' --seed '+s.seed+' --fault '+s.fault+(startup?' --startup':'');
const deadline=setTimeout(()=>{fail('external deadline',expected,owner); browser?.close().catch(()=>{}); server?.kill();},120000);
const check=(ok,message)=>{if (!ok) throw Error(message);};
function native() {
  const rows=name=>read(name,128*1024*1024).trim().split('\n').map(line=>JSON.parse(line));
  const a=rows(arg('native'));
  owner='recorder'; expected='complete frame stream';
  check(a.every((f,i)=>f.schema===1 && f.kind==='frame' && (!i || f.attempt>a[i-1].attempt)),'invalid or truncated stream');
  for (const f of a) if (f.attempt===1 || f.actions.length || f.outcome!=='Window' || f.attempt%30===0) event('frame',f);
  expected='native window submission and simulation progress'; owner='renderer';
  check(a.some(f=>f.windows>0) && a.at(-1).tick>a[0].tick && !a.some(f=>f.outcome==='DeviceLost'),'no confirmed native progress');
  if (arg('peer')) {
    owner='co-op'; expected='matching confirmed ticks';
    const result=compare(a,rows(arg('peer')));
    event('peer',result);
    if (result.result!=='pass') fail(result,expected,owner,result.result);
  }
  event('verified',{stage:'native',frames:a.length,windows:a.at(-1).windows});
}

async function run() {
  const root='target/diagnostics', build=JSON.parse(read(root+'/build.json',4096));
  const stale=newerThanDist(process.cwd(),root);
  check(!stale,'stale source '+stale);
  for (const name of [build.jsName,build.wasmName]) {
    check(/^game-[0-9a-f]{10}\.(js|wasm)$/.test(name) && name.slice(5,15)===createHash('sha256').update(fs.readFileSync(root+'/'+name)).digest('hex').slice(0,10),'build hash mismatch');
  }
  check(/^[0-9a-f]{40}$/.test(build.revision),'invalid revision');
  check(build.revision===revision || !execFileSync('git',['diff','--name-only',build.revision,revision,'--','crates','index.html','public','Cargo.lock','Cargo.toml','scripts/diagnostics/inspect.js','scripts/build-web.mjs']).length,'different build revision');
  check(fs.readFileSync('scripts/diagnostics/inspect.js').equals(fs.readFileSync(root+'/inspect.js')),'stale inspector');
  manifest.build=build;
  if (replay) manifest.replayOf={revision:replay.revision,sameBinary:build.wasmName===replay.build?.wasmName};
  const port=await freePort(), origin='http://127.0.0.1:'+port;
  server=spawn(process.execPath,['scripts/build-web.mjs','--diagnostics','--no-build','--serve',String(port)],{stdio:['ignore','pipe','inherit'],windowsHide:true});
  await new Promise((ok,no)=>{server.stdout.once('data',ok); server.once('exit',()=>no(Error('server stopped')));});
  check((await (await fetch(origin+'/build.json')).json()).wasmName===build.wasmName,'wrong server');
  owner='adapter'; expected='verified hardware before navigation';
  const phone=s.device==='phone';
  browser=await chromium.launch({channel:'chrome',headless:true,args:[...arg('flags','--enable-gpu').split(/\s+/).filter(Boolean),'--mute-audio',...(phone?['--force-device-scale-factor=2','--window-size=844,477']:[])]});
  browser.on('disconnected',()=>{if(!closing)fail('browser disconnected',expected,owner);});
  context=await browser.newContext({viewport:phone?{width:844,height:390}:{width:1280,height:720},hasTouch:phone,deviceScaleFactor:phone?2:1,javaScriptEnabled:s.fault!=='no-js'});
  const gpu=await preflight(context,origin,s.backend,arg('gpu','RTX 3090'));
  manifest.gpu=gpu;
  event('verified',{stage:'adapter',...gpu});
  if (args.includes('--trace')) { await context.tracing.start({screenshots:true,snapshots:true}); tracing=true; }
  page=await context.newPage();
  page.setDefaultTimeout(20000);
  page.on('console',m=>{
    if (/Error while parsing WGSL|GL_INVALID|GL ERROR|\[Invalid |While (calling|encoding|finishing) \[/.test(m.text())) fail('GPU validation error',expected,'renderer');
    if (/CompileError|WebAssembly.compileStreaming/.test(m.text())) fail('Wasm compilation failed',expected,'loader');
  });
  page.on('crash',()=>{ crashed=true; fail('page crashed',expected,'browser'); });
  page.on('pageerror',e=>{if(!e.message.includes('Using exceptions for control flow')) fail(e.name,expected,owner);});
  page.on('response',r=>{
    const kind=r.url().endsWith('.wasm')?'wasm':r.url().endsWith('.js')?'module':null;
    if (kind) { event('response',{kind,status:r.status()}); if (!r.ok()) fail(kind+' HTTP '+r.status(),expected,'loader'); }
  });
  page.on('requestfailed',r=>{if (r.url().startsWith(origin) && ['script','fetch'].includes(r.resourceType())) fail('request failed '+r.resourceType(),expected,'loader');});
  await page.exposeFunction('etherObserved',f=>{latest=f;event('frame',f);});
  await page.exposeFunction('etherMark',(stage,browserMs)=>event('boot',{stage,browserMs}));
  await page.addInitScript(fault=>{
    new PerformanceObserver(list=>{for(const e of list.getEntries()) if(e.name.startsWith('ether:')) window.etherMark(e.name,e.startTime);}).observe({type:'mark',buffered:true});
    if (fault==='helper') window.Worker=class extends Worker {postMessage(){}};
    if (fault==='stall') document.addEventListener('DOMContentLoaded',()=>{const t=performance.now()+3500;while(performance.now()<t){}});
  },s.fault);
  if (s.fault==='module') await page.route('**/'+build.jsName,r=>r.fulfill({status:404}));
  if (['bad-wasm','html-wasm','wasm-404'].includes(s.fault)) await page.route('**/'+build.wasmName,r=>r.fulfill({
    status:s.fault==='wasm-404'?404:200,body:s.fault==='html-wasm'?'<html>':'invalid',contentType:s.fault==='html-wasm'?'text/html':'application/wasm'}));
  owner='loader'; expected='first window and enabled title';
  const query=new URLSearchParams({'diagnostic-fault':s.fault});
  if (s.backend!=='auto') query.set(s.backend,'');
  if (startup) { query.set('startup-timing',''); query.set('quality','1'); }
  await page.goto(origin+'/?'+query,{waitUntil:'commit'});
  if (s.fault==='no-js') { await page.waitForSelector('noscript',{state:'attached'}); throw Error('JavaScript disabled'); }
  if (s.fault==='stall') {
    const start=performance.now();
    await page.waitForLoadState('domcontentloaded');
    if (performance.now()-start>3000) throw Error('document progress stalled');
  }
  async function wait(screen,id) {
    if (screen!=='Title') owner=screen==='Hud'?'renderer':'input';
    expected=screen+(id==null?'':' enabled '+id);
    const handle=await page.waitForFunction(([screen,id])=>{
      const f=window.etherInspect?.current, load=document.querySelector('#load');
      if (load?.classList.contains('lost')) {
        const code=document.querySelector('#note')?.textContent.match(/Code (device-lost|surface-lost|context-lost|graphics)\b/)?.[1];
        return {error:code || load.dataset.stage,graphics:!!code};
      }
      if (load?.classList.contains('gone') && f?.windows && f.screen===screen && (screen==='Hud' || !f.stale) && !f.preparing && f.fade<.05 &&
        (id==null || f.controls.some(n=>n.id===id))) return f;
    },[screen,id],{timeout:s.fault==='helper'?50000:25000});
    const f=await handle.jsonValue(); await handle.dispose();
    if (f.graphics) owner='renderer';
    check(!f.error,'boot failed at '+f.error);
    check(f.backend.toLowerCase()===(gpu.api==='webgl'?'gl':'browserwebgpu'),'unexpected game backend '+f.backend);
    check(!f.faults,'draw faults '+f.faults);
    latest=f; event('frame',f);
    return f;
  }
  async function picture(stage,rect,prior) {
    owner='composition'; expected='visible '+stage;
    for(let i=0;i<3;i++) {
      const png=await page.screenshot({timeout:4000}), image=decode(png), stats=region(image,rect,prior);
      const dom=await page.evaluate(()=>{const c=document.querySelector('#game'),r=c.getBoundingClientRect();return {cover:document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)?.id,visible:document.visibilityState,focus:document.hasFocus(),lock:document.pointerLockElement?.id,width:c.width,height:c.height};});
      event('pixels',{stage,stats,dom});
      if (!stats.suspect && (!prior || stats.changed>.003) && dom.cover==='game' && dom.visible==='visible' && dom.width && dom.height) {
        fs.writeFileSync(file('before.png'),png); event('verified',{stage,attempt:latest.attempt}); return image;
      }
      if (!i) fs.writeFileSync(file('suspect.png'),png);
      if (i===2) throw Error('missing or stale landmark '+stage+' under '+dom.cover);
      await sleep(180);
    }
  }
  async function click(f,id) {
    const [x,y,w,h]=f.controls.find(n=>n.id===id).seen,[a,b]=f.ui;
    const rect=[x/a,y/b,w/a,h/b];
    if (!startup) await picture(f.screen+'/'+id,rect);
    const box=await page.locator('#game').boundingBox();
    if (phone) {
      const px=await page.locator('#game').evaluate(c=>[c.width,c.height]);
      check(Math.abs(px[0]-box.width*2)<=2 && Math.abs(px[1]-box.height*2)<=2,'canvas does not match phone DPI');
    }
    owner='input';expected='accept '+f.screen+'/'+id;
    const px=box.x+(x+w/2)*box.width/a,py=box.y+(y+h/2)*box.height/b;
    if(phone) await page.touchscreen.tap(px,py); else await page.mouse.click(px,py);
    await page.waitForFunction(([at,id])=>window.etherInspect.history.some(n=>n.attempt>at && n.accepted===id),[f.attempt,id],{timeout:4000});
    const accepted=await page.evaluate(([at,id])=>window.etherInspect.history.filter(n=>n.attempt>at && n.accepted===id),[f.attempt,id]);
    const action=id===21?'Start':id===0?'Resume':null;
    check(accepted.length===1 && accepted[0].winner===id && (!action || accepted[0].actions.filter(a=>a===action).length===1),'wrong winner or duplicate action');
    event('verified',{stage:expected,attempt:accepted[0].attempt,action});
  }
  const title=await wait('Title',1);
  event('verified',{stage:'title ready',attempt:title.attempt});
  if (s.fault==='timeout' || s.fault==='lost') {
    const first=await page.evaluate(()=>window.etherInspect.history[0]);
    check(first.windows===0 && first.outcome===(s.fault==='timeout'?'Timeout':'Lost'),'unobserved skip');
    if(s.fault==='lost') check(title.generation>first.generation,'surface generation did not change');
  }
  if (s.fault==='crash') {
    const devtools=await context.newCDPSession(page);
    const died=page.waitForEvent('crash',{timeout:8000});
    devtools.send('Page.crash').catch(()=>{});
    await died;
    throw Error('owned fixture terminated');
  }
  if (s.fault==='overlay') await page.evaluate(()=>{const b=document.createElement('div');b.id='cover';b.style.cssText='position:fixed;inset:0;background:white;z-index:999';document.body.append(b);});
  if (s.fault==='context') {
    const ok=await page.evaluate(()=>{const ext=document.querySelector('#game').getContext('webgl2')?.getExtension('WEBGL_lose_context');if(!ext)return false;ext.loseContext();setTimeout(()=>ext.restoreContext(),300);return true;});
    if (!ok) { fail('extension unavailable','context interruption','adapter','blocked'); return; }
    await page.waitForFunction(g=>window.etherInspect.current.generation>g,title.generation);
  }
  await click(await wait('Title',1),1);
  await wait('Choose',21);
  for(const digit of String(s.seed)) await page.keyboard.press(digit,{delay:50});
  await click(await wait('Choose',21),21);
  let play=await wait('Hud');
  if(s.name==='resume') {
    expected='synthetic save'; owner='save';
    await page.waitForFunction(()=>!!localStorage.getItem('gem-dungeon.run'));
    await page.reload({waitUntil:'commit'});
    await click(await wait('Title',0),0);
    play=await wait('Hud');
  }
  const area=[.15,.22,.7,.54];
  let before=startup?undefined:await picture('floor',area);
  if (s.name==='satchel-resize') {
    await page.keyboard.down('i');
    try { await wait('Satchel'); } finally { await page.keyboard.up('i'); }
    await page.setViewportSize({width:390,height:844});
    await page.waitForFunction(()=>window.etherInspect.current.ui[1]>window.etherInspect.current.ui[0]);
    await wait('Satchel'); await picture('portrait satchel');
    await page.keyboard.press('Escape'); await wait('Hud');
    await page.setViewportSize(phone?{width:844,height:390}:{width:1280,height:720});
    await page.waitForFunction(()=>window.etherInspect.current.ui[0]>window.etherInspect.current.ui[1]);
    play=await wait('Hud');
    before=await picture('landscape floor',area);
  }
  play=await wait('Hud');
  owner='simulation';expected='movement after W';
  if (startup) await page.evaluate(()=>{
    const pressed = e => {
      if (e.code!=='KeyW') return;
      performance.mark('ether:movement-input');
      removeEventListener('keydown',pressed,true);
    };
    addEventListener('keydown',pressed,true);
  });
  await page.keyboard.down('w');
  try { await page.waitForFunction(({frame,timing})=>{
    const n=window.etherInspect.current;
    const moved=n.tick>frame.tick+10 && n.position && Math.hypot(n.position[0]-frame.position[0],n.position[1]-frame.position[1])>.03;
    if (moved && timing) performance.mark('ether:movement-confirmed');
    return moved;
  },{frame:play,timing:startup},{timeout:5000}); }
  finally { await page.keyboard.up('w'); }
  if (startup) {
    owner='recorder'; expected='complete startup timing through movement';
    const timing=await page.evaluate(async name=>{
      const {take_startup_timing:take}=await import('/'+name);
      if (!take) throw Error('startup timing is missing from this build');
      return {marks:performance.getEntriesByType('mark').filter(e=>e.name.startsWith('ether:')).map(e=>({name:e.name,startTime:e.startTime})),
        trace:JSON.parse(take())};
    },build.jsName);
    const summary=startupReport(timing.trace,timing.marks);
    fs.writeFileSync(file('startup.json'),JSON.stringify({...timing,summary},null,2));
    manifest.startup=summary;
    event('verified',{stage:'startup timing through movement',attempt:latest.attempt});
  }
  if (s.fault==='freeze') await page.evaluate(async src=>{const img=new Image();img.src=src;await img.decode();img.style.cssText='position:fixed;inset:0;width:100%;height:100%;z-index:999;pointer-events:none';document.body.append(img);},'data:image/png;base64,'+fs.readFileSync(file('before.png')).toString('base64'));
  await wait('Hud');
  await picture('moved floor',area,before);
  await page.keyboard.press('Escape'); await wait('Pause'); await picture('pause');
  await page.keyboard.press('Escape'); await wait('Hud'); await picture('return',area);
}
try { if(arg('native')) native(); else await run(); }
catch(e) {
  fail(e.message.split('\n')[0].slice(0,200),expected,owner,['adapter','build'].includes(owner)?'blocked':'failed');
  if (!crashed && page && !page.isClosed()) {
    const snapshot=await Promise.race([page.evaluate(()=>window.etherInspect?.current).catch(()=>null),sleep(500,null)]);
    if (snapshot) latest=snapshot;
  }
  if(latest) event('frame',latest);
  if(!crashed && page && !page.isClosed()) await page.screenshot({path:file('failure.png'),timeout:2500}).catch(()=>{});
} finally {
  closing=true;
  if(tracing) await context.tracing.stop({path:file('browser.zip')}).catch(()=>event('trace-unavailable'));
  await browser?.close().catch(()=>{}); server?.kill(); clearTimeout(deadline); finish();
}
