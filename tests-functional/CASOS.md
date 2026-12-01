# Dimensión 2 — Casos de prueba funcionales (SUT: `src/matching/`)

Ejecución: `./run_functional.sh` (unitarias), `./run_functional.sh --coverage`, `./smoke_test.sh`, y Postman con newman.
Evidencia: `resultado_unitarias.txt`, `coverage_summary.txt`, `coverage_html/`, `newman_report.json`, `resultado_smoke.txt`.

## 1. Resumen

| Suite | Casos | Aprobados | Tasa |
|---|---|---|---|
| Unitarias caja blanca (`sqa_matching_unit.rs`) | 32 | 32 | 100 % |
| Postman/newman (requests) | 15 | 15 | 100 % |
| Postman/newman (aserciones) | 29 | 29 | 100 % |
| Smoke test | 4 checks | 4 | 100 % |

Nota: `tc_pipe_14` es `#[should_panic]`; "aprueba" porque documenta el defecto **F-REL-1** (usuario sin `personality_traits` → `panic!()` en `dimensions/personal.rs`, sin aislamiento en `match_against_matrix`). Debe invertirse al corregirlo.

## 2. Pruebas unitarias (32)

| ID | Función / camino cubierto | Tipo | Resultado esperado |
|---|---|---|---|
| tc_cand_01 | `shared_modality_indices`, sin modalidades canónicas | Caja blanca | Vec vacío |
| tc_cand_02 | `shared_modality_indices`, orden canónico vs orden del usuario | Caja blanca | `[1, 5]` ordenado canónicamente |
| tc_cand_03 | `elo_window` vs oráculo por fuerza bruta; w ∈ {0, d−1, d, d+1, 200, u16::MAX} | Valor frontera | Mismo conjunto que el oráculo; sin el propio usuario |
| tc_cand_04 | `cold_start_candidates` | Caja blanca | Sin duplicados ni el propio usuario |
| tc_cand_05 | `connectivity_admits` (Active/Paused/Invisible) | Caja blanca | Solo rechaza `Invisible` |
| tc_pipe_01 | `match_against_matrix`, usuario inexistente | Caja blanca | `top_general` vacío, `cold_start=false` |
| tc_pipe_02 | `match_against_matrix`, sin modalidades canónicas | Caja blanca | Resultado vacío |
| tc_pipe_03 | top-K con k ∈ {1,3,5} | Valor frontera | ≤ k, orden desc, sin el propio usuario |
| tc_pipe_04 | top-K con k = 0 | Valor frontera | Todas las listas vacías |
| tc_pipe_05 | `min_general_score` = 10.0 (> cap) | Valor frontera | Nadie supera el umbral → vacío |
| tc_pipe_06 | Rango de scores | Caja blanca | Finitos, ≥ 0 y ≤ `score_cap` |
| tc_pipe_07 | Filtro de conectividad + cold-start | Caja blanca | Invisible excluido, Paused incluido, `cold_start=true` |
| tc_pipe_08 | `apply_nu_elo_per_modality` (Elo 600/1500/2400, score 0 y 10) | Valor frontera | Monótono, respeta cap, 0 → 0 |
| tc_pipe_09 | `compose_general_score` sobre 30 pares | Caja blanca | Finito y en `[0, score_upper_bound]` |
| tc_pipe_10 | Boost de género | Caja blanca | +`gender_boost_amount` solo si opuesto y bajo umbral |
| tc_pipe_11 | `MatchOptions::from_config` | Caja blanca | Refleja el TOML |
| tc_pipe_12 | `apply_nu_elo_for_candidate` (legacy), usuario sin historial | Caja blanca / frontera | Dentro de `[0, cap]`, sin panic |
| tc_pipe_13 | Rama eros en `compose_general_score` | Caja blanca | Score finito ≤ cota con y sin eros |
| tc_pipe_14 | Usuario sin rasgos de personalidad | Defecto conocido | Panic (F-REL-1), `#[should_panic]` |
| tc_res_01 | `MatchResults::empty` + serialización | Caja blanca | JSON con 5 listas vacías |
| tc_mat_01 | `detect_drift` (0/0, igual, menor, mayor) | Valor frontera | `None` si iguales; `Some` con ambas cifras |
| tc_mat_02 | `upsert` nuevo vs existente | Caja blanca | len+1, versión 1 → 2, tamaño estable |
| tc_mat_03 | Índices tras bootstrap | Caja blanca | `by_modality` y `by_modality_active` ordenados |
| tc_mat_04 | `save_to` / `load_from` ida y vuelta | Caja blanca | Mismo tamaño y Elo |
| tc_mat_05 | `load_from` archivo inexistente | Caja blanca | `NotFound` |
| tc_mat_06 | `load_from` basura y `schema_version` ajeno | Valor frontera | `InvalidData` en ambos |
| tc_mat_07 | `load_or_bootstrap` sin archivo | Caja blanca | Bootstrap y snapshot creado |
| tc_mat_08 | `replay_events` vacío | Valor frontera | Auditoría vacía |
| tc_mat_09 | `replay_events`: modalidad desconocida / actor / target inexistentes | Caja blanca (let-else) | Eventos omitidos |
| tc_mat_10 | `replay_events` Like vs Match | Caja blanca | Like mueve solo al target; Match emite 2 entradas y mueve a ambos |
| tc_mat_11 | `replay_events` 400 Pass (clamp) | Valor frontera | Elo < 1500 y ≥ `rating_min` |
| tc_mat_12 | `configured_path` | Caja blanca | Ruta no vacía |

## 3. Caminos linealmente independientes de `match_against_matrix`

V(G) = 10 (9 predicados + 1) → 10 caminos base.

| # | Camino | Test |
|---|---|---|
| 1 | Camino base: warm, candidatos, todos puntuados | tc_pipe_03, tc_pipe_06 |
| 2 | `matrix.get(user)` = None | tc_pipe_01 |
| 3 | `shared_mods` vacío | tc_pipe_02 |
| 4 | `cold_start` = true (scan completo) | tc_pipe_07, tc_mat_10 (usuarios nuevos) |
| 5 | Rama no-cold: bucle por modalidades (`elo_window`) | tc_pipe_03 (usuario 1 con historial) |
| 6 | Bucle interno de `elo_window` con 0 iteraciones | tc_cand_03 (w=0) |
| 7 | Candidato `matrix.get(cid)` = None | Parcial: no alcanzable con la API pública (índices consistentes) |
| 8 | `ranked.is_nan()` | Parcial: no hay forma de inyectar NaN; sin test |
| 9 | `ranked < min_general_score` | tc_pipe_05 |
| 10 | Candidato aceptado y `push` | tc_pipe_03, tc_pipe_04 |

Los caminos 7 y 8 son defensivos y inalcanzables sin mocks; explican parte de las líneas sin cubrir.

## 4. Colección Postman (15 requests, 29 aserciones)

Base `http://localhost:18080`; variables encadenadas `known_user_id`, `new_user_id`, `first_candidate`, `users_in_matrix`.

| # | Request | Esperado | Aserciones clave |
|---|---|---|---|
| 01 | GET /healthz | 200 | status ok, users>0, latencia<500 ms |
| 02 | GET /v1/match/{known} | 200 | JSON Schema, orden desc, sin self, ≤50 |
| 03 | GET /v1/match/999999 | 404 | cuerpo `{error}` |
| 04 | GET /v1/match/abc | 400 | status |
| 05 | GET /v1/match/-1 | 400 | frontera inferior u32 |
| 06 | GET /v1/match/4294967296 | 400 | frontera superior u32 |
| 07 | POST /v1/match/ingest válido | 200 | eco de id, cold_start, candidatos, <1000 ms; guarda `first_candidate` |
| 08 | GET /v1/match/{new_user_id} | 200 | encadenado; mismo top-1 (determinismo) |
| 09 | POST ingest `modes=[]` | 422 | mensaje de validación |
| 10 | POST ingest sin `profile` | 422 | status |
| 11 | POST ingest JSON malformado | 400 | status |
| 12 | POST ingest sin Content-Type JSON | 415 | status |
| 13 | POST ingest solo `gaming` | 200 | `top_general` vacío |
| 14 | GET con `Authorization: Bearer` inválido | 200 | Documenta hallazgo F-SEC-1 |
| 15 | OPTIONS preflight | — | `allow-origin: *` |

Resultado newman: requests 15/15, aserciones 29/29, 0 fallos.

## 5. Smoke test (`smoke_test.sh`)

Espera hasta 15 s a `/healthz`; verifica healthz 200, `status=ok`, `GET /v1/match/1` 200 y `/v1/match/999999` 404. Resultado: `SMOKE OK` (4/4).

## 6. Cobertura de líneas (`cargo llvm-cov`, solo `src/matching/`)

| Archivo | Líneas cubiertas / totales | % |
|---|---|---|
| candidates.rs | 44 / 44 | 100 % |
| matrix.rs | 308 / 365 | 84.4 % |
| pipeline.rs | 178 / 214 | 83.2 % |
| result.rs | 8 / 8 | 100 % |
| **Total** | **538 / 631** | **85.3 %** |

Sin cubrir principalmente: singleton `matrix()`, `match_for_user`, `ingest_and_match` (usan estado global), `persist_audit_log` y ramas defensivas (caminos 7 y 8). Informe HTML en `coverage_html/`. La cobertura se midió antes de añadir `tc_pipe_14`.

## 7. Hallazgos de la fase funcional

- **F-REL-1**: usuario sin `personality_traits` → `panic!()` en `dimensions/personal.rs:143`; un registro así "envenena" las consultas cuyos candidatos lo incluyan (evidencia: tc_pipe_14 y logs del servidor).
- **F-TEST-1**: el test dorado `compose_general_score_matches_golden_value_for_known_pair` (`tests/pipeline_scoring.rs`) **falla en HEAD** (obtiene 0.3255 vs 0.3698 esperado) porque el resultado depende de la fecha del sistema; ni siquiera `TRAMA_NOW_OVERRIDE` con la fecha original lo reproduce. Pre-existente; no es regresión de esta auditoría.
- **F-SEC-1**: la API demo no tiene autenticación; un token inválido recibe 200, por lo que las aserciones 401 no son posibles (request 14 lo documenta). CORS abierto (request 15).
