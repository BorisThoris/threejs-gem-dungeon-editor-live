---
name: check-web
description: Prove that Gem Dungeon's web version still builds and plays in Chrome, on WebGL 2 and on WebGPU, and how big the download is. Load it after touching the renderer, shaders, the shell, input, storage, dependencies or index.html, and before a deploy. For pictures of the game itself use look-at-game.
---
# Check the web version

## 1. The quick checks
```bash
cargo check -p gem_dungeon --target wasm32-unknown-unknown --lib
npm run check:wgsl
```
The first finds what does not compile for the web: a clock, a thread or a file where there is none. Three minutes the first time.
The second, for a change to a shader, has Chrome's own reader take all of them, for what naga lets through and Chrome refuses. Two seconds, no build
and no graphics card; the first time ever it fetches 130 MB. Right is `Chrome takes N of N shaders`; else it names the file and the line.
**They are enough** when the change is in rules, content, words or sound and native tests pass. It does not ask whether a shader goes over to WebGL 2 or fits its
pipeline: a changed shader needs sections 2 to 4. **They are not** enough when you touched `crates/render`, `crates/game`, `index.html`, `scripts/build-web.mjs`, `Cargo.toml` or the `web` profile.

## 2. Build it, after your last edit

The checks below play what is in `dist/`, not the code beside it. They refuse one that is older than its source; `--as-built` plays an old one
all the same, and that says nothing of your change.

```bash
ls node_modules/binaryen node_modules/playwright-core
node scripts/build-web.mjs
```
If they are not there, link them from another checkout of this project: `ln -s <other checkout>/node_modules node_modules`. Do not install a
second copy, and never into `/opt/node22`. The build takes three or four minutes, most of it the shrinking at the end, and writes `dist/`.
It ends with the sizes; the one with brotli is what players wait for. Say so if yours is a tenth more than that of the commit you started from. `not shrunk further` means binaryen was not found: such a size says nothing.

## 3. WebGL 2, in the Linux VM
```bash
unset DISPLAY WAYLAND_DISPLAY PULSE_SERVER
gpuq node scripts/check-web.mjs --flags "$(gpu-chromium-flags)" --gpu "RTX 3090" --webgl --shot <your folder>/web.png
```
Half a minute. The bot plays seed 7 for 12 seconds. Add `--phone` to the same line, and it plays on a phone's screen, sees that it is sharp and starts a run by touch; `--mouse` starts one by hand. When it is right:
```
[web 6s] WebGL 2 asked for. This browser's WebGL 2: ANGLE (Microsoft Corporation, D3D12 (NVIDIA GeForce RTX 3090), ..
[web 11s] loaded, 9.6 s after the page was asked for: game-59aaa29228.wasm
[log] autoplay: 349 frames in 12.0s, 13.86 ms of work each, .. (gl), ..
[web 22s] passed
```
A `worst gap` of a quarter of a second is usual here. Speed is not judged by this: the machine is shared, and `cost` (in `judge-balance`) measures it.
Pictures of further steps have `-mouse` or `-touch-webgl` in the name.

## 4. WebGPU
```bash
npm run check:webgpu
```
Half a minute, on the same `dist/`. Chrome in the VM has no WebGPU on the card, so here the game plays to a stand-in that writes every call down, and
Chrome's WebGPU, without a card, then checks them all: shaders, pipelines, bindings, draws. Right is `Dawn objects to nothing`, with hundreds of frames and
thousands of draws on the line before it. `never drawn with:` names pipelines the bot had no use for: if yours is among them, it was
it was
made but not tried in a draw (`hand` usually is, for the bot). **It draws no picture.** Only when WebGPU's own picture or speed matters, run Windows' Chrome in the private station:
```bash
W=/mnt/d/agent-work/gem-dungeon/<date>-<task>/web
mkdir -p $W/node_modules && cp -r dist scripts package.json $W/ && cp -rL node_modules/playwright-core $W/node_modules/
/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe -NoProfile -NonInteractive -WindowStyle Hidden -Command "& 'D:\gha-runners\headless-tools\Start-IsolatedProcess.ps1' -FilePath 'C:\Windows\System32\cmd.exe' -ArgumentString '/c node scripts\check-web.mjs --both --mouse --shot win.png > check.log 2>&1' -WorkingDirectory '$(wslpath -w $W)'; exit \$LASTEXITCODE"
echo "exit $?"; cat $W/check.log
```
It must say `RTX 3090`, `WebGPU: nvidia`, an `autoplay:` line with `(webgpu)`, one with `(gl)`, and `passed`. `gpuq` does not reach Windows: if a
game or another long job has the card, wait. Never start this Chrome outside the station. Remove the copy afterwards.

## 5. What is a fault and what is noise
| line | |
|---|---|
| `Error while parsing WGSL`, `[Invalid ..`, `GL_INVALID`, any `[error]` or `[page error]` | a fault: the check fails on it by itself |
| `the picture is nearly empty` | a fault: it counts frames and draws nothing |
| `it played on another backend` | a fault: it fell back |
| `no graphics card`, `not on RTX 3090`, `draws on the processor` | not the game: the flags, or `GALLIUM_DRIVER` is not `d3d12`. Nothing was measured |
| `the mouse was refused once` | noise, if `mouse: taken` follows |
| `No available adapters`, `powerPreference .. ignored`, `GPU stall due to ReadPixels` | noise |
| `listen EADDRINUSE` | only with `--port`: somebody else's build is on that port, and **that is what was played**, whatever it says at the end. Leave `--port` out and it finds a free one |

To see that a check notices: `+ fwidth(m.uv.x) * 0.0` inside an `if` on something that differs from pixel to pixel, in `ui.wgsl`, is refused by `check:wgsl`.

**It works when** it says `passed`, without `--as-built`, the `.wasm` in the `loaded` line is the one in `ls dist/*.wasm`, and you have looked at the picture. For a
change to the renderer, `check:webgpu` objects to nothing as well. `dist/` and the link are ignored by git.
