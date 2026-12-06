#!/usr/bin/env python3
"""Compare the dry runs of writes with the writes themselves.

  compare.py pairs <directory> [--allowlist FILE] [--prefix /v1] [--differences N]
  compare.py junit <with-tee.xml> <without-tee.xml>

`pairs` reads the lines tests/e2e/Client.php wrote with `_APP_E2E_DRY_RUN` set: one per write, holding
the answer of the PHP API and, made just before it, the answer a Rust API in shadow mode gave to the
same request as a dry run. It prints a table per route (pairs, matching, differing, refused or failed
dry runs) and the first differences of each route, and fails when a pair differs, when a write was not
dry-run, or when a route below was never requested, unless the allowlist explains it.

Each side generates its own ids, dates and secrets, so before two answers are compared ids become
placeholders numbered in order of appearance and dates become `<date>`. Secrets are compared by shape
only (`<redacted:N>`, N the length) and are never printed: the client redacts them as it writes the
lines, and they are redacted again here when read. An entry of the allowlist that explains nothing
fails the comparison too, so the list holds only what is still true.

The allowlist is a JSON list of entries, each `{"route", "field" or "condition", "reason"}`:

* `route`: `METHOD /v1/path/:param` as in ROUTES, or `*` for every route;
* `field`: a difference to ignore, as the report names it (`status`, `body.accessedAt`,
  `body.targets.*.expired`; `*` matches one or more segments);
* `condition`: `refused` (the shadow answered without a dry run), `error` (the dry run could not be
  made or read), `raced` (a write sent at once with others that lost the race to one of them, see
  `lost_race`), `console` (a write to the console project, which a dry run does not cover: its
  effects skip `console-project`), `never-requested` (no test writes to the route) or `unmatched` (the
  request matches no route below);
* `reason`: one line saying why it is expected.

`junit` compares two JUnit reports of the suite, one made with the dry runs and one without, and fails
when their totals (tests, errors, failures, skipped) are not the same, when either counts no test, or
when a test both list ends differently.
"""
import argparse
import collections
import fnmatch
import glob
import json
import os
import re
import sys
import xml.etree.ElementTree as ElementTree

# The writes of the Users and Account modules (crates/appwrite/{users,account}/src/lib.rs).
ROUTES = [
    ('POST', '/v1/users'),
    ('POST', '/v1/users/argon2'),
    ('POST', '/v1/users/bcrypt'),
    ('POST', '/v1/users/md5'),
    ('POST', '/v1/users/sha'),
    ('POST', '/v1/users/phpass'),
    ('POST', '/v1/users/scrypt'),
    ('POST', '/v1/users/scrypt-modified'),
    ('DELETE', '/v1/users/:userId'),
    ('PATCH', '/v1/users/:userId/status'),
    ('PUT', '/v1/users/:userId/labels'),
    ('PATCH', '/v1/users/:userId/impersonator'),
    ('PATCH', '/v1/users/:userId/name'),
    ('PATCH', '/v1/users/:userId/password'),
    ('PATCH', '/v1/users/:userId/email'),
    ('PATCH', '/v1/users/:userId/phone'),
    ('PATCH', '/v1/users/:userId/verification'),
    ('PATCH', '/v1/users/:userId/verification/phone'),
    ('PATCH', '/v1/users/:userId/mfa'),
    ('PATCH', '/v1/users/:userId/prefs'),
    ('POST', '/v1/users/:userId/targets'),
    ('PATCH', '/v1/users/:userId/targets/:targetId'),
    ('DELETE', '/v1/users/:userId/targets/:targetId'),
    ('POST', '/v1/users/:userId/sessions'),
    ('DELETE', '/v1/users/:userId/sessions/:sessionId'),
    ('DELETE', '/v1/users/:userId/sessions'),
    ('POST', '/v1/users/:userId/tokens'),
    ('POST', '/v1/users/:userId/jwts'),
    ('DELETE', '/v1/users/identities/:identityId'),
    ('PATCH', '/v1/users/:userId/mfa/recovery-codes'),
    ('PUT', '/v1/users/:userId/mfa/recovery-codes'),
    ('DELETE', '/v1/users/:userId/mfa/authenticators/:type'),
    ('PATCH', '/v1/users/:userId/passkeys/:passkeyId'),
    ('DELETE', '/v1/users/:userId/passkeys/:passkeyId'),
    ('DELETE', '/v1/account'),
    ('PATCH', '/v1/account/name'),
    ('PATCH', '/v1/account/prefs'),
    ('PATCH', '/v1/account/status'),
    ('DELETE', '/v1/account/sessions'),
    ('DELETE', '/v1/account/sessions/:sessionId'),
    ('POST', '/v1/account/jwts'),
    ('DELETE', '/v1/account/identities/:identityId'),
    ('PATCH', '/v1/account/mfa'),
    ('POST', '/v1/account/mfa/recovery-codes'),
    ('PATCH', '/v1/account/mfa/recovery-codes'),
    ('DELETE', '/v1/account/mfa/authenticators/:type'),
    ('PATCH', '/v1/account/passkeys/:passkeyId'),
    ('DELETE', '/v1/account/passkeys/:passkeyId'),
    ('POST', '/v1/account/targets/push'),
    ('PUT', '/v1/account/targets/:targetId/push'),
    ('DELETE', '/v1/account/targets/:targetId/push'),
    ('POST', '/v1/account'),
    ('POST', '/v1/account/sessions/anonymous'),
    ('POST', '/v1/account/sessions/email'),
    ('POST', '/v1/account/sessions/token'),
    ('PUT', '/v1/account/sessions/magic-url'),
    ('PUT', '/v1/account/sessions/phone'),
    ('POST', '/v1/account/tokens/email'),
    ('POST', '/v1/account/tokens/magic-url'),
    ('POST', '/v1/account/tokens/phone'),
    ('PATCH', '/v1/account/email'),
    ('PATCH', '/v1/account/password'),
    ('PATCH', '/v1/account/phone'),
    ('POST', '/v1/account/verifications/email'),
    ('PUT', '/v1/account/verifications/email'),
    ('POST', '/v1/account/verifications/email/otp'),
    ('PUT', '/v1/account/verifications/email/otp'),
    ('POST', '/v1/account/verifications/phone'),
    ('PUT', '/v1/account/verifications/phone'),
    ('POST', '/v1/account/recovery'),
    ('PUT', '/v1/account/recovery'),
    ('POST', '/v1/account/recovery/otp'),
    ('PUT', '/v1/account/recovery/otp'),
]

# Legacy paths that reach a route of ROUTES, as the route's `aliases` list them.
ALIASES = {
    ('POST', '/v1/account/sessions'): '/v1/account/sessions/email',
    ('POST', '/v1/account/jwt'): '/v1/account/jwts',
    ('POST', '/v1/account/sessions/magic-url'): '/v1/account/tokens/magic-url',
    ('POST', '/v1/account/sessions/phone'): '/v1/account/tokens/phone',
    ('POST', '/v1/account/verification'): '/v1/account/verifications/email',
    ('PUT', '/v1/account/verification'): '/v1/account/verifications/email',
    ('POST', '/v1/account/verification/phone'): '/v1/account/verifications/phone',
    ('PUT', '/v1/account/verification/phone'): '/v1/account/verifications/phone',
}

ID = re.compile(r'^[a-f0-9]{20}$')
EMBEDDED_ID = re.compile(r'(?<![a-f0-9])[a-f0-9]{20}(?![a-f0-9])')
DATE = re.compile(r'^\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}:\d{2}')
REDACTED = re.compile(r'^<redacted:\d+>$')
# As Client::SECRETS: keys whose values are secrets wherever they appear.
SECRETS = re.compile(
    r'password|secret|jwt|recoverycodes|accesstoken|refreshtoken|salt|signerkey|signaturekey|httppass|apikey'
    r'|authkey|credentials|cookie|x-appwrite-key|^code$|^otp$',
    re.IGNORECASE,
)
# What development mode adds to an error.
DEVELOPMENT = {'file', 'line', 'trace'}
CONDITIONS = {'refused', 'error', 'raced', 'console', 'never-requested', 'unmatched'}


def redact(value, secret=False):
    """`value` with every secret string replaced by its shape, as the client writes it."""
    if isinstance(value, dict):
        return {k: redact(v, secret or bool(SECRETS.search(k))) for k, v in value.items()}
    if isinstance(value, list):
        return [redact(v, secret) for v in value]
    if secret and isinstance(value, str) and value != '' and not REDACTED.match(value):
        return f'<redacted:{len(value)}>'
    return value


def parsed(body):
    """A recorded body as it is compared: no body is `None` whichever way it was recorded (a 204's is
    `""` from the client and `null` from the dry run), and JSON recorded as text is decoded."""
    if body == '':
        return None
    if isinstance(body, str) and body[:1] in '{[':
        try:
            return json.loads(body)
        except ValueError:
            return body
    return body


def load(directory):
    records = []
    for name in sorted(glob.glob(os.path.join(directory, '*.jsonl'))):
        with open(name, encoding='utf-8') as lines:
            for line in lines:
                line = line.strip()
                if not line:
                    continue
                record = json.loads(line)
                record['body'] = redact(parsed(record.get('body')))
                dry = record.get('dryRun') or {}
                dry['body'] = redact(parsed(dry.get('body')))
                dry['effects'] = redact(dry.get('effects'))
                record['dryRun'] = dry
                records.append(record)
    return records


def route_of(method, path, prefix):
    """The route of ROUTES a request matches: the one with the most literal segments."""
    full = '/' + (prefix + path.split('?', 1)[0]).strip('/')
    if (method, full) in ALIASES:
        return f'{method} {ALIASES[(method, full)]}'
    parts = full.strip('/').split('/')
    best = None
    for candidate_method, route in ROUTES:
        if candidate_method != method:
            continue
        route_parts = route.strip('/').split('/')
        if len(route_parts) != len(parts):
            continue
        literal = 0
        for wanted, given in zip(route_parts, parts):
            if wanted.startswith(':'):
                continue
            if wanted != given:
                literal = -1
                break
            literal += 1
        if literal >= 0 and (best is None or literal > best[0]):
            best = (literal, route)
    return f'{method} {best[1]}' if best else None


class Scrub:
    """Replaces what each run generates for itself: ids, numbered as they appear, and dates."""

    def __init__(self):
        self.ids = {}

    def placeholder(self, generated):
        return self.ids.setdefault(generated, f'<id{len(self.ids)}>')

    def value(self, value):
        if isinstance(value, dict):
            error = 'type' in value and 'code' in value and 'message' in value
            return {k: self.value(v) for k, v in value.items() if not (error and k in DEVELOPMENT)}
        if isinstance(value, list):
            return [self.value(v) for v in value]
        if isinstance(value, str):
            if DATE.match(value):
                return '<date>'
            if ID.match(value):
                return self.placeholder(value)
            return EMBEDDED_ID.sub(lambda found: self.placeholder(found.group(0)), value)
        return value


def differences(php, rust, prefix=''):
    # The client decodes JSON to PHP arrays, where an empty object and an empty list are one.
    if php in ({}, []) and rust in ({}, []):
        return
    if isinstance(php, dict) and isinstance(rust, dict):
        for key in sorted(set(php) | set(rust)):
            if key not in php:
                yield f'{prefix}{key}', f'only in the dry run: {shown(rust[key])}'
            elif key not in rust:
                yield f'{prefix}{key}', f'only in the write: {shown(php[key])}'
            else:
                yield from differences(php[key], rust[key], f'{prefix}{key}.')
    elif isinstance(php, list) and isinstance(rust, list) and len(php) == len(rust):
        for index, (a, b) in enumerate(zip(php, rust)):
            yield from differences(a, b, f'{prefix}{index}.')
    elif php != rust:
        yield prefix[:-1], f'write={shown(php)} dry run={shown(rust)}'


def compared(write, dry):
    """The differences between a write's answer and a dry run's, as `(field, what)`."""
    found = []
    if write.get('status') != dry.get('status'):
        found.append(('status', f"write={write.get('status')} dry run={dry.get('status')}"))
    found.extend(differences(Scrub().value(write.get('body')), Scrub().value(dry.get('body')), 'body.'))
    return found


def lost_race(record, batch, route, prefix):
    """Whether `record` is a write that lost a race its dry run could not see: writes sent at once (one
    batch) are all dry-run from the state before any of them, so each dry run answers as the write that
    won does. It lost when another write of its batch to the same route won with the very answer its
    own dry run gave (that write's dry run matching it), and it was answered otherwise."""
    status = record['dryRun'].get('status')
    for other in batch:
        if other is record or other['method'] != record['method']:
            continue
        if route_of(other['method'], other['path'], prefix) != route:
            continue
        if other.get('status') == status and not compared(other, other['dryRun']):
            return record.get('status') != status
    return False


def shown(value):
    """A value of a difference, for the report: redacted whatever key it was under."""
    text = json.dumps(value, ensure_ascii=False)
    return text if len(text) <= 160 else text[:157] + '...'


class Allowlist:
    def __init__(self, path):
        self.entries = []
        if path:
            with open(path, encoding='utf-8') as source:
                self.entries = json.load(source)
        known = {f'{method} {route}' for method, route in ROUTES} | {'*'}
        for entry in self.entries:
            if entry.get('route') not in known:
                sys.exit(f'allowlist: unknown route in {entry}')
            if ('field' in entry) == ('condition' in entry):
                sys.exit(f'allowlist: an entry names a field or a condition, one of them: {entry}')
            if 'condition' in entry and entry['condition'] not in CONDITIONS:
                sys.exit(f'allowlist: unknown condition in {entry}')
            if not str(entry.get('reason', '')).strip():
                sys.exit(f'allowlist: an entry needs a reason: {entry}')
            entry['used'] = 0

    def allows(self, route, field=None, condition=None):
        for entry in self.entries:
            if entry['route'] not in ('*', route):
                continue
            if condition is not None and entry.get('condition') == condition:
                entry['used'] += 1
                return True
            if field is not None and 'field' in entry and fnmatch.fnmatchcase(field, entry['field']):
                entry['used'] += 1
                return True
        return False

    def unused(self):
        return [entry for entry in self.entries if not entry['used']]


def pairs(arguments):
    allowlist = Allowlist(arguments.allowlist)
    records = load(arguments.directory)
    columns = ['pairs', 'match', 'differ', 'refused', 'errors', 'allowed']
    table = collections.defaultdict(collections.Counter)
    reports = collections.defaultdict(list)
    skipped = collections.Counter()
    effects = collections.Counter()
    failed = False

    def report(route, record, lines):
        reports[route].append((f"{record.get('test') or '(no test)'}: {record['method']} {record['path']}", lines))

    batches = collections.defaultdict(list)
    for record in records:
        if record.get('batch'):
            batches[record['batch']].append(record)

    for record in records:
        dry = record['dryRun']
        matched = route_of(record['method'], record['path'], arguments.prefix)
        route = matched or f"{record['method']} (no route)"
        row = table[route]
        row['pairs'] += 1
        if matched is None and allowlist.allows('*', condition='unmatched'):
            row['allowed'] += 1
            continue
        if dry.get('error'):
            condition = 'refused' if dry['error'] == 'not a dry run' else 'error'
            if allowlist.allows(route, condition=condition):
                row['allowed'] += 1
                continue
            row['refused' if condition == 'refused' else 'errors'] += 1
            failed = True
            said = f": {shown(Scrub().value(dry.get('body')))}" if condition == 'refused' else ''
            report(route, record, [f"dry run {condition} (HTTP {dry.get('httpStatus')}, {dry['error']}){said}"])
            continue
        if isinstance(dry.get('effects'), dict):
            for name in dry['effects'].get('skipped') or []:
                skipped[name] += 1
            if 'console-project' in (dry['effects'].get('skipped') or []) and allowlist.allows(route, condition='console'):
                row['allowed'] += 1
                continue
            for kind in ('database', 'queues', 'pubsub'):
                effects[kind] += len(dry['effects'].get(kind) or [])
        found = compared(record, dry)
        if found and lost_race(record, batches.get(record.get('batch'), []), matched, arguments.prefix):
            if allowlist.allows(route, condition='raced'):
                row['allowed'] += 1
                continue
        unexplained = [(field, what) for field, what in found if not allowlist.allows(route, field=field)]
        if unexplained:
            row['differ'] += 1
            failed = True
            report(route, record, [f'{field}: {what}' for field, what in unexplained])
        elif found:
            row['allowed'] += 1
        else:
            row['match'] += 1

    never = []
    for method, path in ROUTES:
        route = f'{method} {path}'
        if route in table:
            continue
        if allowlist.allows(route, condition='never-requested'):
            table[route]['allowed'] += 0
        else:
            never.append(route)
            failed = True

    print('| route | ' + ' | '.join(columns) + ' |')
    print('|---|' + '---:|' * len(columns))
    for route in sorted(table, key=lambda name: (name.split(' ', 1)[1], name)):
        print(f'| {route} | ' + ' | '.join(str(table[route][column]) for column in columns) + ' |')
    totals = collections.Counter()
    for row in table.values():
        totals.update(row)
    print('| total | ' + ' | '.join(str(totals[column]) for column in columns) + ' |')
    print(f"\ndry runs' effects: {effects['database']} document writes, {effects['queues']} jobs, "
          f"{effects['pubsub']} publishes; skipped: "
          + (', '.join(f'{name} x{count}' for name, count in sorted(skipped.items())) or 'nothing'))

    for route in sorted(reports):
        print(f'\n## {route}: {len(reports[route])} unexplained')
        for title, lines in reports[route][:arguments.differences]:
            print(f'- {title}')
            for line in lines[:12]:
                print(f'    {line}')
    if never:
        print('\nroutes no test wrote to: ' + ', '.join(never))
    for entry in allowlist.unused():
        target = entry.get('field') or entry.get('condition')
        print(f"\nallowlist entry not needed (remove it): {entry['route']} {target}")
        failed = True
    if not records:
        print('\nno pairs were recorded')
        failed = True
    return 1 if failed else 0


TOTALS = ('tests', 'errors', 'failures', 'skipped')


def outcomes(path):
    """A JUnit report's totals, and each test it lists with how it ended.

    The totals are those of the outermost suite, which count every test that ran. The tests listed can
    be fewer: paratest merges one report per process, and under `--functional` a class runs in several
    processes whose suites replace one another in the merged report."""
    root = ElementTree.parse(path).getroot()
    outermost = root if root.tag == 'testsuite' else root.find('testsuite')
    totals = {name: int(outermost.get(name) or 0) for name in TOTALS} if outermost is not None else {}
    results = {}
    for case in root.iter('testcase'):
        name = f"{case.get('class') or case.get('classname')}::{case.get('name')}"
        outcome = 'passed'
        for child in case:
            if child.tag in ('failure', 'error', 'skipped', 'warning'):
                outcome = child.tag
                break
        results[name] = outcome
    return totals, results


def junit(arguments):
    (with_totals, with_tee), (without_totals, without_tee) = outcomes(arguments.with_tee), outcomes(arguments.without_tee)
    failed = False
    for label, totals in (('with the dry runs', with_totals), ('without', without_totals)):
        print(f'{label}: ' + (', '.join(f'{totals[name]} {name}' for name in TOTALS) if totals else 'no suite'))
        if not totals.get('tests'):
            print(f'- the report {label} counts no test')
            failed = True
    if with_totals != without_totals:
        print('- the totals differ')
        failed = True
    # A test the two reports both list must end the same; one only one of them lists is counted above.
    different = [
        (name, with_tee[name], without_tee[name])
        for name in sorted(set(with_tee) & set(without_tee))
        if with_tee[name] != without_tee[name]
    ]
    for name, a, b in different:
        print(f'- {name}: {a} with the dry runs, {b} without')
    for label, results in (('with the dry runs', with_tee), ('without', without_tee)):
        for name, outcome in sorted(results.items()):
            if outcome in ('failure', 'error'):
                print(f'- {name}: {outcome} {label}')
    return 1 if failed or different else 0


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n', 1)[0])
    commands = parser.add_subparsers(dest='command', required=True)
    command = commands.add_parser('pairs')
    command.add_argument('directory')
    command.add_argument('--allowlist')
    command.add_argument('--prefix', default='/v1')
    command.add_argument('--differences', type=int, default=5)
    command.set_defaults(run=pairs)
    command = commands.add_parser('junit')
    command.add_argument('with_tee')
    command.add_argument('without_tee')
    command.set_defaults(run=junit)
    arguments = parser.parse_args()
    sys.exit(arguments.run(arguments))


if __name__ == '__main__':
    main()
