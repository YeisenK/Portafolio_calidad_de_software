#!/usr/bin/env bash
# Reinicia el SUT con una matriz limpia (reproducibilidad entre corridas).
# Uso: ./restart_sut.sh [ruta_binario]   (default: target/release/Matching_Service)
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"
BIN="${1:-$ROOT/target/release/Matching_Service}"
PIDF=/tmp/sqa_sut.pid
[ -f $PIDF ] && kill "$(cat $PIDF)" 2>/dev/null || true
for p in $(ss -ltnp 2>/dev/null | grep ":18080 " | grep -o "pid=[0-9]*" | cut -d= -f2); do kill "$p" 2>/dev/null || true; done
sleep 1
export TRAMA_USER_MATRIX_PATH=/tmp/sqa_matrix.bin
rm -f "$TRAMA_USER_MATRIX_PATH"
cd "$ROOT"
setsid nohup "$BIN" serve-http --port 18080 > /tmp/sqa_sut.log 2>&1 &
echo $! > $PIDF
for i in $(seq 1 20); do curl -s -m 1 localhost:18080/healthz >/dev/null && { echo "SUT listo (pid $(cat $PIDF))"; exit 0; }; sleep 1; done
echo "SUT no arrancó"; exit 1
