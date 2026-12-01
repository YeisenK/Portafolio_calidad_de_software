#!/usr/bin/env bash
# Prueba de humo: ¿el backend arrancó y responde? (usar ANTES de las pruebas profundas)
# Uso: BASE_URL=http://localhost:18080 ./smoke_test.sh
set -u
BASE_URL="${BASE_URL:-http://localhost:18080}"
fail=0
check() { # nombre esperado_http url
  code=$(curl -s -o /tmp/smoke_body -m 3 -w '%{http_code}' "$3" || echo 000)
  if [ "$code" = "$2" ]; then echo "PASS  $1 ($code)"; else echo "FAIL  $1 (esperado $2, obtenido $code)"; fail=1; fi
}
for i in $(seq 1 15); do curl -s -m 1 -o /dev/null "$BASE_URL/healthz" && break; sleep 1; done
check "healthz responde"            200 "$BASE_URL/healthz"
grep -q '"status":"ok"' /tmp/smoke_body && echo "PASS  healthz status=ok" || { echo "FAIL  healthz status"; fail=1; }
check "match usuario conocido"      200 "$BASE_URL/v1/match/1"
check "usuario inexistente es 404"  404 "$BASE_URL/v1/match/999999"
[ $fail = 0 ] && echo "SMOKE OK" || { echo "SMOKE FALLÓ"; exit 1; }
