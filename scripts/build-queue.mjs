// The same admission path for the change checker and the web compiler.
// A script already running inside heavy must never wait for its own slot.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

export function queue(env = process.env, home = os.homedir(), suite = false) {
  const dir = path.join(home, 'repos/gem-dungeon-wt');
  if (env.CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER === path.join(dir, 'run-test') ||
      env.PATH?.split(path.delimiter).includes(path.join(dir, '.queued'))) return '';
  if (env.GEM_RUN) return env.GEM_RUN;
  const gate = path.join(dir, 'heavy');
  if (!fs.existsSync(gate)) return '';
  return suite ? gate : 'scripts/ether-build exec';
}
