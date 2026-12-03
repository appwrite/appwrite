/*
 * Load test of the macOS runner lease plane: claims (claim, extend, hand back) and
 * log ingestion (256-event batches). Seed it with tests/e2e/Services/Distribution/BenchmarkSeedTest.php
 * and run it as tests/benchmarks/distribution/README.md describes.
 */
import { ENDPOINT } from '../config.js';
import http from 'k6/http';
import exec from 'k6/execution';
import { check } from 'k6';
import { Counter, Trend } from 'k6/metrics';

const SEED = __ENV.APPWRITE_DISTRIBUTION_SEED ? JSON.parse(open(__ENV.APPWRITE_DISTRIBUTION_SEED)) : null;
const BASE = (__ENV.APPWRITE_ENDPOINT || !SEED) ? ENDPOINT : SEED.endpoint;

const RUNNERS = Number(__ENV.APPWRITE_DISTRIBUTION_RUNNERS || 8);
const CAPACITY = Number(__ENV.APPWRITE_DISTRIBUTION_RUNNER_CAPACITY || 2);
const LOG_LEASES = Number(__ENV.APPWRITE_DISTRIBUTION_LOG_LEASES || 4);
const CLAIM_RATE = Number(__ENV.APPWRITE_DISTRIBUTION_CLAIM_RATE || 5);
const LOG_RATE = Number(__ENV.APPWRITE_DISTRIBUTION_LOG_RATE || 2);
const LOG_LINES = Number(__ENV.APPWRITE_DISTRIBUTION_LOG_LINES || 4);
const VUS = Number(__ENV.APPWRITE_BENCHMARK_VUS || 10);
const MAX_VUS = Number(__ENV.APPWRITE_BENCHMARK_MAX_VUS || VUS * 5);
const DURATION = __ENV.APPWRITE_BENCHMARK_DURATION || '1m';

const EVENTS = 256;
const EXTEND_MS = 100000;
const VERSION = 'k6';
const LINE = 'x'.repeat(96);
const TEARDOWN = { responseCallback: http.expectedStatuses({ min: 200, max: 499 }) };

export const claimDuration = new Trend('distribution_claim_duration', true);
export const eventsDuration = new Trend('distribution_events_duration', true);
export const claimLeases = new Counter('distribution_claim_leases');
export const claimConflicts = new Counter('distribution_claim_conflicts');

export const options = {
    scenarios: {
        claims: {
            executor: 'constant-arrival-rate',
            exec: 'claims',
            rate: CLAIM_RATE,
            timeUnit: '1s',
            duration: DURATION,
            preAllocatedVUs: VUS,
            maxVUs: MAX_VUS,
        },
        logs: {
            executor: 'constant-arrival-rate',
            exec: 'logs',
            rate: LOG_RATE,
            timeUnit: '1s',
            duration: DURATION,
            preAllocatedVUs: VUS,
            maxVUs: MAX_VUS,
        },
    },
    thresholds: {
        http_req_failed: ['rate<0.05'],
    },
    summaryTrendStats: ['avg', 'min', 'med', 'max', 'p(90)', 'p(95)', 'p(99)', 'count'],
    teardownTimeout: '5m',
};

const extendedAt = {};
let sequence = 0;

export function setup() {
    if (!SEED) {
        throw new Error('Set APPWRITE_DISTRIBUTION_SEED to the JSON BenchmarkSeedTest wrote.');
    }

    if (RUNNERS < SEED.labels.length) {
        throw new Error(`APPWRITE_DISTRIBUTION_RUNNERS must be at least ${SEED.labels.length}, one runner per seeded label, so every build stays dispatchable.`);
    }

    const runners = [];
    for (let index = 0; index < RUNNERS; index++) {
        runners.push(enrol([SEED.labels[index % SEED.labels.length]], CAPACITY));
    }

    const held = [];
    for (let index = 0; index < LOG_LEASES; index++) {
        const runner = enrol(SEED.labels, 1);
        const claimed = claim(runner, 'setup.claim');
        if (claimed.status !== 201) {
            throw new Error(`No queued lease for the logs scenario: the claim answered ${claimed.status}. Seed more builds or start within five minutes of seeding.`);
        }

        const lease = claimed.json();
        const opened = events(runner, lease, [
            event(lease, 'start', {}),
            event(lease, 'stage', { stage: 'source' }),
            event(lease, 'stage', { stage: 'build' }),
        ], 'setup.events');
        if (opened.status !== 204) {
            throw new Error(`The opening events answered ${opened.status}: ${opened.body}`);
        }

        held.push({ runner, lease });
    }

    return { runners, held };
}

export function claims(data) {
    const runner = data.runners[exec.scenario.iterationInTest % data.runners.length];
    const claimed = claim(runner, 'claim');
    claimDuration.add(claimed.timings.duration);

    if (claimed.status === 204) {
        claimConflicts.add(1);
        return;
    }

    if (!expect(claimed, [201], 'claim')) {
        return;
    }

    claimLeases.add(1);
    const lease = claimed.json();

    const extended = extend(runner, lease, 'extend');
    expect(extended, [200], 'extend');
    check(extended, { 'extend has expiresAt': (response) => typeof response.json('expiresAt') === 'string' && response.json('expiresAt') !== '' });

    const requeued = request('PATCH', leasePath(runner, lease, '/status'), { status: 'queued' }, leaseHeaders(lease), 'requeue');
    expect(requeued, [204], 'requeue');
}

export function logs(data) {
    const { runner, lease } = data.held[exec.scenario.iterationInTest % data.held.length];

    if (Date.now() - (extendedAt[lease.leaseId] || 0) > EXTEND_MS) {
        expect(extend(runner, lease, 'logs.extend'), [200], 'logs.extend');
        extendedAt[lease.leaseId] = Date.now();
    }

    const batch = [];
    for (let index = 0; index < EVENTS; index++) {
        batch.push(event(lease, 'log', { lines: lines(index), stream: 'stdout' }));
    }

    const posted = events(runner, lease, batch, 'events');
    eventsDuration.add(posted.timings.duration);
    expect(posted, [204], 'events');
}

export function teardown(data) {
    if (!SEED || !data) {
        return;
    }

    const headers = {
        'Content-Type': 'application/json',
        'X-Appwrite-Project': SEED.projectId,
        'X-Appwrite-Key': SEED.key,
    };

    for (const build of SEED.builds) {
        http.request('PATCH', `${BASE}/distribution/apps/${build.appId}/builds/${build.buildId}/status`, JSON.stringify({ status: 'canceled' }), {
            ...TEARDOWN,
            headers,
            tags: { name: 'teardown.cancel' },
        });
    }

    const runners = [...data.runners, ...data.held.map((held) => held.runner)];
    for (const runner of runners) {
        http.request('PATCH', `${BASE}/distribution/runners/${runner.runnerId}`, JSON.stringify({ status: 'offline', version: VERSION, labels: runner.labels }), {
            ...TEARDOWN,
            headers: runnerHeaders(runner),
            tags: { name: 'teardown.retire' },
        });
    }
}

function enrol(labels, capacity) {
    const enrolled = request('POST', '/distribution/runners', {
        name: `k6 ${exec.vu.idInTest}-${Math.random().toString(36).slice(2, 10)}`,
        platform: 'macos',
        labels,
        capacity,
        version: VERSION,
    }, {
        'Content-Type': 'application/json',
        Accept: 'application/json',
        Authorization: `Bearer ${SEED.runnerSecret}`,
    }, 'setup.enrol');

    if (enrolled.status !== 201) {
        throw new Error(`Enrolment answered ${enrolled.status}: ${enrolled.body}`);
    }

    return { runnerId: enrolled.json('runnerId'), token: enrolled.json('token'), labels };
}

function claim(runner, name) {
    return request('POST', `/distribution/runners/${runner.runnerId}/leases`, { labels: runner.labels }, runnerHeaders(runner), name);
}

function extend(runner, lease, name) {
    return request('PATCH', leasePath(runner, lease, ''), {}, leaseHeaders(lease), name);
}

function events(runner, lease, batch, name) {
    return request('POST', leasePath(runner, lease, '/events'), { events: batch }, leaseHeaders(lease), name);
}

function event(lease, type, data) {
    return {
        id: `${lease.leaseId}-${eventSequence()}`,
        type,
        time: new Date().toISOString(),
        data,
    };
}

function eventSequence() {
    sequence = (sequence + 1) % 1000;

    return `${Date.now()}${String(exec.vu.idInTest % 1000).padStart(3, '0')}${String(sequence).padStart(3, '0')}`;
}

function lines(index) {
    const output = [];
    for (let line = 0; line < LOG_LINES; line++) {
        output.push(`${index}.${line} ${LINE}`);
    }

    return output;
}

function leasePath(runner, lease, suffix) {
    return `/distribution/runners/${runner.runnerId}/leases/${lease.leaseId}${suffix}`;
}

function runnerHeaders(runner) {
    return {
        'Content-Type': 'application/json',
        Accept: 'application/json',
        Authorization: `Bearer ${runner.token}`,
    };
}

function leaseHeaders(lease) {
    const headers = {
        'Content-Type': 'application/json',
        Accept: 'application/json',
        Authorization: `Bearer ${lease.token}`,
    };

    for (const [key, value] of Object.entries(lease.query || {})) {
        headers[`X-Appwrite-${key.charAt(0).toUpperCase()}${key.slice(1)}`] = String(value);
    }

    return headers;
}

function request(method, path, body, headers, name) {
    return http.request(method, `${BASE}${path}`, JSON.stringify(body), { headers, tags: { name } });
}

function expect(response, statuses, name) {
    return check(response, { [`${name} status ${statuses.join('|')}`]: (r) => statuses.includes(r.status) });
}
