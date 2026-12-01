// Prueba de estrés: escala agresiva de VUs hasta el punto de quiebre.
// Sin think time largo (THINK=0.2) para empujar el throughput.
import { operationalProfile, summary } from './common.js';

export const options = {
  stages: [
    { duration: '30s', target: 100 },
    { duration: '30s', target: 300 },
    { duration: '30s', target: 600 },
    { duration: '30s', target: 1000 },
    { duration: '30s', target: 1500 },
    { duration: '30s', target: 2500 },
    { duration: '20s', target: 0 },
  ],
  // Los umbrales aquí NO abortan: se quiere observar la degradación.
  thresholds: {
    http_req_duration: [{ threshold: 'p(95)<500', abortOnFail: false }],
    http_req_failed:   [{ threshold: 'rate<0.01', abortOnFail: false }],
  },
  summaryTrendStats: ['avg', 'min', 'med', 'p(90)', 'p(95)', 'p(99)', 'max'],
};
export default operationalProfile;
export function handleSummary(d) { return summary(__ENV.TAG ? `stress_${__ENV.TAG}` : 'stress', d); }
