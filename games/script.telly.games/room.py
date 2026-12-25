"""Two seats, and the small web server the phones talk to. It only runs while the games are open."""
import ipaddress
import json
import secrets
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

PORT = 8766
GONE = 6  # seconds without a word before a seat is free again
PAGE = Path(__file__).parent / "phone.html"


class Room:
    """Phones call from server threads, the TV from the main one: take the lock."""

    def __init__(self):
        self.lock = threading.Lock()
        self.keys = [None, None]
        self.seen = [0.0, 0.0]
        self.ping = [0, 0]
        self.game = None

    def present(self, now):
        for seat in (0, 1):
            if self.keys[seat] and now - self.seen[seat] > GONE:
                self.keys[seat] = None
        return [key is not None for key in self.keys]

    def ready(self, here):
        """Most games need two players. One that doesn't has its own say."""
        return self.game.ready(here) if hasattr(self.game, "ready") else all(here)

    def join(self, now):
        here = self.present(now)
        if all(here):
            return {"error": "Two players are already in"}
        seat = here.index(False)
        self.keys[seat], self.seen[seat] = secrets.token_hex(8), now
        return {"key": self.keys[seat], "seat": seat}

    def talk(self, message, now):
        here = self.present(now)
        key = message.get("key")
        if not isinstance(key, str) or key not in self.keys:
            return {"error": "Join again"}
        seat = self.keys.index(key)
        self.seen[seat] = now
        ping = message.get("ping")
        if is_number(ping):
            self.ping[seat] = int(min(max(ping, 0), 9999))
        if self.game is None:
            return {"seat": seat, "show": "wait", "text": "Pick a game on the TV"}
        if not self.ready(here):
            return {"seat": seat, "show": "wait", "text": "Waiting for the other player"}
        self.game.hear(seat, message)
        return {"seat": seat, **self.game.phone(seat)}


def is_number(value):
    return isinstance(value, (int, float)) and not isinstance(value, bool) and value == value


def is_home(address):
    try:
        ip = ipaddress.ip_address(address)
    except ValueError:
        return False
    return ip.is_private or ip.is_loopback


def is_home_host(host):
    """An address, or a bare or .local name. Stops a public domain pointed at the box."""
    name = host.rsplit(":", 1)[0] if host.count(":") == 1 else host
    return is_home(name) or bool(name) and ("." not in name or name.endswith(".local"))


class Phone(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    disable_nagle_algorithm = True
    timeout = 2  # an idle connection ends by itself, so closing the games never waits long

    def answer(self, status, kind, body):
        if self.server.closing:
            self.close_connection = True
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        if self.close_connection:
            self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(body)

    def refuse(self, status, why):
        self.close_connection = True  # any unread body goes with it
        self.answer(status, "text/plain", why.encode())

    def is_allowed(self):
        if is_home(self.client_address[0]) and is_home_host(self.headers.get("Host", "")):
            return True
        self.refuse(403, "Open this page by the box's IP address")
        return False

    def do_GET(self):
        if not self.is_allowed():
            return
        if self.path != "/":
            return self.refuse(404, "Not found")
        self.answer(200, "text/html; charset=utf-8", PAGE.read_bytes())

    def do_POST(self):
        if not self.is_allowed():
            return
        # Other websites can't send this type without asking first, and they never get a yes.
        if self.headers.get("Content-Type") != "application/json":
            return self.refuse(415, "Expected application/json")
        size = self.headers.get("Content-Length", "")
        if not size.isdigit() or int(size) > 1000:
            return self.refuse(413, "Too long")
        try:
            message = json.loads(self.rfile.read(int(size)))
        except ValueError:
            message = None
        if not isinstance(message, dict):
            return self.refuse(400, "Expected a JSON object")
        room, now = self.server.room, time.monotonic()
        with room.lock:
            reply = room.join(now) if self.path == "/join" else room.talk(message, now)
        self.answer(200, "application/json", json.dumps(reply).encode())

    def log_message(self, *_):
        pass


class Server(ThreadingHTTPServer):
    # Kodi can't unload a script whose threads still run, so close() waits for them.
    daemon_threads = False

    def __init__(self, room, port=PORT):
        super().__init__(("0.0.0.0", port), Phone)
        self.room, self.closing = room, False
        self.thread = threading.Thread(target=self.serve_forever, kwargs={"poll_interval": 0.2})
        self.thread.start()

    def handle_error(self, *_):
        pass  # a phone went away mid-request

    def close(self):
        self.closing = True
        self.shutdown()
        self.thread.join()
        self.server_close()
