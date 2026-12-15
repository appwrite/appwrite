"""Loopback-only response fixture for both compat drivers."""
import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

replies = {}
for lib in ["messaging", "emails"]:
    catalog = Path(__file__).resolve().parents[1] / lib / "replay.json"
    for name, (_, _, _, responses) in json.loads(catalog.read_text()).items():
        if name.endswith("_loopback"):
            status, body = responses[0]
            replies["/" + name] = (status, b"" if body is None else json.dumps(body, separators=(",", ":")).encode())


class Fixture(BaseHTTPRequestHandler):
    disable_nagle_algorithm = True
    protocol_version = "HTTP/1.1"

    def do_POST(self):
        if self.path not in replies:
            self.send_error(404)
            return
        self.rfile.read(int(self.headers["Content-Length"]))
        status, body = replies[self.path]
        self.send_response(status)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args):
        pass


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", 18997), Fixture).serve_forever()
