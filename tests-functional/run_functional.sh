#!/usr/bin/env bash
# Ejecuta la suite unitaria SQA + cobertura de src/matching/*.rs.
# Cargo solo descubre integration tests en tests/, así que se copia el
# archivo de forma temporal y se elimina al terminar (no deja rastro).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../../.." && pwd)"      # raíz del crate
cd "$ROOT"
cp "$HERE/sqa_matching_unit.rs" tests/sqa_matching_unit.rs
trap 'rm -f tests/sqa_matching_unit.rs' EXIT
if [ "${1:-}" = "--coverage" ]; then
  cargo llvm-cov --test sqa_matching_unit --ignore-filename-regex '(dimensions|shared|elo|config|output|observability|db|cron|serve|api|mock)/' \
     --summary-only 2>&1 | tee "$HERE/coverage_summary.txt"
  cargo llvm-cov report --ignore-filename-regex '(dimensions|shared|elo|config|output|observability|db|cron|serve|api|mock)/' --html --output-dir "$HERE/coverage_html" >/dev/null
else
  cargo test --test sqa_matching_unit 2>&1 | tee "$HERE/resultado_unitarias.txt"
fi
