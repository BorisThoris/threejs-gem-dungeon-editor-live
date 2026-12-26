"""Run without a real queue slot or game build."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import tomllib
import unittest

HERE = Path(__file__).resolve().parent


class Admission(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        (self.root / 'SAFE_TO_DELETE').write_text('2026-12-25 Ether admission fixture keep-until=none\n')
        self.gate = self.root / 'repos/gem-dungeon-wt/heavy'
        self.gate.parent.mkdir(parents=True)
        self.gate.write_text('''#!/bin/bash
D=$(dirname "$0")
source "$D/test-policy" || exit $?
run_timed() {
  current_revision || return $?
  timeout -k 10 "${LIMIT:-1800}" "$@"; code=$?
  return "$code"
}
echo waiting >> waiting
while [[ -e pause ]]; do sleep .02; done
run_timed "$@"
''')
        self.gate.chmod(0o755)
        self.gate.with_name('test-policy').write_text('current_revision() { return 0; }\n')
        self.env = dict(HOME=str(self.root), PATH=str(self.root) + ':' + os.environ['PATH'])
        shutil.copy(HERE.parent / 'Cargo.toml', self.root)
        (self.root / 'scripts').mkdir()
        shutil.copy(HERE / 'ether-build', self.root / 'scripts')
        shutil.copytree(HERE / 'queued', self.root / 'scripts/queued')
        (self.root / 'cargo').write_text('''#!/bin/sh
if [ "$1" = metadata ]; then
  printf '{"workspace_root":"%s","target_directory":"%s","build_directory":"%s"}' "$PWD" "${CARGO_TARGET_DIR:-$PWD/target}" "${CARGO_BUILD_BUILD_DIR:-$PWD/target}"
  exit
fi
echo "$RUST_TEST_THREADS $GEM_TEST_WORKERS" > workers
echo "$@" >> compiled
if [ "$EDIT" ]; then echo edit >> crates/input; fi
exit "${FAIL:-0}"
''')
        (self.root / 'cargo').chmod(0o755)
        (self.root / 'crates').mkdir()
        self.src = self.root / 'crates/input'
        self.src.write_text('A')
        for args in [['init', '-q'], ['add', 'crates', 'scripts'], ['-c', 'user.name=fixture', '-c', 'user.email=test@example.invalid', 'commit', '-qm', 'inputs']]:
            subprocess.run(['git', *args], cwd=self.root, env=self.env, check=True)


    def call(self, *args, code=0, **env):
        r = subprocess.run(['scripts/ether-build', *args], cwd=self.root, env=self.env | env,
                           capture_output=True, text=True, timeout=10)
        self.assertEqual(r.returncode, code, r.stderr)
        return r.stdout.strip()

    def test_standalone(self):
        self.gate.unlink()
        self.call('build', 'gem_core')
        self.call('exec', 'cargo', 'clean', code=2)
        self.call('exec', 'cargo', 'check', '--target-dir', '../other', code=2)
        self.assertEqual((self.root / 'compiled').read_text(), 'build --locked --release -p gem_core\n')

    def test_defaults(self):
        config = tomllib.loads((HERE.parent / '.cargo/config.toml').read_text())
        self.assertIn(config['build']['jobs'], range(1, 5))
        self.assertFalse({'target-dir', 'build-dir', 'rustflags'} & config['build'].keys())
        self.call('--ticket', 'check')
        (self.root / 'Cargo.toml').write_text('[profile.release]\nincremental = false\n')
        self.call('--ticket', 'check', code=2)

    def test_seed_budget(self):
        args = ['exec', 'cargo', 'test', '-p', 'gem_core', '--test', 'hill']
        def check(want, *flags, **env):
            self.call(*args, '--', *flags, **env)
            self.assertEqual((self.root / 'workers').read_text().strip(), want)
        check('1 4')
        check('1 2', CARGO_BUILD_JOBS='2')
        check('1 1', GEM_TEST_WORKERS='1')
        check('2 2', RUST_TEST_THREADS='2')
        check('1 1', '--test-threads=4', RUST_TEST_THREADS='1')
        check('1 2', '--test-threads', '2', RUST_TEST_THREADS='1')
        self.gate.with_name('run-test').touch()
        check('2 4')
        check('1 1', CARGO_BUILD_JOBS='1')
        check('2 1', '--test-threads=3', RUST_TEST_THREADS='2')

    def test_queue_report(self):
        log = self.gate.parent / '.tested/queue.tsv'
        log.parent.mkdir()
        log.write_text('1 lane small 50 4 0\n2 lane small 0 2 0\n3 lane small 500 98 101\n4 incomplete')
        self.assertIn('2/3 successful phases  median wait 25s  run 3s  wait > run 1', self.call('stats'))

    def test_recent_queue(self):
        log = self.gate.parent / '.tested/queue.tsv'
        log.parent.mkdir()
        t = int(time.time())
        log.write_text(f'{t-800} now light 930 4 0\n{t} next light 100 8 0\n{t} now light 2 5 0\n{t} now light 4 1 101\n')
        line = self.call('stats', '--lane', 'now', '--minutes', '10')
        self.assertIn('1/2 successful phases  median wait 2s  run 5s', line)
        self.assertIn('No completed', self.call('stats', '--lane', 'unknown'))
        self.call('stats', '--minutes', '0', code=2)

    def test_preview_selected_targets(self):
        self.call('preview', 'gem_core', 'generation', 'beds', '--capture', 'beds')
        self.assertEqual((self.root / 'compiled').read_text().splitlines(), [
            'check --locked --release -p gem_core -p gem_dungeon --example capture '
            '--features gem_dungeon/look --test beds --test generation'])
        for bad in ['--config', '--profile=debug', '../beds']:
            self.call('preview', 'gem_core', bad, code=2)

    def test_isolation(self):
        for key in ['CARGO_TARGET_DIR', 'CARGO_BUILD_BUILD_DIR', 'RUSTFLAGS', 'GEM_DEBUG', 'CARGO_PROFILE_RELEASE_LTO']:
            self.call('build', 'gem_core', code=2, **{key: 'outside'})
        for flag in ['--config=x', '--target-dir', '--profile=dev', '--manifest-path', '-j32', '--jobs=32']:
            self.call('--ticket', 'check', flag, code=2)
        self.assertFalse((self.root / 'compiled').exists())
        self.call('--ticket', 'test', '--', '--config')
        self.call('--ticket', 'build', '--profile', 'web')
        self.call('--ticket', 'build', '--profile=ship')

    def test_edits_and_failures(self):
        self.call('build', 'gem_core', FAIL='101', code=101)
        self.call('check', 'gem_core', EDIT='yes', code=75)
        self.assertEqual((self.root / 'compiled').read_text().splitlines(),
                         ['build --locked --release -p gem_core', 'check --locked --release -p gem_core'])
        old = self.call('--ticket', 'check')
        self.src.unlink()
        self.call('--current', old, code=75)
        old = self.call('--ticket', 'check')
        (self.src.parent / 'new.rs').touch()
        self.call('--current', old, code=75)

    def test_burst(self):
        pause = self.root / 'pause'
        pause.touch()
        processes = []
        last = ''
        try:
            for edit in ['A', 'B', 'A']:
                self.src.write_text(edit)
                processes.append(subprocess.Popen(['scripts/ether-build', 'preview', 'gem_core'],
                                 cwd=self.root, env=self.env, stderr=subprocess.DEVNULL))
                for _ in range(250):
                    markers = list((self.root / '.git').glob('ether-check-*'))
                    token = next((p.read_text() for p in markers if not p.suffix), '')
                    if token and token != last and (self.root / 'waiting').exists():
                        last = token
                        break
                    time.sleep(.02)
                else:
                    self.fail('preview never arrived')
                if len(processes) == 1:
                    self.call('preview', 'gem_core', code=75)
            pause.unlink()
            self.assertEqual([p.wait(timeout=10) for p in processes], [75, 75, 0])
            self.assertEqual((self.root / 'compiled').read_text().splitlines(), ['check --locked --release -p gem_core'])
            self.assertEqual(len((self.root / 'waiting').read_text().splitlines()), 2)
        finally:
            pause.unlink(missing_ok=True)
            for p in processes:
                p.wait(timeout=10)


if __name__ == '__main__':
    unittest.main()
