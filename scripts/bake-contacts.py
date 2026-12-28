#!/usr/bin/env python3
"""Packs short recordings of things that meet into the one file the game reads them from.

    python3 scripts/bake-contacts.py RECORDINGS crates/audio/contacts/contacts.tsv crates/audio/contacts/contacts.bank

Every line of the list is one recording, with tabs between: file (in the folder RECORDINGS), way (step hit scuff wade), what is struck or stood
on, what does it (stone wood iron glass bone flesh cloth earth leaf water), how hard, 0 to 1, and if it is not all of the file the seconds
it begins and ends at. Empty lines and what begins with # are passed over. Each comes out with one ear, 24000 samples a second and as loud
as any other, without the silence round it. Needs ffmpeg and numpy.
"""
import struct
import subprocess
import sys
from pathlib import Path

import numpy as np

RATE = 24000
WAYS = 'step hit scuff wade'.split()
SORTS = 'stone wood iron glass bone flesh cloth earth leaf water'.split()
LONGEST = 0.8


def load(path, start, end):
    cut = [] if start is None else ['-ss', str(start), '-t', str(end - start)]
    run = ['ffmpeg', '-v', 'error', '-nostdin', '-i', str(path), *cut, '-vn', '-ac', '1', '-ar', str(RATE), '-f', 'f32le', '-']
    return np.frombuffer(subprocess.run(run, check=True, stdout=subprocess.PIPE).stdout, '<f4').astype(np.float64)


def low(x, hz):
    """What is under so many Hz has no place in a small sound, and moves the rest up and down."""
    f = np.fft.rfft(x, 2 * len(x))
    k = np.fft.rfftfreq(2 * len(x), 1 / RATE)
    return np.fft.irfft(f * (k ** 4 / (k ** 4 + hz ** 4)), 2 * len(x))[:len(x)]


def trim(x, rings):
    """What does not ring is over sooner, and after that there is only the room it was recorded in."""
    top = np.abs(x).max(initial=0)
    if top < 1e-4:
        raise ValueError('nothing to be heard')
    x = x / top
    n = RATE // 200
    loud = np.sqrt(np.convolve(x * x, np.ones(n) / n, 'same'))
    # It begins where it first comes near its loudest, for a contact has no way in.
    first = max(0, int(np.argmax(np.abs(x) > 0.05)) - RATE // 500)
    last = len(x) - int(np.argmax(loud[::-1] > (0.03 if rings else 0.08) * loud.max()))
    x = x[first:min(last, first + int(LONGEST * RATE))].copy()
    fade = min(len(x) // 3, RATE // 25)
    x[-fade:] *= np.linspace(1, 0, fade)
    x[:16] *= np.linspace(0, 1, 16)
    return x


def level(x):
    """The loudest twentieth of a second of each is as loud as that of any other, as far as its peak lets it."""
    n = min(len(x), RATE // 20)
    rms = np.sqrt(np.convolve(x * x, np.ones(n) / n, 'valid').max())
    return x * min(0.18 / rms, 0.98 / np.abs(x).max())


def mulaw(x):
    s = np.clip(np.round(x * 32767), -32635, 32635).astype(int)
    m = np.abs(s) + 132
    e = np.floor(np.log2(m)).astype(int) - 7
    u = (np.where(s < 0, 128, 0) | e << 4 | (m >> (e + 3)) & 15) ^ 255
    return u.astype(np.uint8).tobytes()


def main(recordings, listed, out):
    takes = []
    for k, line in enumerate(Path(listed).read_text().splitlines(), 1):
        if not line.strip() or line.startswith('#'):
            continue
        try:
            name, way, on, by, force, *cut = line.split('\t')
            cut = [float(c) for c in cut if c.strip()] or [None, None]
            head = bytes([WAYS.index(way), SORTS.index(on), SORTS.index(by), round(min(max(float(force), 0), 1) * 255)])
            takes.append((head, mulaw(level(trim(low(load(Path(recordings) / name, *cut), 35), on in ('iron', 'glass'))))))
        except (ValueError, TypeError, subprocess.CalledProcessError) as e:
            sys.exit(f'{listed}:{k}: {e}')
    at = 8 + 16 * len(takes)
    rows, data = b'', b''
    for head, of in takes:
        rows += head + struct.pack('<III', RATE, at + len(data), len(of))
        data += of
    Path(out).write_bytes(b'CLIP' + struct.pack('<I', len(takes)) + rows + data)
    print(f'{len(takes)} recordings, {(at + len(data)) / 1e6:.2f} MB')


if __name__ == '__main__':
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])
