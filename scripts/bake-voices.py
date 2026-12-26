"""Pack the speech handover's dry WAVs for the game. Needs FFmpeg, NumPy and SciPy."""
import argparse
import csv
from pathlib import Path
import struct
import subprocess
from concurrent.futures import ThreadPoolExecutor

import numpy as np
from scipy.io import wavfile

RATE = 12000


def key(text):
    value = 2166136261
    for byte in text.encode("utf-8"):
        value = ((value ^ byte) * 16777619) & 0xFFFFFFFF
    return value


def piece(row, takes):
    speaker, text = row["speaker"], row["text"]
    name = row["id"] + ".wav"
    wav = next((folder / name for folder in takes if (folder / name).is_file()), None)
    if wav is None:
        raise FileNotFoundError(name)
    rate, pcm = wavfile.read(wav)
    if pcm.ndim != 1 or pcm.dtype != np.int16:
        raise ValueError(f"{row['id']} needs 16-bit mono PCM")
    samples = pcm.astype(np.float32) / 32768
    envelope = np.convolve(np.abs(samples), np.ones(rate // 100) / (rate // 100), "same")
    voiced = np.flatnonzero(envelope > envelope.max() * 0.008)
    pad = round(rate * 0.025)
    samples = samples[max(0, voiced[0] - pad):voiced[-1] + pad + 1]
    level = np.sqrt(np.mean(samples ** 2))
    samples *= min(0.13 / level, 0.96 / np.max(np.abs(samples)))
    fade = min(round(rate * 0.008), len(samples) // 2)
    if fade:
        samples[:fade] *= np.linspace(0, 1, fade)
        samples[-fade:] *= np.linspace(1, 0, fade)
    # Match the time the conversation gives this piece, with the lead and tail left for breathing.
    window = 0.12 + len(text) / 23
    tempo = max(1.0, len(samples) / rate / window)
    data = subprocess.run(
        ["ffmpeg", "-v", "error", "-f", "f32le", "-ar", str(rate), "-ac", "1",
         "-i", "pipe:", "-af", f"atempo={tempo:.6f}", "-ar", str(RATE), "-f", "mulaw", "pipe:"],
        input=samples.astype("<f4").tobytes(), stdout=subprocess.PIPE, check=True,
    ).stdout
    if not data or len(data) / RATE > window + 0.09:
        raise ValueError(f"{row['id']} does not fit its turn")
    return (key(speaker), key(text)), data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("table", type=Path)
    parser.add_argument("wavs", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--more-wavs", type=Path, action="append", default=[])
    args = parser.parse_args()
    with args.table.open(encoding="utf-8", newline="") as source:
        rows = list(csv.DictReader(source, delimiter="\t"))
    with ThreadPoolExecutor(max_workers=4) as pool:
        clips = sorted(pool.map(lambda row: piece(row, [args.wavs, *args.more_wavs]), rows))
    if not clips or len({name for name, _ in clips}) != len(rows):
        raise ValueError("Expected distinct keys for every piece")
    index = bytearray(struct.pack("<I", len(clips)))
    start = 4 + len(clips) * 16
    for name, data in clips:
        index.extend(struct.pack("<IIII", *name, start, len(data)))
        start += len(data)
    args.output.write_bytes(index + b"".join(data for _, data in clips))
    print(f"{len(clips)} clips, {start:,} bytes")


if __name__ == "__main__":
    main()
