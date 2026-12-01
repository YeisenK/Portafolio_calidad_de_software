import http from 'k6/http';
import { check, sleep } from 'k6';
import { Trend, Counter } from 'k6/metrics';

export const BASE = __ENV.BASE_URL || 'http://localhost:18080';
export const USERS = 1000;                       // usuarios del mock (ids 1..1000)
export const INGEST_PCT = Number(__ENV.INGEST_PCT || 5);   // % de iteraciones que hacen POST ingest
export const THINK = Number(__ENV.THINK || 1);   // think time T (s)

export const tMatch = new Trend('t_get_match', true);
export const tIngest = new Trend('t_post_ingest', true);
export const bad = new Counter('unexpected_status');

http.setResponseCallback(http.expectedStatuses(200, 404));

const JSON_H = { headers: { 'Content-Type': 'application/json' } };

function ingestBody(id) {
  return JSON.stringify({
    user_id: id,
    profile: { display_name: `k6-${id}`, first_name: 'k6', last_name: 'user', career_id: 'MADF',
               semester: 1 + (id % 9), university_id: 'UAO', gender: id % 2 ? 'F' : 'M', birth_date: '2004-05-17' },
    preferences: { modes: ['study', 'social'], goals: ['Competition Team'], skills: ['Robotics'] },
    profile_attributes: [
      { attribute_type: 'personality_trait', value: 'adaptable' },
      { attribute_type: 'personality_trait', value: 'reflexivo' },
    ],
  });
}

// Perfil operativo: 85 % consulta de matches de usuario existente,
// 10 % consulta de usuario inexistente (404 esperado), INGEST_PCT % ingest.
export function operationalProfile() {
  const r = Math.random() * 100;
  if (r < INGEST_PCT) {
    const id = 1_000_000 + __VU * 100_000 + __ITER;
    const res = http.post(`${BASE}/v1/match/ingest`, ingestBody(id), { ...JSON_H, tags: { ep: 'ingest' } });
    tIngest.add(res.timings.duration);
    if (!check(res, { 'ingest 200': (x) => x.status === 200 })) bad.add(1);
  } else if (r < INGEST_PCT + 10) {
    const res = http.get(`${BASE}/v1/match/${4_000_000_000 + Math.floor(Math.random() * 1000)}`, { tags: { ep: 'match_404' } });
    if (!check(res, { '404': (x) => x.status === 404 })) bad.add(1);
  } else {
    const id = 1 + Math.floor(Math.random() * USERS);
    const res = http.get(`${BASE}/v1/match/${id}`, { tags: { ep: 'match' } });
    tMatch.add(res.timings.duration);
    if (!check(res, { 'match 200': (x) => x.status === 200 })) bad.add(1);
  }
  sleep(THINK);
}

function fmt(m, keys) {
  return keys.filter((k) => m[k]).map((k) => `${k}: ` + Object.entries(m[k].values).map(([a, b]) => `${a}=${(+b).toFixed(2)}`).join(' ')).join('\n');
}
function walkChecks(g, out) {
  (g.checks || []).forEach((c) => out.push(`  ${c.name}: pass=${c.passes} fail=${c.fails}`));
  (g.groups || []).forEach((x) => walkChecks(x, out));
  return out;
}
export function summary(name, data) {
  const txt = ['== RESUMEN ' + name + ' ==',
    fmt(data.metrics, ['http_req_duration', 't_get_match', 't_post_ingest', 'http_req_failed', 'http_reqs', 'iterations', 'vus_max', 'unexpected_status']),
    'checks:', ...walkChecks(data.root_group, [])].join('\n');
  return { [`/results/${name}.json`]: JSON.stringify(data, null, 2), stdout: txt + '\n' };
}
