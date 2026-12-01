#!/usr/bin/env bash
# Corre load + stress para una variante del SUT.
# Uso: ./run_all.sh <before|after> <ruta_binario>
set -euo pipefail
cd "$(dirname "$0")"
TAG=$1; BIN=$2
docker compose up -d influxdb grafana >/dev/null
./restart_sut.sh "$BIN"
(./sample_cpu.sh ${TAG}_load &) ; sleep 1
docker compose run --rm k6 run --tag testid=${TAG}_load -e TAG=$TAG /scripts/load_test.js > results/${TAG}_load_console.txt 2>&1 || true
./restart_sut.sh "$BIN"
(./sample_cpu.sh ${TAG}_stress &) ; sleep 1
docker compose run --rm k6 run --tag testid=${TAG}_stress -e TAG=$TAG -e THINK=0.2 /scripts/stress_test.js > results/${TAG}_stress_console.txt 2>&1 || true
echo done > results/${TAG}_DONE
