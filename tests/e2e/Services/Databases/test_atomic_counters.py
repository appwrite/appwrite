"""Run first on a fresh Rust Compose stack, before the one console organization exists."""

import json
import secrets
import time
import unittest
from concurrent.futures import ThreadPoolExecutor
from http.client import HTTPConnection
from http.cookies import SimpleCookie
from threading import Barrier


def request(headers, method, path, body=None, expected=(200,)):
    connection = HTTPConnection("127.0.0.1", 9520, timeout=30)
    try:
        connection.request(method, "/v1" + path, json.dumps(body) if body is not None else None, {
            "Host": "appwrite.test",
            "Content-Type": "application/json",
            **headers,
        })
        response = connection.getresponse()
        data = json.loads(response.read())
        if response.status not in expected:
            raise AssertionError(f"{method} {path}: {response.status} {data.get('type')}")
        return response, data
    finally:
        connection.close()


class AtomicCounters(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        console = {"X-Appwrite-Project": "console", "Origin": "http://localhost"}
        credentials = {"email": secrets.token_hex(12) + "@localhost.test", "password": secrets.token_hex(16)}
        request(console, "POST", "/account", {"userId": "unique()", **credentials}, (201,))
        session, _ = request(console, "POST", "/account/sessions/email", credentials, (201,))
        cookies = SimpleCookie()
        for header in session.headers.get_all("Set-Cookie", []):
            cookies.load(header.split(";", 1)[0])
        console["Cookie"] = cookies["a_session_console"].OutputString()
        _, team = request(console, "POST", "/teams", {"teamId": "unique()", "name": "Counters"}, (201,))

        def create(path, body):
            # As in ProjectCustom, membership may take a moment to become visible.
            for _ in range(4):
                response, data = request(console, "POST", path, body, (201, 401))
                if response.status == 201:
                    return data
                time.sleep(0.5)
            return request(console, "POST", path, body, (201,))[1]

        project = create("/projects", {
            "projectId": "unique()", "teamId": team["$id"], "name": "Counters",
        })
        key = create(f"/projects/{project['$id']}/keys", {
            "keyId": "unique()", "name": "Counters",
            "scopes": ["databases.write", "collections.read", "collections.write", "documents.read", "documents.write"],
        })
        cls.headers = {"X-Appwrite-Project": project["$id"], "X-Appwrite-Key": key["secret"]}

    def race(self, api, container, field, record):
        def post(path, body, status=201):
            return request(self.headers, "POST", path, body, (status,))[1]

        database = post("/" + api, {"databaseId": "unique()", "name": "Counters"})
        parent = f"/{api}/{database['$id']}/{container}s"
        post(parent, {container + "Id": "counters", "name": "Counters"})
        schema = f"{parent}/counters/{field}s"
        post(schema + "/integer", {"key": "count", "required": True}, 202)
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            _, column = request(self.headers, "GET", schema + "/count")
            if column["status"] == "available":
                break
            self.assertNotIn(column["status"], ("failed", "stuck"))
            time.sleep(0.2)
        else:
            self.fail(f"{schema}/count did not become available")

        records = f"{parent}/counters/{record}s"
        post(records, {record + "Id": "shared", "data": {"count": 0}})
        path = records + "/shared"
        maximum, writers = 5, 10
        start = Barrier(writers, timeout=15)

        def increment():
            start.wait()
            response, data = request(self.headers, "PATCH", path + "/count/increment", {"max": maximum}, (200, 400))
            self.assertEqual(response.getheader("X-Appwrite-Backend"), "rust")
            if response.status == 400:
                self.assertEqual(data["type"], field + "_limit_exceeded")
                return None
            self.assertIsInstance(data["count"], int)
            return data["count"]

        with ThreadPoolExecutor(max_workers=writers) as pool:
            futures = [pool.submit(increment) for _ in range(writers)]
            results = [future.result() for future in futures]
        self.assertEqual(sorted(n for n in results if n is not None), list(range(1, maximum + 1)))
        _, stored = request(self.headers, "GET", path)
        self.assertEqual(stored["count"], maximum)

    def test_document(self):
        self.race("databases", "collection", "attribute", "document")

    def test_row(self):
        self.race("tablesdb", "table", "column", "row")


if __name__ == "__main__":
    unittest.main()
