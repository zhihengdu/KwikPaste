#!/bin/bash
# 仅用于未开启 production-identity 的原生 Release 可执行文件。
set -eu
exe=${1:?KwikPaste binary required}
# 锁屏后 AppKit 可以停止派发帧；跳过本轮，不能用隐藏状态冒充可交互首帧。
check_desktop() {
  if ioreg -n Root -d1 | grep -q 'CGSSessionScreenIsLocked"=Yes'; then
    echo '屏幕已锁定，停止交互采样。' >&2; exit 1
  fi
}
check_desktop
out=$(mktemp -d "${TMPDIR:-/tmp}/kwikpaste-perf.XXXXXX")
echo "$out"
export KWIKPASTE_SELFTEST=1
sw_vers >"$out/system"; file "$exe" >>"$out/system"; shasum -a 256 "$exe" >>"$out/system"
command_probe() { "$exe" --selftest-platform "--selftest-$1" >>"$dir/commands" 2>&1; }
# 等进程自己的事件，不把 sleep 后的空白窗口或上一次回调算成成功。
wait_event() {
  local event=$1 count=$2 step
  for ((step=0;step<150;step++)); do
    if [[ $(grep -c -F "\"event\":\"$event\",\"pid\":$pid," "$dir/events" || :) -ge $count ]]; then return; fi
    kill -0 "$pid"; sleep .05
  done
  echo "missing $event #$count for PID $pid" >&2; exit 1
}
snapshot() {
  kill -0 "$pid"
  ps -p "$pid" -o pid,rss,vsz,%cpu,etime,comm >"$dir/$1.ps"
  ps -M -p "$pid" | tail -n +2 | wc -l >"$dir/$1.threads"
  pgrep -P "$pid" >"$dir/$1.children" || :
  vmmap -summary "$pid" >"$dir/$1.vm" 2>&1 || :
  grep 'Physical footprint:' "$dir/$1.vm"
}
for ((n=1;n<=${ROUNDS:-3};n++)); do
  dir="$out/$n"; mkdir "$dir"
  export KWIKPASTE_SELFTEST_DATA_ROOT="$dir" KWIKPASTE_PROBE_LOG="$dir/events"
  "$exe" --selftest-platform --selftest-ui-panel >"$dir/log" 2>&1 & pid=$!
  trap 'kill "$pid" 2>/dev/null || :' EXIT
  sleep 3
  grep -q 'selftest-platform' "$dir/log" || { cat "$dir/log"; exit 1; }
  wait_event ready 1
  if [[ ${STANDARD:-0} == 1 ]]; then
    command_probe 'settings={"general":{"lowResource":false}}'; sleep 1
  fi
  if [[ ${RECORDS:-0} != 0 ]]; then
    command_probe "seed=$RECORDS"
    for ((i=0;i<300;i++)); do grep -q '"seeded"' "$dir/events" && break; sleep 1; done
    grep -q '"seeded"' "$dir/events"
  fi
  snapshot cold
  check_desktop
  command_probe show; wait_event shown 1; sleep 2; snapshot shown
  command_probe hide; wait_event hidden 1; start=$SECONDS
  for t in ${TIMES:-10 30 60 120 300}; do
    # SECONDS 只有整秒精度，多等一秒，避免在 60 秒回收定时器之前提前采样。
    delay=$((start+t+1-SECONDS)); if ((delay>0)); then sleep "$delay"; fi
    snapshot "hidden$t"
  done
  check_desktop
  command_probe show; wait_event shown 2
  command_probe hide; wait_event hidden 2
  if [[ ${CYCLES:-0} != 0 ]]; then
    for ((i=1;i<=CYCLES;i++)); do
      check_desktop
      command_probe show; wait_event shown "$((i+2))"
      command_probe hide; wait_event hidden "$((i+2))"
    done
    sleep "${SETTLE_SECONDS:-65}"; snapshot cycles
  fi
  if [[ ${PREF_CYCLES:-0} != 0 ]]; then
    for ((i=1;i<=PREF_CYCLES;i++)); do
      check_desktop
      command_probe pref-open; wait_event pref_open "$i"
      command_probe pref-close; wait_event pref_close "$i"
    done
    sleep "${SETTLE_SECONDS:-65}"; snapshot preferences
  fi
  if [[ ${DIAG:-0} == 1 ]]; then
    top -l 2 -pid "$pid" >"$dir/top" || :
    footprint -p "$pid" >"$dir/footprint" 2>&1 || :
    sample "$pid" 2 -file "$dir/sample" || :
    heap "$pid" >"$dir/heap" 2>&1 || :
    leaks "$pid" >"$dir/leaks" 2>&1 || :
  fi
  command_probe quit; wait "$pid"; trap - EXIT
  grep '"event":"shown"' "$dir/events" | sed -n '2p'
done
