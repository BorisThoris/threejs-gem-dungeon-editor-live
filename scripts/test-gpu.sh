#!/bin/bash
# Called inside gpuq. Only the WebGL gameplay check uses this WSL adapter path.
set -eu
unset DISPLAY WAYLAND_DISPLAY PULSE_SERVER
export GALLIUM_DRIVER=d3d12
case "${1-}" in
  --pixels) pixels=1; shift;;
  --probe|--phone|--yard|'') ;;
  *) echo 'Use --probe, --phone or --yard' >&2; exit 2;;
esac
[[ ${pixels-} ]] || (( $# <= 1 )) || exit 2
status=/mnt/d/agent-work/gpu-guard/status
epoch=$(sed -nE 's/.*epoch=([0-9]+).*/\1/p' "$status")
[[ $epoch =~ ^[0-9]+$ && $(( $(date +%s) - epoch )) -le 30 ]] || { echo 'GPU guard stale. Test not started.' >&2; exit 1; }
card=$(nvidia-smi --query-gpu=name,temperature.gpu,utilization.gpu,memory.free --format=csv,noheader,nounits)
echo "$card"
awk -F, '/RTX 3090/ && $2 ~ /[0-9]/ && $3 ~ /[0-9]/ && $2+0 < 83 && $3+0 < 80 && $4+0 >= 6144 { ready=1 } END { exit !ready }' <<<"$card" || {
  echo 'RTX 3090 busy, hot or below the memory reserve. Test not started.' >&2; exit 1;
}
if [[ ${pixels-} ]]; then
  ETHER_PIXELS_ADMITTED=1 exec node scripts/test-pixels.mjs "$@"
fi
flags=$(gpu-chromium-flags)
exec node scripts/check-web.mjs --webgl --gpu 'RTX 3090' --flags "$flags" --seconds 5 "$@"
