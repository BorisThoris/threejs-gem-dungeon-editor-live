import test from 'node:test';
import assert from 'node:assert/strict';
import { deflateSync } from 'node:zlib';
import { compare, scenario, startupReport } from './evidence.mjs';
import { decode, region } from './pixels.mjs';

const plane=fn=>({width:100,height:100,luma:Uint8Array.from({length:10000},(_,i)=>fn(i%100,Math.floor(i/100)))});
test('flat, noisy white and corner-only pictures fail, a dark patterned room survives',()=>{
  for(const image of [plane(()=>0),plane(()=>127),plane(x=>251+x%5),plane((x,y)=>x<10&&y<10?0:255)])
    assert.equal(region(image).suspect,true);
  assert.equal(region(plane(x=>x%2?25:3)).suspect,false);
});
test('a changing HUD cannot certify a moving room',()=>{
  const a=plane(x=>x%64), b=plane((x,y)=>y<20?255:x%64);
  assert.ok(region(b,undefined,a).changed>.1);
  assert.equal(region(b,[.2,.2,.6,.6],a).changed,0);
});
test('Chrome RGB and RGBA use all five PNG predictors',()=>{
  function chunk(name,data){
    const block=Buffer.alloc(12+data.length);
    block.writeUInt32BE(data.length);block.write(name,4);data.copy(block,8);return block;
  }
  for(const [color,stride] of [[2,3],[6,4]]) {
    const header=Buffer.alloc(13);header.writeUInt32BE(2);header.writeUInt32BE(5,4);header[8]=8;header[9]=color;
    const rows=[[20,50],[20,30],[0,0],[10,15],[0,0]].map(([a,b],filter)=>Buffer.concat([Buffer.of(filter),Buffer.alloc(stride,a),Buffer.alloc(stride,b)]));
    const png=Buffer.concat([Buffer.from('89504e470d0a1a0a','hex'),chunk('IHDR',header),chunk('IDAT',deflateSync(Buffer.concat(rows))),chunk('IEND',Buffer.alloc(0))]);
    assert.deepEqual([...decode(png).luma],[20,50,20,50,20,50,20,50,20,50]);
    assert.throws(()=>decode(png.subarray(0,-2)));
  }
});
test('replay accepts only bounded scenarios and never takes commands from evidence',()=>{
  assert.deepEqual(scenario({command:'anything',out:'../'}),scenario({}));
  for(const s of [{seed:-1},{seed:1.2},{name:'../'},{backend:'cpu'},{fault:'exec'},{fixture:'/secret'}]) assert.throws(()=>scenario(s));
});
test('peers require common confirmed ticks and different seats',()=>{
  const row=(seat,tick,sum)=>({peer:{seat,mark:{tick,sum}}});
  const a=[row(0,5,'a'),row(0,9,'b')];
  assert.equal(compare(a,a).result,'inconclusive');
  assert.equal(compare(a,[row(1,6,'a')]).result,'inconclusive');
  assert.equal(compare(a,[row(1,5,'a')]).result,'pass');
  assert.equal(compare(a,[row(1,5,'a'),row(1,9,'c')]).tick,9);
});

test('startup work stops at the clear HUD and requires a movement receipt',()=>{
  const marks=['rust-start','first-window','first-clear-hud','movement-input','movement-confirmed']
    .map((name,i)=>({name:'ether:'+name,startTime:1000+i*500}));
  const trace={firstFiguresMs:1700,truncated:false,spans:[
    {work:'render-frame',at:1870,ms:190},
    {work:'terrain-pages',at:1880,ms:50},
    {work:'terrain-page-fill',at:1880,ms:20},
    {work:'terrain-page-reupload',at:1900,ms:30},
    {work:'terrain-page-textures',at:1900,ms:5},
    {work:'terrain-pages',at:1950,ms:70},
    {work:'terrain-page-fill',at:1950,ms:10},
    {work:'terrain-page-delta',at:1960,ms:60},
    {work:'render-frame',at:2010,ms:10},
  ]};
  const report=startupReport(trace,marks);
  assert.deepEqual(report.work['render-frame'],{count:1,totalMs:130,worstMs:130});
  assert.deepEqual(report.work['terrain-pages'],{count:2,totalMs:100,worstMs:50});
  assert.deepEqual(report.work['terrain-page-fill'],{count:2,totalMs:30,worstMs:20});
  assert.deepEqual(report.work['terrain-page-reupload'],{count:1,totalMs:30,worstMs:30});
  assert.deepEqual(report.work['terrain-page-textures'],{count:1,totalMs:5,worstMs:5});
  assert.deepEqual(report.work['terrain-page-delta'],{count:1,totalMs:40,worstMs:40});
  assert.equal(report.firstFiguresMs,1700);
  assert.throws(()=>startupReport(trace,marks.slice(0,-1)),/startup marks/);
  assert.throws(()=>startupReport({...trace,truncated:true},marks),/truncated/);
});

test('the first external failure survives an interrupted run and a later error',async t=>{
  const {default:fs}=await import('node:fs');
  const {incident}=await import('./evidence.mjs');
  const dir='target/incident-test-'+process.pid;
  const r=incident(dir,{schema:1});
  t.after(()=>fs.rmSync(dir,{recursive:true}));
  const read=()=>JSON.parse(fs.readFileSync(r.file('manifest.json')));
  assert.equal(read().result,'inconclusive');
  r.event('verified',{stage:'title'});
  r.fail('page crashed','floor','browser');
  r.fail('no screenshot','pixels','composition');
  assert.equal(read().failure.data.actual,'page crashed');
  assert.equal(read().failure.last,1);
});
