# Portafolio SQA: auditoría de calidad del módulo `matching`

Auditoría de calidad (inspección estática, pruebas funcionales y pruebas de rendimiento con observabilidad) del módulo de emparejamiento del proyecto Trama, evaluada contra ISO/IEC 25010.

Estructura del repositorio:

| Directorio | Contenido |
|---|---|
| `metrics-static/` | V(G) de McCabe, CBO/LCOM, lizard y clippy (`README.md` con el detalle) |
| `tests-functional/` | Pruebas unitarias (Rust), colección Postman, smoke test, cobertura (`CASOS.md` con el detalle) |
| `tests-performance/` | `docker-compose.yml`, scripts k6, dashboard de Grafana, capturas, resultados y parche de optimización |

## 1. Sistema bajo prueba (SUT)

- **Materia previa:** _completar_
- **Sistema:** servicio de matching de Trama. Dado un estudiante, calcula con qué otros estudiantes es más compatible y devuelve un ranking.
- **Código auditado:** únicamente `src/matching/` (`candidates.rs`, `matrix.rs`, `pipeline.rs`, `result.rs`; 1140 líneas, 41 funciones).
- **Stack:** Rust (edición 2024), axum 0.7 para exponer el módulo por HTTP, serialización con serde/bincode. No usa base de datos: la matriz de usuarios vive en memoria y se persiste en un archivo (snapshot bincode). Datos: 1000 estudiantes de prueba.
- **Arquitectura:** `matrix.rs` guarda a los usuarios con tres índices (por id, por modalidad ordenado por Elo, y por modalidad activa). `candidates.rs` filtra candidatos (modalidad compartida, ventana de Elo, visibilidad). `pipeline.rs` puntúa cada candidato en cinco dimensiones, las combina y devuelve el top-K.
- **Endpoints evaluados** (capa HTTP de demostración, `src/api`, que invoca al módulo):

| Método | Ruta | Función |
|---|---|---|
| GET | `/healthz` | Estado y número de usuarios |
| GET | `/v1/match/{user_id}` | Ranking de compatibilidad de un usuario existente |
| POST | `/v1/match/ingest` | Registra o actualiza un usuario y devuelve su ranking |

Entorno de las mediciones: un solo equipo Linux de 22 hilos y 22 GB de RAM, con el SUT (binario `release`) y k6 en la misma máquina. Los valores absolutos dependen de este equipo; lo comparable son las diferencias entre antes y después.

## 2. Inspección estática

Detalle completo en `metrics-static/README.md`.

| Función | Predicados | V(G) |
|---|---|---|
| `pipeline::match_against_matrix` | 9 | **10** |
| `pipeline::compose_general_score` | 9 | **10** (lizard: 9) |
| `matrix::replay_events` | 8 | **9** |

- V(G) de `match_against_matrix` calculado también sobre el grafo de flujo: N = 17, E = 25, V(G) = E − N + 2 = 10, igual a P + 1.
- Complejidad media por función: 2.7. Máxima: 10. Ninguna supera el umbral de 15.
- Acoplamiento (CBO): `matrix.rs` 25, `pipeline.rs` 21, `candidates.rs` 6, `result.rs` 1. Cohesión de `UserMatrix`: LCOM-HS = 0.73.
- `matrix.rs` (631 líneas) reúne seis responsabilidades (estructura de datos, índices, persistencia, reproducción de eventos Elo, bitácora de auditoría y singleton global). Es el principal candidato a dividirse.
- Clippy: 0 advertencias en `src/matching/`. Duplicación de código (lizard): 0.00 %.
- No se usó SonarCloud; se reemplazó por clippy y lizard, y se revisó el código manualmente.

Deuda técnica relevante:

1. `matrix.rs` concentra demasiadas responsabilidades.
2. `match_against_matrix` tiene 128 líneas y calculaba las cinco dimensiones dos veces por candidato.
3. `ingest_and_match` guardaba el snapshot completo con el lock de escritura tomado.
4. Pesos de la rama `eros` escritos directamente en el código (0.28, 0.20, 0.20, 0.12, 0.20) en lugar de la configuración.
5. Un usuario sin rasgos de personalidad provoca un `panic!` en `dimensions/personal.rs`, que `match_against_matrix` no contiene (hallazgo F-REL-1, sección 6).

## 3. Pruebas funcionales

Detalle en `tests-functional/CASOS.md`.

| Tipo | Casos | Resultado |
|---|---|---|
| Unitarias, caja blanca (`sqa_matching_unit.rs`) | 32 | 32 aprobadas (100 %) |
| Integración y contrato de API (Postman, newman) | 15 solicitudes, 29 aserciones | 29 aprobadas (100 %) |
| Smoke test (`smoke_test.sh`) | 4 verificaciones | 4 aprobadas |

- **Cobertura de líneas de `src/matching/`: 85.3 %** (538 de 631): `candidates.rs` 100 %, `result.rs` 100 %, `pipeline.rs` 83 %, `matrix.rs` 84 %. Las líneas sin cubrir corresponden al singleton global y a la escritura de la bitácora de auditoría.
- Las pruebas cubren los caminos independientes de las funciones más densas, valores frontera (ventana de Elo 0 y `u16::MAX`, `top_k = 0`, puntaje mínimo por encima del tope, ids en los límites de `u32`) y manejo de errores.
- La colección Postman verifica códigos 200, 400, 404, 415 y 422, valida el esquema JSON de la respuesta y encadena variables (el id registrado en el POST se consulta luego con el GET).
- No hay autenticación en el servicio, por lo que no existe respuesta 401 que verificar. La solicitud 14 de la colección documenta ese comportamiento (hallazgo F-SEC-1).

## 4. Rendimiento y observabilidad

Infraestructura: k6 → InfluxDB 1.8 → Grafana 10.4 (`tests-performance/docker-compose.yml`). Perfil operativo: 85 % consultas de ranking, 10 % consultas a usuarios inexistentes, 5 % registros nuevos.

### 4.1 Fórmulas aplicadas

- Throughput = peticiones totales / duración de la prueba.
- Carga teórica λ = N / (T + R̄), con N = 50 VUs, T = 1 s de espera y R̄ ≈ 0.018 s de respuesta media: λ = 50 / 1.018 ≈ **49.1 req/s**. En la meseta se observaron ≈ 50 req/s.
- P95: valor L95 tal que el 95 % de las peticiones responde en un tiempo ≤ L95.
- Tasa de error = peticiones fallidas / peticiones totales × 100.
- Mejora (%) = (antes − después) / antes × 100.

### 4.2 Prueba de carga (línea base, 50 VUs, rampa 30 s, meseta 2 min)

Umbrales: P95 < 500 ms y errores HTTP < 1 %.

| Métrica | Antes | Después |
|---|---|---|
| Peticiones | 7032 | 7092 |
| Throughput medio | 42.5 req/s | 42.9 req/s |
| Latencia P95 | 31.4 ms | **13.2 ms** |
| Latencia P99 | 38.1 ms | 17.5 ms |
| Tasa de error HTTP | 0.00 % | 0.00 % |
| Umbrales | cumplidos | cumplidos |

Capturas: `tests-performance/screenshots/1_carga_antes.png` y `2_carga_despues.png`.

### 4.3 Prueba de estrés (hasta 2500 VUs, espera de 0.2 s)

| Métrica | Antes | Después |
|---|---|---|
| Throughput máximo (ventana de 30 s) | 402 req/s | **666 req/s** |
| Throughput medio de toda la prueba | 281.7 req/s | 435.6 req/s |
| VUs en que el P95 supera 500 ms | ≈ 270 | ≈ 400 |
| Throughput con ≈ 2500 VUs | ≈ 195 req/s | ≈ 355 req/s |
| P95 de toda la prueba | 12.4 s | 8.1 s |
| Errores HTTP | 0 % | 0 % |
| CPU del proceso (máximo) | 1106 % | 1103 % |

Punto de quiebre: el sistema no devuelve errores, pero cuando se supera el pico de throughput las peticiones se encolan, el throughput baja al aumentar los usuarios y la latencia crece hasta decenas de segundos. El proceso no llega a usar los 22 hilos disponibles (≈ 11 hilos en el máximo), lo que apunta a contención de bloqueos y no solo a falta de CPU. Los valores de VUs se leen de ventanas de 30 s y son aproximados.

Observabilidad de recursos: el dashboard incluye un panel con CPU y memoria del SUT junto a VUs, throughput y latencia (`results/*_cpu.csv`, cargados a InfluxDB con `results/cargar_recursos.py`). En la prueba de estrés, la CPU del proceso sube con los VUs hasta ≈ 1100 % (unos 11 hilos) y la memoria residente se mantiene en torno a 150-200 MB; el throughput llega a su máximo y después disminuye aunque la CPU sigue creciendo, que es la señal de contención descrita arriba.

Capturas: `screenshots/3_estres_antes.png` y `4_estres_despues.png`.

## 5. Diagnóstico del cuello de botella y optimización

**Medición que localiza la causa.** Con 400 VUs fijos durante 40 s:

| Mezcla | Throughput | P95 |
|---|---|---|
| Solo consultas (0 % de registros) | 667 req/s | 708 ms |
| 5 % de registros | 384 req/s | 1612 ms |

Con solo un 5 % de peticiones de escritura, el throughput cae 42 % y el P95 se duplica. Los registros son pocos, pero bloquean a todos los lectores.

**Causa raíz 1: bloqueo de escritura durante la persistencia.** `ingest_and_match` (`pipeline.rs`) mantenía el `RwLock` de escritura mientras `save_to` clonaba todos los usuarios, los serializaba y escribía el archivo. Durante ese tiempo ninguna consulta podía avanzar.

**Causa raíz 2: trabajo duplicado.** En el bucle de puntuación se calculaban las cinco dimensiones de cada candidato y después `compose_general_score` las volvía a calcular. Era la mitad del CPU de cada consulta.

**Cambio aplicado** (`tests-performance/optimization/0001-matching-pipeline-lock-y-scoring.patch`, solo toca `pipeline.rs`):

1. El lock de escritura cubre solo el `upsert`. El guardado del snapshot se hace con lock de lectura y bajo un `Mutex` propio que evita que dos guardados simultáneos usen el mismo archivo temporal.
2. Se agregó `compose_from_dimensions`, que combina dimensiones ya calculadas. `compose_general_score` conserva su firma y delega en ella; el bucle del pipeline la usa directamente.

El resultado numérico no cambia: el puntaje de referencia del test dorado es idéntico antes y después del parche (0.3254750492…). Con el parche aplicado, `clippy -D warnings` pasa y la suite del repositorio mantiene sus resultados, con una excepción que ya existía (hallazgo F-TEST-1).

**Resultado, mismas condiciones (400 VUs, 40 s):**

| Mezcla | Throughput antes → después | P95 antes → después |
|---|---|---|
| Solo consultas | 667 → 1258 req/s (+88.6 %) | 708 → 198 ms (−72.0 %) |
| 5 % de registros | 384 → 675 req/s (+75.8 %) | 1612 → 838 ms (−48.0 %) |

Mejora en las pruebas completas: P95 nominal −57.9 % (31.4 → 13.2 ms); pico de throughput en estrés +65.7 % (402 → 666 req/s); P95 global del estrés −34.9 %.

**Pendiente:** con registros la latencia sigue siendo alta bajo saturación. Cada registro reconstruye todos los índices (O(N·M)) y clona la matriz para guardarla. Los siguientes pasos serían actualizar los índices de forma incremental y guardar el snapshot de forma diferida.

El parche no está aplicado al repositorio ni confirmado en git; se midió sobre una copia aislada del código.

## 6. Hallazgos

| ID | Hallazgo | Severidad |
|---|---|---|
| F-REL-1 | Un usuario registrado sin rasgos de personalidad causa `panic!` en `dimensions/personal.rs:143`. El usuario queda en la matriz y toda consulta que lo incluya entre sus candidatos falla (conexión cerrada). Documentado en el test `tc_pipe_14` (`#[should_panic]`). Se disparó durante la auditoría vía `POST /v1/match/ingest` sin `profile_attributes`. | Alta |
| F-SEC-1 | El servicio no autentica: un token inválido recibe 200. CORS permite cualquier origen. Es una API de demostración, pero no debe exponerse así. | Alta |
| F-TEST-1 | `compose_general_score_matches_golden_value_for_known_pair` (`tests/pipeline_scoring.rs`) falla en el estado actual del repositorio: el resultado depende de la fecha del sistema. Falla igual sin el parche. | Media |
| F-ARQ-1 | `matrix.rs` con seis responsabilidades y CBO 25. | Media |
| F-PERF-1 | Persistencia bajo bloqueo de escritura y trabajo duplicado de scoring (sección 5). | Corregido en el parche |

## 7. Matriz de calidad ISO/IEC 25010

| Característica | Evidencia / métrica | Resultado cuantitativo | Calificación (1 a 5) | Diagnóstico técnico |
|---|---|---|---|---|
| Adecuación funcional | Pruebas unitarias, Postman y cobertura | 32/32 y 29/29 aprobadas; cobertura 85.3 % | 4.0 | El comportamiento y los códigos de error son correctos. Resta el `panic` ante usuarios sin rasgos y el test dorado que falla. |
| Eficiencia de desempeño | P95 y throughput en perfil nominal y estrés | P95 = 13.2 ms (nominal, tras la mejora; 31.4 ms antes); pico 666 req/s | 3.5 | Latencia muy baja con carga nominal. Con registros concurrentes aún hay contención y la latencia crece rápido al saturar. |
| Fiabilidad | Errores bajo estrés y manejo de datos incompletos | 0 % de errores HTTP en 2500 VUs; 1 caso de caída por dato inválido | 2.5 | No devuelve errores al saturarse, pero un solo registro incompleto inutiliza consultas de otros usuarios. Falta aislar fallos por candidato. |
| Mantenibilidad | V(G), CBO, deuda técnica | V(G) máx = 10; clippy 0; duplicación 0 %; CBO máx = 25 | 3.5 | Funciones cortas y sin duplicación. Falta separar `matrix.rs` y llevar pesos fijos a configuración. |
| Seguridad | Autenticación y manejo de errores | 0 rutas protegidas de 3; CORS abierto | 1.5 | Sin autenticación ni limitación de peticiones. Los mensajes de error no filtran información interna. |

## 8. Dictamen y conclusiones

**¿Está listo para producción o es «suficientemente bueno»?**
Es suficientemente bueno para una demostración y no está listo para producción. La lógica de ranking es correcta, está bien probada (85 % de cobertura) y es rápida con carga nominal (P95 de 13 ms). Para producción faltan tres cosas: autenticación, aislar el fallo que un registro incompleto provoca en las consultas de otros usuarios, y reducir la contención al registrar usuarios.

**¿Qué deuda técnica y vicios de desarrollo se descubrieron?**
Un módulo (`matrix.rs`) que acumula demasiadas responsabilidades; trabajo repetido en el bucle de puntuación; una escritura a disco hecha con el bloqueo más restrictivo; valores fijos en el código en lugar de configuración; un `panic!` como validación de datos; y un test de referencia que depende de la fecha, por lo que no es reproducible.

**¿Qué aprendizaje de arquitectura y aseguramiento de calidad se obtuvo?**
Medir antes de optimizar: la causa del colapso no estaba en el cálculo de compatibilidad sino en el bloqueo que rodeaba a una escritura poco frecuente (5 % del tráfico). Las pruebas de estrés encontraron un defecto de fiabilidad que las pruebas funcionales no habían cubierto. Y un test que falla sin que nadie lo note indica que la suite no se está ejecutando en cada cambio.

**¿Qué haría a continuación?**
Corregir F-REL-1 (usar un perfil por defecto o excluir al candidato), aplicar el parche, corregir el test dorado fijando la fecha con `TRAMA_NOW_OVERRIDE`, añadir autenticación y actualizar los índices de forma incremental.

## 9. Cómo reproducir

```bash
# desde la raíz del crate
cargo build --release --features http-api

# Funcionales
sqa-portfolio/tests-functional/run_functional.sh              # 32 pruebas
sqa-portfolio/tests-functional/run_functional.sh --coverage   # cobertura (requiere cargo-llvm-cov)
sqa-portfolio/tests-performance/restart_sut.sh                # levanta el SUT en :18080
sqa-portfolio/tests-functional/smoke_test.sh
npx newman run sqa-portfolio/tests-functional/postman_collection.json

# Rendimiento
cd sqa-portfolio/tests-performance
docker compose up -d influxdb grafana                         # Grafana en :3000 (admin/admin)
docker compose run --rm k6 run /scripts/load_test.js
docker compose run --rm k6 run -e THINK=0.2 /scripts/stress_test.js
./run_all.sh before <binario_sin_parche>                      # antes/después completos
```

Notas: `run_functional.sh` copia temporalmente el archivo de pruebas a `tests/` (Cargo solo descubre pruebas de integración allí) y lo elimina al terminar. En Linux con SELinux los volúmenes de Docker usan la opción `z`.
