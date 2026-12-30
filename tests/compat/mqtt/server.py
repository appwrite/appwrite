"""Shared persistent loopback peer for bin/compat bench mqtt --host."""
import json
import socketserver
from pathlib import Path

fixtures = json.loads(Path(__file__).with_name("fixtures.json").read_text())
packet = bytes.fromhex(fixtures["publish5"])
reply = bytes.fromhex(fixtures["puback5"])

class Peer(socketserver.StreamRequestHandler):
    def handle(self):
        while self.rfile.read(len(packet)) == packet:
            self.wfile.write(reply)

class Server(socketserver.ThreadingTCPServer):
    allow_reuse_address = True

Server(("127.0.0.1", 18997), Peer).serve_forever()
