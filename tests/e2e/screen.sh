#!/usr/bin/env bash
# shellcheck disable=SC2154 # repo, here, image, target come from common.sh
# Carrova screen-session e2e: two containers on a private Docker bridge.
# "sharer" runs `cargo xtask screen-probe serve` (feature `screen-probe`,
# dev tooling, never shipped): it offers a pair-only code and hosts the
# supervisor with screen sessions on and the fake capture (numbered VP8
# frames; no display needed). "viewer" pairs with the real CLI, then
# `screen-probe view` hosts its supervisor with a counting frame sink that
# acks every frame. Everything between them is the real link: QUIC, the
# Screen/Video lanes, credits and rate control.
#
# 1. sharer `screen=on` (no ask): the viewer gets a config first, then
#    frames in order with keyframes; the sharer's real CLI sees the session
#    in `link status` and ends it with `screen stop`; both sides report the
#    end with reason User.
# 2. sharer `screen=off`: a new view request is refused.
#
# Only counts, order and reasons are checked; frames never reach a file.
#
# Usage: tests/e2e/screen.sh   (or `just e2e --screen`)
# Env: E2E_TIMEOUT (120, seconds per container command)
set -euo pipefail
# shellcheck source-path=SCRIPTDIR source=common.sh
. "$(dirname "$0")/common.sh"

run_id=$$
net="carrova-e2e-screen-$run_id"
label="carrova-e2e-screen=$run_id"
t_run=${E2E_TIMEOUT:-120}
out=""

cleanup() {
  docker ps -aq --filter "label=$label" | xargs -r docker rm -f >/dev/null 2>&1 || true
  docker network rm "$net" >/dev/null 2>&1 || true
  [ -z "${work:-}" ] || rm -rf "$work"
}
trap cleanup EXIT
trap 'exit 130' INT TERM

fail() {
  echo "E2E SCREEN FAIL: $*" >&2
  local f
  for f in "$out"/*.out "$out"/*.err; do
    [ -s "$f" ] || continue
    echo "---- $(basename "$f") (last 25 lines)" >&2
    # sharer.out starts with the pairing ticket: never print it.
    if [ "$(basename "$f")" = sharer.out ]; then tail -n +2 "$f"; else cat "$f"; fi | tail -n 25 >&2
  done
  exit 1
}

ctr() { echo "carrova-e2e-screen-$run_id-$1"; }
in_ctr() { docker exec "$(ctr "$1")" timeout "$t_run" bash -euo pipefail -c "$2"; }
bg() { docker exec -d "$(ctr "$1")" bash -c "$3 >/out/$2.out 2>/out/$2.err"; }
poll() { # poll SECS CMD...
  local end=$((SECONDS + $1)); shift
  until "$@"; do [ "$SECONDS" -lt "$end" ] || return 1; sleep 0.2; done
}
sharer_lines() { [ -f "$out/sharer.out" ] && [ "$(wc -l <"$out/sharer.out")" -ge "$1" ]; }
has_output() { [ -s "$out/$1.out" ]; }
# check FILE JQ-EXPR: the JSON in FILE satisfies the jq expression.
check() { jq -e "$2" "$out/$1.out" >/dev/null || fail "$1: expected $2, got $(cat "$out/$1.out")"; }

e2e_setup
out="$work/out"
cargo build -q -p xtask --features screen-probe --manifest-path "$repo/Cargo.toml"
cp "$target/debug/xtask" "$work/bin/"
chmod -R a+rwX "$work"
docker network create "$net" >/dev/null
mkdir -p "$out"; chmod a+rwx "$out"
for role in sharer viewer; do
  docker run -d --name "$(ctr "$role")" --label "$label" --network "$net" --hostname "$role" \
    -v "$work/bin:/carrova/bin:ro" -v "$here:/e2e:ro" -v "$out:/out" "$image" sleep infinity >/dev/null
done

echo "== sharer offers a pair-only code; viewer links with the real CLI"
bg sharer sharer "xtask screen-probe serve"
poll 60 sharer_lines 1 || fail "the sharer never showed a code"
linked="$(in_ctr viewer "carrova devices link '$(sed -n 1p "$out/sharer.out")' --json")" \
  || fail "devices link"
sharer_fp="$(jq -r .linked <<<"$linked")"
poll 30 sharer_lines 3 || fail "the sharer did not finish pairing"
viewer_fp="$(sed -n 2p "$out/sharer.out")"
echo "   linked: sharer $sharer_fp, viewer $viewer_fp"

echo "== sharer always allows viewing; viewer views until the sharer stops it"
# files=ask on both keeps the link dialled whatever screen is set to.
in_ctr sharer "carrova devices features '$viewer_fp' screen=on files=ask >/dev/null" \
  || fail "sharer features"
in_ctr viewer "carrova devices features '$sharer_fp' screen=ask files=ask >/dev/null" \
  || fail "viewer features"
bg viewer view "xtask screen-probe view '$sharer_fp' --seconds 60"
in_ctr sharer "
  for _ in \$(seq 150); do
    carrova link status | grep -q 'is viewing this screen' && break
    sleep 0.2
  done
  carrova link status | grep -q 'is viewing this screen'
" || fail "the sharer's link status never showed the session"
sleep 3
stopped="$(in_ctr sharer "carrova screen stop")" || fail "screen stop"
[ "$stopped" = "Ended 1 screen session." ] || fail "screen stop said: $stopped"
poll 20 has_output view || fail "the viewer printed no summary"
check view '.codec == "vp8" and .width > 0 and .height > 0'
check view '.frames >= 30 and .keyframes >= 1'
check view '.out_of_order == 0 and .before_config == 0'
check view '.ended == "User"'
poll 10 grep -qx 'ended Sharer User' "$out/sharer.out" || fail "the sharer did not report the end"
grep -qx 'live Sharer' "$out/sharer.out" || fail "the sharer never went live"
echo "PASS: $(jq -c '{codec, width, height, frames, keyframes, ended}' "$out/view.out")"

echo "== sharer turns screen off; a new view request is refused"
in_ctr viewer "while pgrep -f 'screen-probe vie[w]' >/dev/null; do sleep 0.2; done" \
  || fail "the first viewer did not exit"
in_ctr sharer "carrova devices features '$viewer_fp' screen=off >/dev/null" || fail "screen=off"
in_ctr viewer "xtask screen-probe view '$sharer_fp' --seconds 5 >/out/refused.out" \
  || fail "the refused view errored"
check refused '.refused | test("Screen is off")'
[ "$(grep -c '^live' "$out/sharer.out")" = 1 ] || fail "the refused request went live"
echo "PASS: $(jq -r .refused "$out/refused.out")"
echo "E2E SCREEN PASSED"
