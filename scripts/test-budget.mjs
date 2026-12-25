// One allowance shared between the harness and work inside each case.
import fs from 'node:fs';
import path from 'node:path';

export function budget(jobs, full) {
  const cap = full ? 8 : 4;
  const n = Number(jobs);
  const threads = Number.isSafeInteger(n) && n > 0 ? Math.min(n, cap) : 4;
  const each = Math.min(threads, full ? 4 : 2);
  return { threads, each, wide: Math.floor(threads / each) };
}

/** How many programs of four workers a full suite may run side by side: what GEM_SUITE_WIDE asks for, five at the most, and only in
 *  the lane that owns the suites, when the machine has been kept free for it. Everybody else has what `budget` gives. */
export function side(wide, full, asked, lane) {
  const n = Number(asked);
  return full && lane === 'merge' && Number.isSafeInteger(n) && n > 0 ? Math.min(n, 5) : wide;
}

const pools = /\bthread\s*::\s*(?:scope|spawn|Builder)\b|\brayon\s*::|\.par_iter\s*\(/g;
const code = (source) => source.replace(/\/\/[^\n]*/g, '');
export function workers(source, each) {
  const text = code(source);
  const own = Boolean(text.match(pools));
  const shared = /\bgem_asked::map\s*\(/.test(text);
  return {
    RUST_TEST_THREADS: String(own || shared ? 1 : each),
    GEM_TEST_WORKERS: String(shared && !own ? each : 1),
  };
}

export function programWorkers(program, each) {
  const file = path.join(program.dir, 'tests', program.name.split('/')[1] + '.rs');
  return workers(fs.existsSync(file) ? fs.readFileSync(file, 'utf8') : '', each);
}

export function audit(file, source) {
  const n = code(source).match(pools)?.length ?? 0;
  if (n > 0) return [file + ' starts an independent worker pool. Use gem_asked::map.'];
  return [];
}

export function auditWorkspace(root) {
  const crates = path.join(root, 'crates');
  const issues = [];
  for (const dir of fs.readdirSync(crates)) {
    const base = path.join(crates, dir, 'tests');
    if (!fs.existsSync(base)) continue;
    for (const f of fs.readdirSync(base, { recursive: true })) {
      if (f.endsWith('.rs')) issues.push(...audit(dir + '/tests/' + f.replaceAll('\\', '/'), fs.readFileSync(path.join(base, f), 'utf8')));
    }
  }
  return issues;
}
