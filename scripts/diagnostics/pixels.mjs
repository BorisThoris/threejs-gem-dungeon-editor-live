import { inflateSync } from 'node:zlib';

// Chrome viewport captures only. Reject unsupported encodings instead of treating them as dark.
export function decode(png) {
  if (png.subarray(0,8).toString('hex') !== '89504e470d0a1a0a' || png.toString('ascii',12,16) !== 'IHDR') throw Error('missing PNG header');
  const width = png.readUInt32BE(16), height = png.readUInt32BE(20), stride = ({2:3,6:4})[png[25]];
  if (!width || !height || width*height > 16777216 || !stride || png[24] !== 8 || png[26] || png[27] || png[28]) throw Error('unsupported viewport');
  const blocks = [];
  for (let i=8; i<png.length;) {
    const n = png.readUInt32BE(i);
    if (i+n+12 > png.length) throw Error('short PNG chunk');
    if (png.toString('ascii',i+4,i+8) === 'IDAT') blocks.push(png.subarray(i+8,i+8+n));
    i += n+12;
  }
  const pitch = width*stride+1, data = inflateSync(Buffer.concat(blocks), {maxOutputLength:height*pitch});
  if (data.length !== height*pitch) throw Error('short viewport');
  const luma = new Uint8Array(width*height);
  for (let y=0; y<height; y++) {
    const row = y*pitch, filter = data[row];
    if (filter > 4) throw Error('unknown filter');
    for (let i=row+1; i<row+pitch; i++) {
      const a=i>row+stride ? data[i-stride] : 0, b=y ? data[i-pitch] : 0, c=y && i>row+stride ? data[i-pitch-stride] : 0;
      const da=Math.abs(b-c), db=Math.abs(a-c), dc=Math.abs(a+b-2*c);
      data[i] += filter===0 ? 0 : filter===1 ? a : filter===2 ? b : filter===3 ? (a+b)>>1 :
        da<=db && da<=dc ? a : db<=dc ? b : c;
    }
    for (let x=0,i=row+1; x<width; x++,i+=stride) luma[y*width+x]=(54*data[i]+183*data[i+1]+19*data[i+2])>>8;
  }
  return {width,height,luma};
}

// Rectangles are fractions of the viewport. A spinner in a corner is insufficient.
export function region({width,height,luma}, [x,y,w,h]=[0,0,1,1], prior) {
  if (prior && (prior.width!==width || prior.height!==height)) throw Error('different viewports');
  const left=Math.max(0,Math.floor(x*width)), top=Math.max(0,Math.floor(y*height));
  const right=Math.min(width,Math.ceil((x+w)*width)), bottom=Math.min(height,Math.ceil((y+h)*height));
  const bins = new Uint32Array(256), min=new Uint8Array(16).fill(255), max=new Uint8Array(16);
  let count=0, changed=0;
  for(let j=top;j<bottom;j++) for(let i=left;i<right;i++) {
    const k=j*width+i, v=luma[k], t=Math.floor((j-top)*4/(bottom-top))*4+Math.floor((i-left)*4/(right-left));
    bins[v]++; count++; min[t]=Math.min(v,min[t]); max[t]=Math.max(v,max[t]);
    if (prior && Math.abs(v-prior.luma[k])>8) changed++;
  }
  if (!count) throw Error('empty landmark');
  function percentile(q) { let n=0; return bins.findIndex(b=>(n+=b)>=q*count); }
  const low=percentile(.01), high=percentile(.99), tiles=max.filter((v,i)=>v-min[i]>=12).length;
  return {low,high,tiles,changed:prior ? changed/count : null, suspect: high-low<10 || tiles<3};
}
