// Google's Dawn, the WebGPU that Chrome has inside, from the `webgpu` package, on the backend that checks everything and draws
// nothing. The package is 130 MB, so it is nobody's dependency: `npm exec --package` fetches it into npm's cache.
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

export async function dawn() {
  // `npm exec --package` says where a package is only by what it puts on the path.
  const near = (process.env.PATH ?? '').split(path.delimiter).filter((p) => p.endsWith(path.join('node_modules', '.bin'))).map((p) => path.join(p, '..', '..', 'x.js'));
  const found = [fileURLToPath(import.meta.url), ...near].map((from) => { try { return createRequire(from).resolve('webgpu'); } catch { return null; } }).find(Boolean);
  if (!found) { console.error('needs the `webgpu` package: npm run check:wgsl, or npm run check:webgpu'); process.exit(2); }
  const { create, globals } = await import(pathToFileURL(found));
  Object.assign(globalThis, globals);
  // Held on to: once this is collected, everything that came from it crashes.
  return (globalThis.dawn = create(['backend=null']));
}
