#!/usr/bin/env python3
"""Replay and shrink one seed through the game's own fuzzer."""
import argparse
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('mode', choices='Mixed Deep Chaos Odd Habit Bots Lab Raw Break Save Scene Dig'.lower().split(), type=str.lower)
    parser.add_argument('seed', type=int)
    parser.add_argument('steps', type=int)
    parser.add_argument('--seconds', default=30, type=int)
    parser.add_argument('--dry', action='store_true')
    a = parser.parse_args()
    if not (0 <= a.seed < 2**32 and 1 <= a.steps <= 1000000 and 1 <= a.seconds <= 300):
        parser.error('expected a u32 seed, 1..1000000 steps, 1..300 seconds for shrinking')
    if 'GEM_RENEW' in os.environ:
        parser.error('unset GEM_RENEW')
    cmd = ['scripts/ether-build','exec','cargo','build','-p','gem_core','--example','fuzz','--message-format=json-render-diagnostics']
    flags = ['--seed',str(a.seed),'--mode',a.mode,'--steps',str(a.steps),'--shrink','--minutes',str(a.seconds/60),'--require-clean']
    if a.dry:
        print(*cmd)
        print('fuzz', *flags)
        return 0
    guard = runpy.run_path('scripts/ether-build')
    ticket = guard['snapshot']()
    built = subprocess.run(cmd, stdout=subprocess.PIPE, text=True)
    if built.returncode:
        return built.returncode
    records = (json.loads(l) for l in built.stdout.splitlines() if l.startswith('{'))
    binaries = [m['executable'] for m in records if m.get('executable') and 'example' in m['target']['kind'] and m['target']['name']=='fuzz']
    if len(binaries) != 1:
        raise ValueError('missing or ambiguous fuzz executable')
    gate = guard['QUEUE'] / 'heavy'
    run = ([gate] if gate.is_file() else []) + binaries + flags
    env = dict(os.environ, ETHER_REVISION=guard['output']('git','rev-parse','HEAD').decode(), LIMIT=str(180+a.seconds))
    env.setdefault('LANE', Path.cwd().name)
    if not guard['current'](ticket):
        return 75
    result = subprocess.run(run, env=env)
    return result.returncode or (0 if guard['current'](ticket) else 75)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
