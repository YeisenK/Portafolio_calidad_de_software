// Prueba de carga (línea base). Perfil nominal: 50 VUs, think time 1 s.
// Umbrales obligatorios: P95 < 500 ms y errores HTTP < 1 %.
import { operationalProfile, summary } from './common.js';

export const options = {
  stages: [
    { duration: '30s', target: 50 },   // rampa de subida
    { duration: '2m',  target: 50 },   // meseta nominal
    { duration: '15s', target: 0 },    // rampa de bajada
  ],
  thresholds: {
    http_req_duration: ['p(95)<500'],
    http_req_failed:   ['rate<0.01'],
    unexpected_status: ['count==0'],
  },
  summaryTrendStats: ['avg', 'min', 'med', 'p(90)', 'p(95)', 'p(99)', 'max'],
};
export default operationalProfile;
export function handleSummary(d) { return summary(__ENV.TAG ? `load_${__ENV.TAG}` : 'load', d); }
