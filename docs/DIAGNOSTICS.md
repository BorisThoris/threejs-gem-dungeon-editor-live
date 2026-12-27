# When the game draws the wrong thing

Start at the last verified step in manifest.json. A renderer submission means the game sent a frame to a window. Only the screenshot checks see the result in Chrome. Neither one proves a physical display showed it.

## Reproduce locally

Use Node 22, Chrome and the existing [build queue](BUILDS.md). These examples are for the owner's Linux VM. Check GPU headroom first. Each run creates a fresh browser profile and a new output directory. Keep large captures under the agent work drive.

```bash
npm run diagnose:test
npm run diagnose:build
export GALLIUM_DRIVER=d3d12 MESA_D3D12_DEFAULT_ADAPTER_NAME=NVIDIA GPUQ_JOB_MB=1536
diagnose_ether() {
  gpuq node scripts/diagnostics/run.mjs --flags "$(gpu-chromium-flags)" --gpu "RTX 3090" "$@"
}
diagnose_ether --case title-to-play --backend webgl --seed 7
diagnose_ether --case title-to-play --backend webgl --seed 7 --startup
diagnose_ether --case resume --fixture known-save --trace
diagnose_ether --case satchel-resize --device phone
diagnose_ether --replay /path/to/incident/manifest.json
```

The diagnostic build goes to target/diagnostics. The regular build writes dist and omits the inspector and fault switches. For an interactive developer session serve the former with `node scripts/build-web.mjs --diagnostics --no-build --serve 4116`. F8 pins a snapshot. Left and right step through its history. Orange rectangles show the previous hit list, cyan the next controls and green the pointer winner. Read the capture, accepted ID, focus, action list and tick together. Add `?break-miss` to pin an unaccepted release. The game continues while the inspector is pinned.

The default journey clicks Descend, types the seed, chooses Go down, waits out the floor transition, moves, pauses and returns. Resume creates a save in the temporary profile, reloads and selects Continue. Phone uses touch for menus and keyboard for movement. It checks rotation in Chrome. Qualify actual devices separately. Use `--backend webgpu` for a forced trial or `--backend auto` to check the desktop selection. Missing hardware identity blocks the run before the game loads.

The fresh title-to-play run with `--startup` fixes picture quality at Full and delays screenshots until movement is confirmed. Its `startup.json` puts loader, first window, clear HUD and movement marks on the page clock, alongside renderer opening, figure creation and unpacking, lazy pipeline creation and terrain page work. Terrain page work includes CPU page filling, incremental uploads and full uploads when the atlas grows. Texture creation and rebinding are included in each full upload. The summary ends at the clear HUD, with movement timing kept separately. Nested work can appear in both its own row and the containing frame. Renderer opening includes asynchronous waiting. These are elapsed browser timings from a diagnostics build.

## Check the detector

Use `--fault wasm-404`, `module`, `bad-wasm`, `html-wasm`, `no-js`, `stall`, `overlay`, `freeze`, `crash`, `lost-loop` or `device` for negative controls. Check the first failure and the preceding events, not just the exit code. The device and surface outcomes are injected in the game. They never reset a driver. The optional `context` case uses the WebGL test extension in the temporary page. Recovery cases are `timeout`, `lost` and `helper`.

A nonzero exit means the case did not pass. Use a new `--out` path for every attempt. The manifest starts inconclusive and records the first failure immediately. events.jsonl uses the observer's monotonic milliseconds. Frame at_us uses the game's own clock and starts over on reload. timeline.json opens in Perfetto. report.html is local and ui.json holds the most recent recorded geometry. Screenshots are sampled. A brief flash may fall between samples. Traces can include request bodies and screenshots. Keep them private and remove them after review. Replay reads only the scenario fields and repeats real input against the current build. It cannot restore browser timing or a remote session.

## Native and co-op

Build with `scripts/ether-build exec cargo build -p gem_dungeon --bin gem_dungeon --features diagnostics`. Set GEM_DIAGNOSTICS to a new JSONL path for an isolated window run. The writer stops after 16,384 attempts. Read the result with `npm run diagnose -- --native /path/to/run.jsonl`. Add `--peer /path/to/other.jsonl` for another seat from the same controlled session. Only shared confirmed ticks can establish agreement. Supply matching recordings yourself. A native recording alone provides no screen pixels. For paced timings use the existing native frame trace. Its final skipped column explains rows with no submission.

Keep verification manual. Run the focused [testing checks](TESTING.md) and a healthy control beside each failure. Compare optimized builds on the same machine and seed before making a performance claim. The inspector, recording and screenshots cost time.
