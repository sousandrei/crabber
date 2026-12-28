"""Run with Python 3 and a standalone SABnzbd executable. No external servers."""
import io
import json
import os
import secrets
import socket
import socketserver
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse
import urllib.request
import zipfile
import zlib
from pathlib import Path


def article(*episodes):
    archive = io.BytesIO()
    with zipfile.ZipFile(archive, "w") as pack:
        for number in episodes:
            pack.writestr(f"Fixture.S01E{number:02}.mkv", bytes([64 + number]) * 16384)
    data = archive.getvalue()
    lines = [f"=ybegin line=128 size={len(data)} name=Fixture.zip".encode()]
    line = bytearray()
    for value in data:
        value = (value + 42) % 256
        if value in (0, 9, 10, 13, 32, 46, 61):
            line.append(61)
            value = (value + 64) % 256
        line.append(value)
        if len(line) >= 127:
            lines.append(line)
            line = bytearray()
    if line:
        lines.append(line)
    lines.append(f"=yend size={len(data)} crc32={zlib.crc32(data):08x}".encode())
    return b"\r\n".join(lines) + b"\r\n.\r\n"


class Peer(socketserver.StreamRequestHandler):
    articles = {
        b"<fixture@test>": article(1),
        b"<next@test>": article(2),
        b"<pack@test>": article(1, 2),
    }

    def handle(self):
        try:
            self.respond()
        except ConnectionError:
            # SABnzbd may close an idle connection without QUIT.
            return

    def respond(self):
        self.wfile.write(b"200 fixture\r\n")
        for line in self.rfile:
            command = line.split()[0].upper()
            if command == b"QUIT":
                return
            if command in (b"BODY", b"ARTICLE", b"STAT"):
                message = line.split()[1]
                if message not in self.articles:
                    self.wfile.write(b"430 No such article\r\n")
                    continue
                code = {b"BODY": b"222", b"ARTICLE": b"220", b"STAT": b"223"}[command]
                self.wfile.write(code + b" 1 " + message + b"\r\n")
                if command == b"ARTICLE":
                    self.wfile.write(b"Subject: Fixture\r\n\r\n")
                if command != b"STAT":
                    self.wfile.write(self.articles[message])
            elif command == b"GROUP":
                self.wfile.write(b"211 1 1 1 alt.test\r\n")
            else:
                self.wfile.write(b"500 unsupported\r\n")


def exercise(root, port, peer):
    key = os.environ.get("SAB_TEST_KEY") or secrets.token_hex(16)
    complete = root / "complete"
    complete.mkdir()
    config = root / "sabnzbd.ini"
    config.write_text(f"""[misc]
host = 127.0.0.1
port = {port}
launch_browser = 0
check_new_rel = 0
enable_https = 0
download_dir = {root / 'incomplete'}
complete_dir = {complete}
api_key = {key}
[servers]
[[fixture]]
host = 127.0.0.1
port = {peer}
connections = 1
enable = 1
ssl = 0
""", encoding="utf-8")
    nzb = root / "fixture.nzb"
    nzb.write_text("""<?xml version="1.0" encoding="UTF-8"?>
<nzb xmlns="http://www.newzbin.com/DTD/2003/nzb">
<file poster="test" date="1770000000" subject="&quot;Fixture.zip&quot; yEnc (1/1)">
<groups><group>alt.test</group></groups>
<segments><segment bytes="16384" number="1">fixture@test</segment></segments>
</file></nzb>""", encoding="utf-8")

    def api(mode):
        form = urllib.parse.urlencode(dict(mode=mode, output="json", apikey=key))
        with urllib.request.urlopen(f"http://127.0.0.1:{port}/api", form.encode(), timeout=3) as reply:
            return reply.read()

    client = subprocess.Popen([*sys.argv[1:], "-f", str(config), "-b", "0", "-s", f"127.0.0.1:{port}"])
    ready = False
    try:
        for _ in range(60):
            if client.poll() is not None:
                raise RuntimeError("fixture exited during setup")
            try:
                if "queue" in json.loads(api("queue")):
                    ready = True
                    break
            except OSError:
                pass
            time.sleep(0.5)
        if not ready:
            raise RuntimeError("fixture did not start")

        if os.environ.get("SAB_TEST_CONTAINER"):
            (root / "ready").touch()
            client.wait(timeout=300)
            raise RuntimeError("SABnzbd exited during the Docker test")

        env = dict(os.environ, SAB_TEST_PORT=str(port), SAB_TEST_COMPLETE=str(complete),
                   SAB_TEST_KEY=key, SAB_TEST_NZB=str(nzb))
        subprocess.run(["cargo", "test", "--locked", "sabnzbd_lifecycle", "--", "--ignored",
                        "--nocapture"], env=env, check=True)
    finally:
        try:
            if ready:
                api("shutdown")
            client.wait(timeout=10)
        except (OSError, subprocess.TimeoutExpired):
            client.terminate()
            client.wait(timeout=10)


if __name__ == "__main__":
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    with tempfile.TemporaryDirectory() as temporary, socketserver.ThreadingTCPServer(("127.0.0.1", 0), Peer) as server:
        root = temporary
        if os.environ.get("SAB_TEST_CONTAINER"):
            root = "/fixture"
            port = int(os.environ["SAB_TEST_PORT"])
        server.daemon_threads = True
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            exercise(Path(root), port, server.server_address[1])
        finally:
            server.shutdown()
