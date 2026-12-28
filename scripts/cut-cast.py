#!/usr/bin/env python3
"""Cuts recordings into the short pieces that creatures speak and cry with, and measures each.

    python3 scripts/cut-cast.py RECORDINGS crates/audio/cast/cast.tsv crates/audio/cast/cast.bank

cast.tsv says who takes what from which files: names, `talk`, `cry`, `cough` or `body`, the files, how many semitones it is moved, and how many
pieces at the most. The bank is a count, then 24 bytes a piece (whose, what for, how hard, where, how long, how high), then the
sound at 24 kHz in 4 bits a sample. Needs numpy, scipy and ffmpeg.
"""
import struct, subprocess, sys
from pathlib import Path
import numpy as np
from scipy.signal import butter, resample, sosfiltfilt, stft, istft

RATE = 24000
ROLES = {'talk': 0, 'cry': 1, 'body': 2, 'cough': 3}
# Seconds a piece lasts at the least and the most, and the longest gap that does not part two.
LONG = {'talk': (0.07, 0.30, 0.018), 'cry': (0.22, 1.5, 0.11), 'body': (0.03, 0.6, 0.02), 'cough': (0.08, 0.6, 0.05)}

def key(name):
    h = 0x811c9dc5
    for b in name.encode(): h = ((h ^ b) * 0x01000193) & 0xffffffff
    return h
def load(path):
    raw = subprocess.run(['ffmpeg', '-v', 'error', '-i', str(path), '-ac', '1', '-ar', str(RATE), '-f', 'f32le', '-'], capture_output=True, check=True).stdout
    x = np.frombuffer(raw, np.float32).astype(float)
    x = sosfiltfilt(butter(3, 55, 'high', fs=RATE, output='sos'), x)
    # What is always there is the room, not the voice.
    f, t, z = stft(x, RATE, nperseg=1024, noverlap=768)
    m = np.abs(z)
    floor = np.quantile(m, 0.12, axis=1, keepdims=True) * 1.8
    z *= np.clip((m - floor) / (m + 1e-12), 0.06, 1)
    return istft(z, RATE, nperseg=1024, noverlap=768)[1][:len(x)]
def level(x, w=0.010):
    n = int(RATE * w)
    return np.sqrt(np.convolve(x * x, np.ones(n) / n, 'same') + 1e-12)
def pitch(x):
    best = []
    for i in range(0, max(1, len(x) - 1200), 480):
        w = x[i:i + 1200] * np.hanning(len(x[i:i + 1200]))
        if len(w) < 1200: break
        a = np.fft.irfft(np.abs(np.fft.rfft(w, 4096)) ** 2)[:700]
        if a[0] <= 0: continue
        a = a / a[0]
        lo = RATE // 1400
        # The first hump after zero is the shape of the wave, not its length.
        lo = max(lo, int(np.argmax(a < 0.3)))
        if lo >= 480: continue
        k = lo + int(np.argmax(a[lo:500]))
        if a[k] > 0.42: best.append(RATE / k)
    return float(np.median(best)) if len(best) >= 2 else 0.
def cut(x, role, faster):
    least, most, gap = LONG[role]
    most *= max(faster, 0.6)
    e = level(x)
    loud = np.quantile(e, 0.97)
    on = e > max(loud * (0.10 if role == 'cry' else 0.16), np.quantile(e, 0.05) * 3)
    edges = np.flatnonzero(np.diff(np.concatenate([[0], on.astype(int), [0]])))
    runs = []
    for a, b in edges.reshape(-1, 2):
        if runs and a - runs[-1][1] < gap * RATE: runs[-1][1] = b
        else: runs.append([a, b])
    out = []
    def part(a, b):
        # Too long for one: it is parted where it is softest.
        if b - a <= most * RATE: out.append((a, b)); return
        n = int(least * RATE)
        if role == 'cry': q = a + int(most * RATE * 0.6); w = e[q:min(a + int(most * RATE), b - n)]
        else: q = a + n; w = e[q:min(a + int(most * RATE), b - n)]
        if len(w) == 0: out.append((a, min(b, a + int(most * RATE)))); return
        m = q + int(np.argmin(w)); out.append((a, m)); part(m, b)
    for a, b in runs: part(a, b)
    return [(max(0, a - 60), min(len(x), b + int((0.05 if role == 'cry' else 0.015) * RATE))) for a, b in out if b - a >= least * RATE]
STEPS = [int(7 * 1.1 ** i) for i in range(89)]
MOVE = [-1, -1, -1, -1, 2, 4, 6, 8]
def adpcm(x):
    """Four bits a sample: which way and how far from the last, in steps that grow and shrink. `unpack` in cast.rs undoes it."""
    at, k, out = 0, 20, []
    for want in np.round(np.clip(x, -1, 1) * 32000).astype(int).tolist():
        step, d = STEPS[k], want - at
        code = min(7, abs(d) * 4 // step)
        far = step * (2 * code + 1) // 8
        at = max(-32768, min(32767, at - far if d < 0 else at + far))
        k = max(0, min(88, k + MOVE[code]))
        out.append(code | (8 if d < 0 else 0))
    if len(out) % 2: out.append(0)
    return bytes(a | b << 4 for a, b in zip(out[::2], out[1::2]))
def main():
    rec, table, out = map(Path, sys.argv[1:4])
    index, sound, missing, seen = [], bytearray(), [], {}
    for line in table.read_text().splitlines():
        if not line.strip() or line[0] == '#': continue
        who, role, names, semis, most = line.split('\t')[:5]
        most = int(most)
        parts = []
        for name in names.split():
            path = rec / ('commons/' + name if '.' in name else f'fsd50k/{name}.wav')
            if not path.exists(): missing.append(name); continue
            if name not in seen: seen[name] = load(path)
            x, here = seen[name], []
            for a, b in cut(x, role, 2 ** (float(semis) / 12)):
                y = resample(x[a:b], max(8, int((b - a) * 2 ** (-float(semis) / 12))))
                rms = np.sqrt(np.mean(y * y))
                if rms < 1e-4: continue
                s = np.abs(np.fft.rfft(y)); f = np.fft.rfftfreq(len(y), 1 / RATE)
                here.append((y, rms, float((s * f).sum() / s.sum()), name))
            # How hard is only told against the same recording, and none may take the whole place.
            top = max((p[1] for p in here), default=1)
            here = [(y, rms / top, c, n) for y, rms, c, n in here if rms > top * 0.12]
            parts += sorted(here, key=lambda p: -p[1])[:max(2, 2 * most // len(names.split()))]
        if not parts: print('nothing in', who, names); continue
        parts = sorted(parts, key=lambda p: -p[1])[:most]
        ranks = np.argsort(np.argsort([p[1] * p[2] ** 0.5 for p in parts])) / max(1, len(parts) - 1)
        got = []
        for (y, *_), force in zip(parts, ranks):
            loud = np.sqrt(np.quantile(level(y) ** 2, 0.8))
            y = y * min(0.16 / loud, 0.97 / np.abs(y).max())
            n = min(len(y) // 4, 48); y[:n] *= np.linspace(0, 1, n); y[-n:] *= np.linspace(1, 0, n)
            p = pitch(y)
            for one in who.split(): index.append(struct.pack('<IBBHIIf', key(one), ROLES[role], int(force * 255), 0, len(sound), len(y), p) + bytes(4))
            sound += adpcm(y)
            got.append(p)
        print(f'{who:18} {role:5} from {len(set(p[3] for p in parts)):2}, {len(parts):3} pieces, {sum(len(p[0]) for p in parts) / RATE:5.1f} s, pitch {np.median([g for g in got if g] or [0]):5.0f}, voiced {sum(g > 0 for g in got)}')
    out.write_bytes(struct.pack('<I', len(index)) + b''.join(index) + bytes(sound))
    print(len(index), 'pieces', len(sound) // 1000, 'kB'); print('missing:', sorted(set(missing)))
main()
