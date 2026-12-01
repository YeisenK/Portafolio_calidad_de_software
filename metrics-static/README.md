# Dimensión 1: inspección estática de `src/matching/`

Herramientas: `lizard` (CCN, duplicación), `clippy`, script propio `analyze_oo.py` (CBO/LCOM). Salidas crudas: `lizard.txt`, `clippy.txt`, `oo_metrics.json`.
Alcance: `candidates.rs`, `matrix.rs`, `pipeline.rs`, `result.rs` (1140 líneas, 41 funciones, NLOC 817, CCN medio 2.7, CCN máx 10).

## 1. Complejidad ciclomática de McCabe

V(G) = P + 1 = E − N + 2P (P = nº de predicados binarios; `match` de n brazos aporta n−1; `&&`/`||` y or-patterns cuentan como predicados).

| # | Función | Predicados | V(G) manual | lizard |
|--|--|--|--|--|
| 1 | `pipeline::match_against_matrix` | 9 | 10 | 10 |
| 2 | `pipeline::compose_general_score` | 9 | 10 | 9 |
| 3 | `matrix::replay_events` | 8 | 9 | 9 |

La diferencia en (2) es que lizard no cuenta el or-pattern de `matches!(Male,Female | Female,Male)`.

### 1.1 `match_against_matrix`; nodos predicado
P1 `match matrix.get(user_id)` (None) · P2 `if shared_mods.is_empty()` · P3 `if cold_start` · P4 `for m_idx in shared_mods` · P5 `for cid in elo_window(..)` · P6 `for cid in candidate_ids` · P7 `match matrix.get(*cid)` (None→continue) · P8 `if ranked.is_nan()` · P9 `if ranked < min_general_score`.

CFG (bloques básicos):
N1 entrada+get(P1) · N2 return vacío · N3 shared_mods+P2 · N4 return vacío · N5 cold_threshold+P3 · N6 cold_start_candidates · N7 cabeza for m (P4) · N8 cabeza for cid (P5) · N9 `set.insert` · N10 join+filtro connectivity+cabeza for cid (P6) · N11 `matrix.get` (P7) · N12 5 dimensiones+ν_elo+P8 · N13 `error!` NaN · N14 P9 · N15 `scored.push` · N16 top-K+resultado · N17 salida.

Aristas (E=25): 1→2, 1→3, 2→17, 3→4, 3→5, 4→17, 5→6, 5→7, 6→10, 7→8, 7→10, 8→9, 8→7, 9→8, 10→11, 10→16, 11→10, 11→12, 12→13, 12→14, 13→10, 14→10, 14→15, 15→10, 16→17.

V(G) = E − N + 2P = 25 − 17 + 2 = 10 = 9 + 1.

### 1.2 `compose_general_score`
Predicados: `&&` (eros s1·s2) · `if eros_active` · `if let Some(s_eros)` · or-pattern de `matches!` · `if opposite_gender` · `&& result < umbral` · `if result > upper` · `else if < low` · `else if > high` Son 9 predicados, V(G) = 10.

### 1.3 `replay_events`
Predicados: `if events.is_empty()` · `for ev` · 3× `let … else` (modalidad, actor, target) · `match ev.action` (4 brazos = 3) Son 8 predicados, V(G) = 9.

### 1.4 Tabla completa (lizard)
| NLOC | CCN | tokens | param | líneas | función@líneas@archivo |
|--:|--:|--:|--:|--:|---|
| 9 | 3 | 80 | 1 | 9 | shared_modality_indices@28-36@candidates.rs |
| 22 | 3 | 171 | 4 | 24 | elo_window@44-67@candidates.rs |
| 11 | 4 | 78 | 2 | 11 | cold_start_candidates@72-82@candidates.rs |
| 3 | 1 | 24 | 1 | 3 | connectivity_admits@88-90@candidates.rs |
| 6 | 1 | 42 | 0 | 6 | matrix@39-44@matrix.rs |
| 22 | 1 | 143 | 1 | 28 | from_student@90-117@matrix.rs |
| 8 | 1 | 63 | 0 | 8 | default@138-145@matrix.rs |
| 37 | 4 | 235 | 0 | 46 | bootstrap_from_mocks@158-203@matrix.rs |
| 25 | 5 | 175 | 1 | 28 | replay_events_from_repository@208-235@matrix.rs |
| 99 | 9 | 717 | 2 | 113 | replay_events@241-353@matrix.rs |
| 8 | 1 | 69 | 1 | 8 | with_capacity@355-362@matrix.rs |
| 6 | 1 | 56 | 2 | 6 | insert_initial@364-369@matrix.rs |
| 22 | 6 | 190 | 1 | 22 | rebuild_indices@372-393@matrix.rs |
| 3 | 1 | 42 | 2 | 3 | get@395-397@matrix.rs |
| 3 | 1 | 17 | 1 | 3 | len@399-401@matrix.rs |
| 3 | 1 | 17 | 1 | 3 | is_empty@406-408@matrix.rs |
| 3 | 1 | 24 | 2 | 3 | modality_index@412-414@matrix.rs |
| 3 | 1 | 24 | 2 | 3 | modality_active_ids@417-419@matrix.rs |
| 3 | 1 | 24 | 2 | 3 | user_at@422-424@matrix.rs |
| 24 | 6 | 146 | 1 | 24 | load_or_bootstrap@429-452@matrix.rs |
| 41 | 5 | 280 | 1 | 45 | load_from@457-501@matrix.rs |
| 39 | 8 | 305 | 2 | 44 | save_to@506-549@matrix.rs |
| 4 | 1 | 30 | 0 | 4 | configured_path@553-556@matrix.rs |
| 13 | 2 | 114 | 2 | 13 | upsert@561-573@matrix.rs |
| 4 | 1 | 44 | 1 | 4 | modality_index@589-592@matrix.rs |
| 3 | 1 | 37 | 3 | 3 | clamp_rating@597-599@matrix.rs |
| 14 | 6 | 145 | 1 | 14 | persist_audit_log@604-617@matrix.rs |
| 9 | 2 | 35 | 2 | 9 | detect_drift@623-631@matrix.rs |
| 43 | 9 | 342 | 2 | 48 | compose_general_score@25-72@pipeline.rs |
| 7 | 1 | 88 | 2 | 7 | apply_nu_elo_for_candidate@80-86@pipeline.rs |
| 9 | 1 | 79 | 5 | 9 | weighted_general@88-96@pipeline.rs |
| 6 | 1 | 67 | 3 | 6 | apply_nu_elo_per_modality@101-106@pipeline.rs |
| 9 | 1 | 47 | 0 | 9 | from_config@119-127@pipeline.rs |
| 4 | 1 | 43 | 2 | 4 | match_for_user@134-137@pipeline.rs |
| 25 | 2 | 184 | 2 | 27 | ingest_and_match@145-171@pipeline.rs |
| 113 | 10 | 671 | 3 | 128 | match_against_matrix@185-312@pipeline.rs |
| 3 | 1 | 29 | 2 | 3 | cmp_score_desc@314-316@pipeline.rs |
| 8 | 1 | 82 | 2 | 8 | top_k_general@318-325@pipeline.rs |
| 9 | 1 | 117 | 1 | 9 | @328-336@pipeline.rs |
| 10 | 1 | 101 | 2 | 19 | top_k_per_dimension@327-345@pipeline.rs |
| 8 | 1 | 38 | 2 | 8 | empty@55-62@result.rs |

## 2. Métricas orientadas a objetos (adaptadas a Rust)
Rust no tiene clases: *clase* = `struct`+`impl`; el módulo es la unidad de acoplamiento. CBO = nº de tipos y módulos distintos (no primitivos) de los que depende la unidad.

| Archivo | CBO tipos | CBO módulos | CBO total |
|--|--|--|--|
| `result.rs` | 1 | 0 | 1 |
| `candidates.rs` | 6 | 0 | 6 |
| `pipeline.rs` | 12 | 9 | 21 |
| `matrix.rs` | 16 | 9 | 25 |

Cohesión de `UserMatrix` (17 métodos, 4 campos): uso por campo `users`=12, `by_id`=5, `by_modality`=2, `by_modality_active`=2 ; LCOM-HS = 0.734; LCOM1 = 0 (P=68, Q=68 ⇒ max(P−Q,0)). Métodos que no tocan ningún campo: `replay_events_from_repository`, `with_capacity`, `configured_path`.

Limitación: el script usa regex sobre el texto (no un AST): no sigue llamadas entre métodos (`replay_events_from_repository` delega en `replay_events`) ni constructores/literales, y CBO ignora tipos usados solo por inferencia. Los valores son una cota aproximada; LCOM-HS 0.73 (rango 0–2) indica cohesión moderada, no un fallo claro.

Diagnóstico: `matrix.rs` es un God module. 631 líneas (55 % del SUT), CBO 25 y al menos 6 responsabilidades mezcladas: estructura de datos y tres índices, singleton global `OnceLock<RwLock>`, persistencia bincode, replay de Elo (`replay_events`, 113 líneas, V=9), bootstrap desde mocks y bitácora de auditoría. Recomendación: separar `index.rs`, `snapshot.rs`, `elo_replay.rs`.

## 3. Deuda técnica
- clippy (`--all-targets --features http-api`): 0 advertencias en `src/matching/` (ver `clippy.txt`).
- Duplicación (lizard `-Eduplicate`): 0.00 % (99.60 % código único).
- SonarCloud no se usó (requiere cuenta/token); se sustituye por clippy + lizard + revisión manual.

### Hallazgos
| ID | Sev. | Hallazgo |
|--|--|--|
| S1 | Media | `matrix.rs` God module (ver §2). |
| S2 | Alta | Doble cómputo: `match_against_matrix` calcula las 5 dimensiones y `compose_general_score` las recalcula Esto duplica la CPU por candidato. |
| S3 | Alta | Ingest bajo write lock: `ingest_and_match` mantiene el lock de escritura mientras `save_to` clona y serializa toda la matriz; bloquea a todos los lectores. |
| S4 | Media | Números mágicos en la rama eros (0.28/0.20/0.20/0.12/0.20) hard-coded; el resto viene de `matching.toml`. |
| S5 | Alta | F-REL-1 (corregido): `dimensions::personal::effective_personality_traits` hacía `panic!()` si no había rasgos; el pipeline no aísla el fallo, así que un usuario registrado sin rasgos rompe toda consulta que lo incluya (demostrado con el servidor HTTP; ahora cubierto por `tc_pipe_14`). |
| S6 | Media | `expect("matrix RwLock poisoned")` en `match_for_user`/`ingest_and_match`: un panic con el write lock propaga la caída. |
| S7 | Media | Test dorado `compose_general_score_matches_golden_value_for_known_pair` falla en HEAD: depende de la fecha del sistema (0.3255 vs 0.3698 esperado; cambia con `TRAMA_NOW_OVERRIDE`); por lo que no es reproducible. |
| S8 | Baja | `upsert` reconstruye los 12 índices completos O(N·M) por usuario; `from_student` usa `Utc::now()` (no determinista). |
| S9 | Baja | Casts `as u8/u16/u32` (`candidates.rs:32`, `matrix.rs:299,384,598`): seguros hoy (clamp/rango 12) pero sin `try_from`. |
| S10 | Alta | Seguridad (API que expone el SUT, `src/api`): sin autenticación (un token inválido recibe 200) y CORS abierto `*`. |
