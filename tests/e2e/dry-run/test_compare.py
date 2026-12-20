#!/usr/bin/env python3
"""Tests of compare.py: `python3 -m unittest discover -s tests/e2e/dry-run`."""
import argparse
import contextlib
import io
import json
import os
import tempfile
import unittest

import compare


def pair(method, path, status, body, dry_status=None, dry_body=None, error=''):
    return {
        'test': 'T::test', 'method': method, 'path': path, 'status': status, 'body': body, 'error': '',
        'dryRun': {'status': dry_status if dry_status is not None else status, 'body': dry_body, 'effects': {},
                   'httpStatus': 200, 'error': error},
    }


class Pairs(unittest.TestCase):
    def run_pairs(self, records, allowlist=None, routes=None):
        with tempfile.TemporaryDirectory() as directory:
            with open(os.path.join(directory, '1.jsonl'), 'w', encoding='utf-8') as lines:
                for record in records:
                    lines.write(json.dumps(record) + '\n')
            path = None
            if allowlist is not None:
                path = os.path.join(directory, 'allowlist.json')
                with open(path, 'w', encoding='utf-8') as out:
                    json.dump(allowlist, out)
            arguments = argparse.Namespace(directory=directory, allowlist=path, prefix='/v1', differences=5)
            output = io.StringIO()
            kept = compare.ROUTES
            compare.ROUTES = routes or [('POST', '/v1/users'), ('DELETE', '/v1/users/:userId')]
            try:
                with contextlib.redirect_stdout(output):
                    code = compare.pairs(arguments)
            finally:
                compare.ROUTES = kept
            return code, output.getvalue()

    def test_no_body_is_the_same_however_it_was_recorded(self):
        user = {'$id': 'a' * 20, 'name': 'Ada'}
        code, output = self.run_pairs([
            pair('POST', '/users', 201, user, dry_body={'$id': 'b' * 20, 'name': 'Ada'}),
            pair('DELETE', '/users/' + 'a' * 20, 204, '', dry_body=None),
        ])
        self.assertEqual(code, 0, output)

    def test_json_recorded_as_text_is_decoded_and_its_secrets_redacted(self):
        text = json.dumps({'$id': 'a' * 20, 'password': '$argon2id$one', 'prefs': {}})
        code, output = self.run_pairs([
            pair('POST', '/users', 201, text, dry_body={'$id': 'b' * 20, 'password': '$argon2id$two', 'prefs': []}),
            pair('DELETE', '/users/x', 204, '', dry_body=None),
        ])
        self.assertEqual(code, 0, output)
        self.assertNotIn('argon2id', output)

    def test_a_difference_fails_and_never_shows_a_secret(self):
        code, output = self.run_pairs([
            pair('POST', '/users', 201, {'name': 'Ada', 'secret': 'abcdef'}, dry_body={'name': 'Bob', 'secret': 'abc'}),
            pair('DELETE', '/users/x', 204, '', dry_status=401, dry_body={'code': 401}),
        ])
        self.assertEqual(code, 1)
        self.assertIn('body.name', output)
        self.assertIn('<redacted:6>', output)
        self.assertNotIn('abcdef', output)
        self.assertIn('status: write=204 dry run=401', output)

    def test_a_refused_dry_run_and_a_route_never_requested_fail(self):
        code, output = self.run_pairs([pair('POST', '/users', 201, {}, dry_body={}, error='not a dry run')])
        self.assertEqual(code, 1)
        self.assertIn('refused', output)
        self.assertIn('routes no test wrote to: DELETE /v1/users/:userId', output)

    def test_the_allowlist_explains_a_difference_and_an_entry_not_needed_fails(self):
        records = [
            pair('POST', '/users', 201, {'name': 'Ada'}, dry_body={'name': 'Bob'}),
            pair('DELETE', '/users/x', 204, '', dry_body=None),
        ]
        allowed = [{'route': 'POST /v1/users', 'field': 'body.name', 'reason': 'a test'}]
        code, output = self.run_pairs(records, allowlist=allowed)
        self.assertEqual(code, 0, output)
        stale = allowed + [{'route': 'DELETE /v1/users/:userId', 'condition': 'never-requested', 'reason': 'a test'}]
        code, output = self.run_pairs(records, allowlist=stale)
        self.assertEqual(code, 1)
        self.assertIn('allowlist entry not needed', output)

    def test_an_alias_is_compared_as_its_route(self):
        routes = [('POST', '/v1/account/jwts')]
        code, output = self.run_pairs([pair('POST', '/account/jwt', 201, {'jwt': 'x'}, dry_body={'jwt': 'y'})], routes=routes)
        self.assertEqual(code, 0, output)
        self.assertIn('| POST /v1/account/jwts | 1 | 1 |', output)

    def test_a_write_to_the_console_project_is_explained_by_its_condition(self):
        console = pair('POST', '/users', 201, {'name': 'Ada'}, dry_status=501, dry_body={'code': 501})
        console['dryRun']['effects'] = {'skipped': ['console-project']}
        records = [console, pair('DELETE', '/users/x', 204, '', dry_body=None)]
        code, output = self.run_pairs(records)
        self.assertEqual(code, 1)
        allowed = [{'route': '*', 'condition': 'console', 'reason': 'a test'}]
        code, output = self.run_pairs(records, allowlist=allowed)
        self.assertEqual(code, 0, output)

    def test_a_write_that_lost_a_race_is_explained_by_its_condition(self):
        won = pair('POST', '/users', 200, {'name': 'Ada'}, dry_body={'name': 'Ada'})
        lost = pair('POST', '/users', 401, {'code': 401}, dry_status=200, dry_body={'name': 'Ada'})
        alone = pair('DELETE', '/users/x', 204, '', dry_body=None)
        allowed = [{'route': '*', 'condition': 'raced', 'reason': 'a test'}]
        won['batch'] = lost['batch'] = 'b1'
        code, output = self.run_pairs([lost, won, alone], allowlist=allowed)
        self.assertEqual(code, 0, output)
        # A winner that answered otherwise than this dry run, with the same status, explains nothing.
        lost['dryRun']['body'] = {'name': 'Eve'}
        code, output = self.run_pairs([lost, won, alone], allowlist=allowed)
        self.assertEqual(code, 1, output)
        lost['dryRun']['body'] = {'name': 'Ada'}
        # A winner whose own dry run differs explains nothing.
        won['dryRun']['body'] = {'name': 'Bob'}
        code, output = self.run_pairs([lost, won, alone], allowlist=allowed)
        self.assertEqual(code, 1, output)
        self.assertIn('status: write=401 dry run=200', output)
        # Without a sibling that won with the dry run's answer, the difference is the pair's own.
        won['dryRun']['body'] = {'name': 'Ada'}
        won['batch'] = 'b2'
        code, output = self.run_pairs([lost, won, alone], allowlist=allowed)
        self.assertEqual(code, 1, output)

class Junit(unittest.TestCase):
    REPORT = '<testsuites><testsuite name="" tests="{tests}" errors="0" failures="{failures}" skipped="0">{cases}</testsuite></testsuites>'

    def run_junit(self, a, b):
        with tempfile.TemporaryDirectory() as directory:
            paths = []
            for name, content in (('a.xml', a), ('b.xml', b)):
                paths.append(os.path.join(directory, name))
                with open(paths[-1], 'w', encoding='utf-8') as out:
                    out.write(content)
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                code = compare.junit(argparse.Namespace(with_tee=paths[0], without_tee=paths[1]))
            return code, output.getvalue()

    def case(self, name, failed=False):
        return f'<testcase name="{name}" class="T">' + ('<failure/>' if failed else '') + '</testcase>'

    def test_cases_can_finish_in_any_order(self):
        a = self.REPORT.format(tests=2, failures=0, cases=self.case('one') + self.case('two'))
        b = self.REPORT.format(tests=2, failures=0, cases=self.case('two') + self.case('one'))
        code, output = self.run_junit(a, b)
        self.assertEqual(code, 0, output)

    def test_matching_partial_reports_fail(self):
        partial = self.REPORT.format(tests=2, failures=0, cases=self.case('one'))
        code, output = self.run_junit(partial, partial)
        self.assertEqual(code, 1)
        self.assertIn('lists 1 of 2', output)

    def test_different_tests_with_the_same_totals_fail(self):
        a = self.REPORT.format(tests=1, failures=0, cases=self.case('one'))
        b = self.REPORT.format(tests=1, failures=0, cases=self.case('two'))
        code, output = self.run_junit(a, b)
        self.assertEqual(code, 1)
        self.assertIn('T::one: passed with the dry runs, missing without', output)

    def test_other_totals_fail(self):
        a = self.REPORT.format(tests=1, failures=1, cases=self.case('one', failed=True))
        b = self.REPORT.format(tests=1, failures=0, cases=self.case('one'))
        code, output = self.run_junit(a, b)
        self.assertEqual(code, 1)
        self.assertIn('T::one: failure with the dry runs, passed without', output)

    def test_a_report_that_counts_no_test_fails(self):
        empty = self.REPORT.format(tests=0, failures=0, cases='')
        code, _ = self.run_junit(empty, empty)
        self.assertEqual(code, 1)


if __name__ == '__main__':
    unittest.main()
