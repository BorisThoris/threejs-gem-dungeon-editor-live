#!/usr/bin/env python3
"""Measure isolated libtest cases, never the outer compiler or queue."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import signal
import statistics
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
GUARD = runpy.run_path(str(ROOT / 'scripts/ether-build'))
DAY = ROOT / 'target/ether-costs'
TEST = re.compile(r'((?:#\[[^\n]*?\]\s*)+)(?:pub\s+)?fn\s+(\w+)')
METRICS = ['cpu_ms', 'wall_ms', 'rss_kib', 'allocations', 'worlds', 'floors', 'steps']


def tests(source):
    return {name for attrs, name in TEST.findall(source) if '#[test]' in attrs and '#[ignore' not in attrs}


def added(base, paths):
    """The build's --list resolves nested module names. Ambiguity must not silently skip a case."""
    out = []
    for path in paths:
        match = re.fullmatch(r'crates/([\w-]+)/tests/(\w+)\.rs', path)
        if not match or not Path(path).exists():
            continue
        old = subprocess.run(['git', 'show', base + ':' + path], capture_output=True, text=True)
        for name in sorted(tests(Path(path).read_text()) - tests(old.stdout)):
            out.append('/'.join([match[1], match[2], name]))
    return out


def parse(text):
    plain = re.sub(r'\x1b\[[0-9;]*m', '', text)
    calls = dict(re.findall(r'^\s*(malloc|calloc|realloc)\|\s*(\d+)', plain, re.M))
    if len(calls) != 3:
        raise ValueError('glibc libmemusage counters missing. No result recorded.')
    counts = [0, 0, 0]
    for row in re.findall(r'\[ether-cost\] (\d+) (\d+) (\d+)', plain):
        counts = [n + int(m) for n, m in zip(counts, row)]
    return dict(allocations=sum(map(int, calls.values())), **dict(zip(METRICS[-3:], counts)))


def measured(program, name, full, limit):
    env = dict(os.environ, GEM_FULL=str(int(full)), GEM_CLOCK='0', GEM_TEST_WORKERS='1',
               RUST_TEST_THREADS='1', LD_PRELOAD='libmemusage.so', MEMUSAGE_NO_TIMER='1', LC_ALL='C')
    for key in ('MEMUSAGE_OUTPUT', 'MEMUSAGE_PROG_NAME', 'MEMUSAGE_TRACE_MMAP', 'RUST_TEST_NOCAPTURE'):
        env.pop(key, None)
    with tempfile.TemporaryFile() as output:
        start = time.monotonic()
        child = subprocess.Popen([program['file'], '--exact', name, '--format=pretty', '--show-output'],
                                 cwd=program['dir'], stdout=output, stderr=subprocess.STDOUT, env=env,
                                 start_new_session=True)
        def expired(*_):
            raise TimeoutError(f'{name} exceeded {limit}s')
        previous = signal.signal(signal.SIGALRM, expired)
        try:
            signal.setitimer(signal.ITIMER_REAL, limit)
            _, status, usage = os.wait4(child.pid, 0)
            child.returncode = os.waitstatus_to_exitcode(status)
        finally:
            signal.alarm(0)
            signal.signal(signal.SIGALRM, previous)
            if child.returncode is None:
                try:
                    os.killpg(child.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                child.wait()
        elapsed = time.monotonic() - start
        output.seek(0)
        text = output.read().decode(errors='replace')
    if child.returncode or 'test result: ok. 1 passed; 0 failed;' not in text:
        raise ValueError(f'{name} missing or failed ({child.returncode})\n' + text.split('Memory usage summary')[0][-3500:])
    deferred = '[asked] not asked:' in text
    if deferred and full:
        raise ValueError(f'{name} deferred in full mode. Timing checks require the release suite.')
    return dict(wall_ms=round(elapsed * 1000, 3), cpu_ms=round((usage.ru_utime+usage.ru_stime)*1000, 3),
                rss_kib=usage.ru_maxrss, deferred=deferred, **parse(text))


def regressions(now, prior, limits):
    problems = []
    for k in METRICS:
        if k not in now:
            continue
        if now[k] > limits['max'][k]:
            problems.append(f"{k} {now[k]} exceeds {limits['max'][k]}")
        if prior and k in prior and now[k] > prior[k] * limits['factor'] + limits['noise'][k]:
            problems.append(f"{k} {prior[k]} -> {now[k]}")
    return problems


def digest(path):
    with open(path, 'rb') as binary:
        return hashlib.file_digest(binary, 'sha256').hexdigest()


def run(plan):
    if not GUARD['current'](plan['ticket']):
        return 75
    limits = json.loads(Path('scripts/test-cost.json').read_text())
    rows, bad, partial = {}, False, False
    for target, program in plan['programs'].items():
        if digest(program['file']) != program['hash']:
            return 75
        listed = subprocess.check_output([program['file'], '--list', '--format=terse'], cwd=program['dir'], text=True, timeout=15)
        available = [line[:-6] for line in listed.splitlines() if line.endswith(': test')]
        for wanted in program['cases']:
            matches = [c for c in available if c == wanted or c.endswith('::'+wanted)]
            if len(matches) != 1:
                raise ValueError(f'{target}/{wanted} missing or ambiguous: {matches}')
            name = matches[0]
            key = target + '/' + name
            samples = [measured(program, name, plan['full'], plan['timeout']) for _ in range(plan['repeat'])]
            row = {k: statistics.median(s[k] for s in samples) for k in METRICS}
            row['deferred'] = any(s['deferred'] for s in samples)
            partial |= row['deferred']
            if not program['counted']:
                for k in METRICS[-3:]:
                    row.pop(k)
            rows[key] = row
            problems = regressions(row, plan['baseline'].get(key), limits)
            bad |= bool(problems)
            print(key, json.dumps(row), ' '.join(problems), flush=True)
        if digest(program['file']) != program['hash']:
            return 75
    if not GUARD['current'](plan['ticket']):
        return 75
    report = dict(revision=plan['revision'], ticket=plan['ticket'], full=plan['full'], repeat=plan['repeat'],
                  cases=rows, regressions=bad, partial=partial, methodology=plan['method'])
    path = Path(plan['out'])
    with tempfile.NamedTemporaryFile(mode='w', dir=path.parent, delete=False) as tmp:
        json.dump(report, tmp, indent=2)
    os.replace(tmp.name, path)
    print('Cost report', path)
    return 1 if bad else 3 if partial else 0


def main():
    os.chdir(ROOT)
    if 'GEM_RENEW' in os.environ:
        raise ValueError('unset GEM_RENEW before profiling')
    if sys.argv[1:] == ['--measure']:
        return run(json.load(sys.stdin))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('cases', nargs='*', help='crate-directory/target/test-name')
    parser.add_argument('--new', metavar='BASE')
    parser.add_argument('--basic', action='store_true', help='reuse daily builds and omit simulation counters')
    parser.add_argument('--baseline', type=Path)
    parser.add_argument('--out', type=Path)
    parser.add_argument('--full', action='store_true')
    parser.add_argument('--dry', action='store_true')
    parser.add_argument('--repeat', type=int, default=2, choices=range(1, 6))
    parser.add_argument('--timeout', type=int, default=90)
    args = parser.parse_args()
    if args.new:
        plan = runpy.run_path('scripts/test-ether.py')
        base = plan['git']('merge-base', 'HEAD', args.new)
        args.cases += added(base, plan['changes'](base))
    if not args.cases and args.new:
        print('No added integration cases')
        return 0
    if not 1 <= len(args.cases) <= 12 or not 1 <= args.timeout <= 1800:
        parser.error('select 1 to 12 named cases and a timeout from 1 to 1800 seconds')
    if not sys.platform.startswith('linux') or not os.confstr('CS_GNU_LIBC_VERSION'):
        raise ValueError('profiling requires Linux with glibc')
    method = 'linux-glibc-basic-1' if args.basic else 'linux-glibc-1'
    history = {}
    if args.baseline:
        previous = json.loads(args.baseline.read_text())
        if previous['full'] != args.full or previous['methodology'] != method or previous['partial'] or previous['regressions']:
            raise ValueError('baseline must be a successful report at the same level')
        history = previous['cases']
    metadata = json.loads(subprocess.check_output(['cargo','metadata','--locked','--offline','--no-deps','--format-version','1']))
    packages = {Path(p['manifest_path']).parent.name: p for p in metadata['packages']}
    groups = {}
    for case in sorted(set(args.cases)):
        if not re.fullmatch(r'[\w-]+/\w+/\w+(?:::\w+)*', case):
            raise ValueError('use crateroot/target/case')
        folder, target, name = case.split('/')
        p = packages.get(folder)
        if not p or not any('test' in t['kind'] and t['name'] == target for t in p['targets']):
            raise ValueError('unknown integration target '+case)
        groups.setdefault(folder, {}).setdefault(target, []).append(name)
    if args.dry:
        print(json.dumps(groups))
        return 0
    ticket = GUARD['snapshot']()
    revision = GUARD['output']('git', 'rev-parse', 'HEAD').decode()
    env = dict(os.environ, ETHER_REVISION=revision, AGAIN='1')
    env.setdefault('LANE', ROOT.name)
    programs = {}
    for folder, targets in groups.items():
        package = packages[folder]
        cmd = ['scripts/ether-build','exec','cargo','test','-p',package['name'],'--no-run','--message-format=json-render-diagnostics']
        counted = not args.basic and (folder == 'core' or any(d['name'] == 'gem_core' for d in package['dependencies']))
        if counted:
            cmd += ['--features', 'gem_core/test-costs']
        result = subprocess.run(cmd + [v for t in targets for v in ['--test',t]], env=env, stdout=subprocess.PIPE, text=True)
        if result.returncode:
            return result.returncode
        for line in result.stdout.splitlines():
            if not line.startswith('{'):
                continue
            m = json.loads(line)
            if m.get('executable') and 'test' in m['target']['kind'] and m['package_id'] == package['id']:
                name = m['target']['name']
                programs[folder+'/'+name] = dict(file=m['executable'], counted=counted, hash=digest(m['executable']),
                    dir=str(Path(package['manifest_path']).parent), cases=targets[name])
    if len(programs) != sum(map(len, groups.values())):
        raise ValueError('missing compiled test executable')
    DAY.mkdir(parents=True, exist_ok=True)
    path = args.out or DAY / (str(time.time_ns())+'.json')
    if path.exists():
        raise ValueError('choose a new report path')
    plan = dict(method=method, programs=programs, ticket=ticket, revision=revision, baseline=history, out=str(path),
                full=args.full, repeat=args.repeat, timeout=args.timeout)
    gate = GUARD['QUEUE'] / 'heavy'
    if gate.is_file():
        return subprocess.run([gate,sys.executable,__file__,'--measure'],env=env,input=json.dumps(plan),text=True).returncode
    return run(plan)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (ValueError, TimeoutError, KeyError, OSError, subprocess.SubprocessError) as error:
        sys.exit(f'cost: {error}')
