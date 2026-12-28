# Recorded dialogue

The Bonehands bank contains 354 synthetic readings of Gem Dungeon dialogue. It reuses 326 Kokoro-82M handover takes and adds 28 takes with the same voice blends from `voices/make/kokoro_cast.py`. Kokoro-82M is distributed under Apache-2.0.

To repack the bank, pass the current dialogue table and the handover's `sound/voices/raw/pieces` directory to `scripts/bake-voices.py`, followed by `crates/audio/voices/bonehands.mulaw`. Pass `--more-wavs` with the additional dry takes in `D:\agent-work\gem-dungeon\2026-12-27-ether-voices`. The table used for this bank is kept alongside those takes. The current dialogue table can be exported with `cargo run -p gem_talk --example pieces -- Nine Four`. Newly written lines need their own takes or play with the syllable synth.

The courtyard bank contains 54 synthetic readings for Marek, Orra, Bram, and Ilse. All use Kokoro-82M. Orra, Bram and Ilse use the handover voice blends. Marek uses a blend of Fable and Onyx. Export the table with `cargo run -p gem_talk --example pieces -- --yard`. Pass that table and the dry takes in `D:\agent-work\gem-dungeon\2026-12-27-yard-voices` to `scripts/bake-voices.py` with `crates/audio/voices/courtyard.mulaw` as the output.

Each bank starts with a little-endian 32-bit clip count. Its sorted index is four little-endian 32-bit values per clip: speaker hash, exact text hash, byte offset and byte length. Audio is mono 12 kHz G.711 μ-law. The mixer reads only the current piece and applies the same direction, wall filtering, travel delay and room send as a sound made in the dungeon.
