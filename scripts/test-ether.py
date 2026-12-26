#!/usr/bin/env python3
"""Small, explicit checks from the root of any Ether worktree."""
import argparse
import fnmatch
import runpy
import json
import os
from pathlib import Path
import re
import shlex
import subprocess
import sys
import time

# A standalone checkout needs only Python, Node and Cargo. In the shared VM
# go through the same gate as every other worktree, including the merge lane.
def prefix():
    if os.environ.get('GEM_RUN'):
        return shlex.split(os.environ['GEM_RUN'])
    gate = Path.home() / 'repos/gem-dungeon-wt/heavy'
    return [str(gate)] if gate.is_file() else []


def long_targets():
    source = Path('scripts/test-long.txt')
    if not source.exists():
        source = Path(__file__).resolve().with_name('.long')
    names = set(source.read_text().split())
    times = Path('target/suite-times.json')
    if times.is_file():
        for name, seconds in json.loads(times.read_text()).items():
            if name.startswith('core/') and seconds >= 60:
                names.add(name.split('/')[1])
    return names


def execute(command, env):
    expected = {line.split()[1] for line in env.get('ETHER_EXACT', '').splitlines()}
    if not expected:
        return subprocess.run(command, env=env).returncode
    # Cargo exits successfully even when a case was renamed and zero tests ran.
    deferred = False
    with subprocess.Popen(command, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True) as child:
        for line in child.stdout:
            print(line, end='', flush=True)
            match = re.fullmatch(r'test ([\w:]+) \.\.\. ok', line.strip())
            if match:
                expected.discard(match[1])
            deferred |= '[asked] not asked:' in line
    if child.returncode:
        return child.returncode
    if expected or deferred:
        print('Incomplete exact run. Missing:', sorted(expected), 'deferred:', deferred)
        return 3
    return 0

SMOKE = {
    'ether': 'a_ball_takes_grains_off_and_nothing_goes_missing',
    'generation': 'the_same_seed_is_the_same_floor_everywhere',
    'same': 'a_kept_tape_comes_out_as_it_is_written',
    'save': 'what_hangs_in_the_air_is_kept',
    'playthrough': 'a_checkpoint_brings_back_the_same_floor',
}


def git(*args):
    return subprocess.check_output(['git', *args], text=True).rstrip('\n')


def changes(base):
    start = git('merge-base', 'HEAD', base)
    diff = git('diff', '--name-only', '--no-renames', '-z', start, '--')
    added = git('ls-files', '--others', '--exclude-standard', '-z')
    return sorted(set((diff + added).split('\0')) - {''})


def workspace():
    data = json.loads(subprocess.check_output(
        ['cargo', 'metadata', '--format-version', '1', '--offline', '--no-deps']))
    root = Path(data['workspace_root'])
    packages = {}
    for package in data['packages']:
        directory = Path(package['manifest_path']).parent.relative_to(root).as_posix()
        tests = {Path(t['src_path']).relative_to(root).as_posix(): t['name']
                 for t in package['targets'] if 'test' in t['kind']}
        packages[directory] = package['name'], tests
    return packages


def affected(files, packages):
    targets, checks, unknown = set(), set(), set()
    for file in files:
        if file in ('crates/core/tests/same.tape', 'crates/core/tests/same-land.tape'):
            targets.add(('gem_core', 'same'))
            continue
        if file.endswith('.md'):
            continue
        match = re.fullmatch(r'(crates/[^/]+)/(src|tests)/([\w/-]+)\.rs', file)
        if not match or match[1] not in packages:
            unknown.add(file)
            continue
        directory, kind, module = match.groups()
        package, tests = packages[directory]
        if kind == 'src':
            checks.add(package)
            name = module.split('/')[0]
            target = name if name in tests.values() else None
        else:
            target = tests.get(file)
        if target:
            targets.add((package, target))
        else:
            unknown.add(file)
    return sorted(targets), sorted(checks), sorted(unknown)


def failures(text):
    found = {}
    program = None
    for line in text.splitlines():
        if line.startswith('[suite]'):
            match = re.match(r'\[suite\] (?:red so far: |FAILED )core/(\w+)(?:,|$)', line)
            program = match[1] if match else None
            if line.startswith('[suite] red so far:') and not program:
                raise ValueError(f'needs manual selection: {line}')
            if program:
                found.setdefault(program, set())
        case = re.fullmatch(r'test ([\w:]+) \.\.\. FAILED', line)
        if program and case:
            found[program].add(case[1])
    if not found or not all(found.values()):
        raise ValueError('no named failures or an incomplete failure record. Inspect the log')
    return [(name, case) for name in found for case in sorted(found[name])]


def impacted(files, graph):
    names, checks = [], set()
    for name, rule in graph.items():
        if any(fnmatch.fnmatchcase(f, pattern) for f in files for pattern in rule['paths']):
            names.append(name)
            checks.update(tuple(c.split('/')) for c in rule['checks'])
    return names, sorted(checks)


def exact(cases, full=False, slow=False):
    # Batch different binaries together. Each binary must print its own pass.
    while cases:
        batch = dict(cases)
        cases = [(t, c) for t, c in cases if batch[t] != c]
        tests = [a for t in batch for a in ('--test', t)]
        expected = '\n'.join(f'{t} {c}' for t, c in batch.items())
        env = dict(AGAIN='1', ETHER_EXACT=expected, GEM_FULL='1' if full else '0')
        if full or slow:
            env['SLOW'] = '1'
        yield (['cargo', 'test', '-p', 'gem_core', '--no-fail-fast', *tests,
                '--', '--exact', '--format=pretty', '--show-output', *batch.values()], env)


def suite(mode, source):
    # Older preview revisions run every seed and pass unknown flags to Cargo.
    if '--full' in source:
        return ['node', 'scripts/suite.mjs', '--full' if mode == 'release' else '--quick']
    if mode == 'group' or 'GEM_FULL' in source:
        raise ValueError('no recognized quick/full suite on this revision. Use smoke or inspect scripts/suite.mjs')
    return ['node', 'scripts/suite.mjs']


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('mode', choices=['changed', 'smoke', 'case', 'red', 'group', 'release'])
    parser.add_argument('target', nargs='?', help='suite log for red, core integration target for case')
    parser.add_argument('name', nargs='?', help='exact Rust test name for case')
    parser.add_argument('--full', action='store_true', help='all seeds of one named case')
    parser.add_argument('--base', default='join/train')
    parser.add_argument('--red-log', type=Path, help='include related previously failing cases in changed mode')
    parser.add_argument('--dry', action='store_true')
    args = parser.parse_args()
    if args.red_log and args.mode != 'changed':
        parser.error('--red-log requires changed mode')
    if args.mode == 'case':
        if not re.fullmatch(r'\w+', args.target or '') or not re.fullmatch(r'\w+(?:::\w+)*', args.name or ''):
            parser.error('case needs a core target and an exact test name')
    elif args.name or args.full or (args.mode == 'red') != bool(args.target):
        parser.error('only red takes a suite log, only case takes a target, name and --full')
    if 'GEM_RENEW' in os.environ:
        parser.error('unset GEM_RENEW so verification cannot rewrite saved tapes')
    if not Path('crates/core/tests/ether.rs').is_file():
        parser.error('run at the Ether workspace root')
    revision = git('rev-parse', '--verify', 'HEAD')
    print('Revision', revision[:9], 'dirty' if git('status', '--porcelain') else 'clean')
    jobs = []
    missing = []
    if args.mode in ('group', 'release'):
        if prefix() and os.environ.get('LANE') != 'merge' and not args.dry:
            parser.error('the merge lane owns group and release suites')
        command = suite(args.mode, Path('scripts/suite.mjs').read_text())
        full = args.mode == 'release'
        jobs.append((command, dict(GEM_FULL='1' if full else '0', SLOW='1', AGAIN='1', LIMIT='7200')))
    elif args.mode == 'changed':
        files = changes(args.base)
        graph = json.loads(Path('scripts/test-impact.json').read_text())
        mechanics, focused = impacted(files, graph)
        if mechanics:
            print('Mechanics', ', '.join(mechanics))
        new = runpy.run_path('scripts/test-cost.py')['added'](git('merge-base', 'HEAD', args.base), files)
        if new:
            if len(new) > 12:
                missing.append('more than twelve new cases. Split the cost check: ' + str(new))
            else:
                jobs.append((['python3', 'scripts/test-cost.py', '--basic', *new], {}))
        framework = {'scripts/test-repro.py', 'scripts/test-cost.py', 'scripts/test-cost.json', 'scripts/test-cost.test.py', 'scripts/test-impact.json','scripts/test-ether.py', 'scripts/test-ether.test.py', 'scripts/test-budget.mjs',
                     'scripts/test-budget.test.mjs', 'scripts/test-long.txt', 'scripts/suite.mjs', 'scripts/suite.test.mjs'}
        framework.update(f for f in files if f.startswith('scripts/queue/'))
        if framework.intersection(files):
            jobs.append((['npm', 'run', 'test:policy'], {}))
            files = [f for f in files if f not in framework]
        if any(f.startswith('crates/asked/src/') for f in files):
            jobs.append((['cargo', 'test', '-p', 'gem_asked', '--lib'], {}))
            files = [f for f in files if not f.startswith('crates/asked/src/')]
        packages = workspace() if any(f.startswith('crates/') for f in files) else {}
        targets, checks, unresolved = affected(files, packages)
        missing.extend(unresolved)
        covered = {t for t, _ in focused}
        touched = covered | {t for p, t in targets if p == 'gem_core'}
        if args.red_log:
            old = failures(args.red_log.read_text())
            replay = [(t, c) for t, c in old if t in touched]
            if not replay:
                missing.append('no related red cases selected. Review the supplied log')
            jobs.extend(exact(replay, full=True))
            focused = [case for case in focused if case not in replay]
        long = long_targets()
        groups = {}
        for package, target in targets:
            if package == 'gem_core' and target in long:
                missing.append(f'{package}/{target} needs a named case')
            else:
                groups.setdefault(package, []).append(target)
        # A selected integration binary compiles its own crate already.
        checked = set(groups) if sum(map(len, groups.values())) <= 8 else set()
        if 'gem_core' in checked:
            focused = [(t, c) for t, c in focused if t not in groups['gem_core']]
        if len(focused) > 12:
            missing.append('more than twelve mechanic checks. Split this handoff: ' + str(focused))
        elif focused:
            jobs.extend(exact(focused))
            checked.add('gem_core')
        needed = sorted(set(checks) - checked)
        if needed:
            jobs.append((['cargo', 'check', *[a for p in needed for a in ('-p', p)]], {}))
        if sum(map(len, groups.values())) > 8:
            missing.append('more than eight targets. Split this handoff: ' + str(groups))
        else:
            for package, names in groups.items():
                jobs.append((['cargo', 'test', '-p', package, *[a for t in names for a in ('--test', t)]], {}))
    else:
        if args.mode == 'case':
            cases = [(args.target, args.name)]
        elif args.mode == 'smoke':
            cases = list(SMOKE.items())
        else:
            cases = failures(Path(args.target).read_text())
        jobs.extend(exact(cases, full=args.mode == 'red' or args.full, slow=args.mode == 'case' and args.target in long_targets()))
    for item in missing:
        print('UNRESOLVED', item)
    if not jobs and not missing:
        print('No code changes. Nothing run.')
    for cmd, extra in jobs:
        if cmd[0] == 'cargo':
            cmd = [*cmd[:2], '--release', *cmd[2:]]
        if cmd[0] == 'cargo' and Path('scripts/ether-build').exists() and not os.getenv('GEM_RUN'):
            command = ['scripts/ether-build', 'exec', *cmd]
        else:
            command = cmd if cmd[0] in ('npm', 'python3') else prefix() + cmd
        level = 'full' if extra.get('GEM_FULL') == '1' else 'quick'
        print('PLAN' if args.dry else 'RUN', level, shlex.join(command), flush=True)
        if not args.dry:
            start = time.monotonic()
            env = dict(os.environ, ETHER_REVISION=revision, GEM_FULL='0', GEM_CLOCK='0')
            env.update(extra)
            if env['GEM_FULL'] == '1':
                env['GEM_CLOCK'] = '1'
            env.setdefault('LANE', 'ether-' + Path.cwd().name)
            env['CARGO_BUILD_JOBS'] = str(min(4, max(1, int(env.get('CARGO_BUILD_JOBS', '4')))))
            env['RUST_TEST_THREADS'] = '1'
            env['GEM_TEST_WORKERS'] = str(max(1, min(int(env.get('GEM_TEST_WORKERS', '4')), int(env['CARGO_BUILD_JOBS']))))
            env.setdefault('LIMIT', '300' if args.mode in ('changed', 'smoke') else '1800')
            result = execute(command, env)
            print(f'Exit {result} after {time.monotonic()-start:.1f}s including queue wait')
            if result:
                return result
    if git('rev-parse', '--verify', 'HEAD') != revision:
        print('Checkout moved. Replan before reporting results.')
        return 75
    if args.mode != 'release':
        print('Partial selection only. Full suite, balance, web and graphics unverified.')
    return 3 if missing else 0


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
