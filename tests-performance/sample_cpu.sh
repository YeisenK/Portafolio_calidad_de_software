#!/usr/bin/env bash
# Muestrea %CPU y RSS del SUT cada 5 s → results/<tag>_cpu.csv
TAG=$1; OUT="$(dirname "$0")/results/${TAG}_cpu.csv"; echo "t,cpu_pct,rss_mb" > "$OUT"
PID=$(cat /tmp/sqa_sut.pid)
while kill -0 "$PID" 2>/dev/null; do
  ps -o %cpu=,rss= -p "$PID" | awk -v t="$(date +%s)" '{printf "%s,%s,%.0f\n", t,$1,$2/1024}' >> "$OUT"; sleep 5
done
