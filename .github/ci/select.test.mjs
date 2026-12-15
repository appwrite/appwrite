import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { load } from 'js-yaml';
import picomatch from 'picomatch';

const catalog = JSON.parse(readFileSync('.github/ci/e2e.json', 'utf8'));
const filters = load(readFileSync('.github/filters.yml', 'utf8'));
const rules = Object.entries(filters).map(([name, paths]) => [name, picomatch(paths, { dot: true })]);
const matches = path => rules.filter(([, match]) => match(path)).map(([name]) => name);
const files = execFileSync('git', ['ls-files', '-z', 'src', 'tests/e2e', 'bin/verify'], { encoding: 'utf8' }).split('\0');

// Use paths-filter's glob semantics and the exact matrix program that consumes its output.
function select(paths, { all = false, extended = false } = {}) {
    const changes = [...new Set(paths.flatMap(matches))];
    const output = execFileSync('jq', [
        '-r', '--argjson', 'changes', JSON.stringify(changes),
        '--argjson', 'all', String(all), '--argjson', 'extended', String(extended),
        '-f', '.github/ci/select.jq', '.github/ci/e2e.json',
    ], { encoding: 'utf8' });
    const jobs = Object.fromEntries(output.trim().split('\n').map(line => {
        const index = line.indexOf('=');
        return [line.slice(0, index), JSON.parse(line.slice(index + 1))];
    }));
    if (jobs.services.length || jobs.groups.length || jobs.extension) {
        assert.ok(jobs.server, 'The selected jobs need the server image');
    }
    return jobs;
}

test('every PHP source and E2E suite has a service filter', () => {
    const owners = new Map();
    const services = catalog.services.map(service => service.name);
    for (const service of catalog.services) {
        for (const suite of service.suites ?? [service]) {
            assert.ok(!owners.has(suite.name), suite.name);
            owners.set(suite.name, service.name);
            assert.ok(files.some(path => path.startsWith('tests/e2e/Services/' + suite.name + '/')), suite.name);
        }
    }
    for (const group of catalog.groups) {
        for (const name of group.services) assert.ok(services.includes(name), name);
    }
    const missing = files.filter(path => {
        if (path.startsWith('src/') && path.endsWith('.php')) {
            const names = matches(path);
            return !names.includes('server') || !names.some(name => name === 'shared' || services.includes(name));
        }
        if (path.startsWith('tests/e2e/Services/')) {
            const names = matches(path);
            return !names.includes('server') || !names.includes(owners.get(path.split('/')[3]));
        }
        return false;
    });
    assert.deepEqual(missing, [], 'Map these paths in .github/filters.yml and their suites in .github/ci/e2e.json');
});

for (const path of [
    ...files.filter(path => path.startsWith('tests/e2e/dry-run/')),
    'bin/verify',
    'tests/e2e/Services/Databases/ListCacheRustCustomServerTest.php',
    'tests/e2e/Services/Databases/WriteReadbackRustCustomServerTest.php',
    'tests/e2e/Services/Databases/test_atomic_counters.py',
    'src/Appwrite/Databases/TransactionState.php',
]) {
    test('Rust consumers of ' + path, () => {
        assert.ok(files.includes(path));
        assert.ok(select([path]).extension);
    });
}

test('stage actions reach the Project tests as well as Projects', () => {
    for (const action of ['Update', 'XList']) {
        const jobs = select(['src/Appwrite/Platform/Modules/Projects/Http/Stages/' + action + '.php']);
        assert.deepEqual(jobs.services.map(job => job.service.name), ['Platform', 'Projects']);
        assert.ok(jobs.groups.some(group => group.group === 'usageOutage'));
    }
});

for (const path of [
    'src/Appwrite/Platform/Modules/Project/Http/Project/Delete.php',
    'tests/e2e/Services/Projects/ProjectDeletionTest.php',
    'src/Appwrite/Platform/Workers/Deletes.php',
    'src/Appwrite/Database/Factory.php',
    'app/config/collections/projects.php',
]) {
    test('extra shared Projects run for ' + path, () => {
        const jobs = select([path]);
        assert.deepEqual(jobs.services.filter(job => job.mode === 'shared').map(job => job.service.name), ['Projects']);
        assert.ok(jobs.services.some(job => job.mode === 'dedicated' && job.service.name === 'Projects'));
        assert.equal(jobs.database, false);
        assert.deepEqual(jobs.modes, ['dedicated']);
    });
}

test('Console-only changes leave the server idle', () => {
    const jobs = select(['apps/console/src/lib/react-query/hooks/users.ts']);
    assert.deepEqual(jobs.services, []);
    assert.deepEqual(jobs.groups, []);
    assert.ok(!jobs.server && !jobs.extension && !jobs.database);
});

test('database changes and cleanup overlap without duplicating Projects', () => {
    const jobs = select(['packages/query/src/Query.php', 'src/Appwrite/Platform/Workers/Deletes.php']);
    assert.ok(jobs.database);
    assert.deepEqual(jobs.modes, ['dedicated', 'shared']);
    assert.equal(jobs.services.length, catalog.services.length * 2);
    assert.equal(jobs.groups.length, catalog.groups.length);
});

test('main and merge groups run every service, release branches and dispatch expand the engines and modes', () => {
    for (const extended of [false, true]) {
        const jobs = select([], { all: true, extended });
        assert.ok(jobs.database && jobs.extension);
        assert.equal(jobs.groups.length, catalog.groups.length);
        assert.equal(jobs.services.length, catalog.services.length * (extended ? 6 : 1));
    }
});
