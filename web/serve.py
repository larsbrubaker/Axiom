#!/usr/bin/env python3
"""Serves Axiom to this computer and to phones on the same Wi-Fi.

A phone gives its motion sensor only to an https page, so this serves https with a certificate it
makes for itself (kept in web/.cert, never committed). The phone will warn that it does not know
the certificate: choose to go on. Usage: python3 web/serve.py [port]    (build.sh first)

Phones that steer a game on a big screen talk to it through the games' site, so what they ask of
/api/pads/ is passed on there (AXIOM_SITE, https://greatfriendsgames.com unless told otherwise):
open the address for phones on the big screen too, for the code it shows carries it.
"""
import functools
import http.server
import os
import pathlib
import socket
import ssl
import subprocess
import sys
import threading
import urllib.parse

WEB = pathlib.Path(__file__).resolve().parent
DIST = WEB / "dist"
PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8543
SITE = urllib.parse.urlsplit(os.environ.get("AXIOM_SITE", "https://greatfriendsgames.com"))


def address():
    """This computer's address on the local network."""
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
        try:
            s.connect(("192.0.2.1", 9))  # Sends nothing; only picks the way out.
            return s.getsockname()[0]
        except OSError:
            return "127.0.0.1"


def certificate(ip):
    """A certificate for `ip`, made again whenever the address changes."""
    folder = WEB / ".cert"
    folder.mkdir(exist_ok=True)
    cert, key = folder / f"{ip}.pem", folder / f"{ip}.key"
    if not cert.exists():
        subprocess.run(
            ["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "365",
             "-subj", "/CN=axiom", "-keyout", key, "-out", cert,
             "-addext", f"subjectAltName=IP:{ip},IP:127.0.0.1,DNS:localhost",
             "-addext", "extendedKeyUsage=serverAuth"],
            check=True, capture_output=True)
        key.chmod(0o600)
    return cert, key


def pump(source, sink):
    """Everything one socket says to the other, until either is done."""
    try:
        while data := source.recv(65536):
            sink.sendall(data)
    except OSError:
        pass
    for end in (source, sink):
        try:
            end.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass


class Page(http.server.SimpleHTTPRequestHandler):
    """The built page, and nothing else in the folder."""

    def translate_path(self, path):
        clean = path.split("?")[0].split("#")[0]
        if clean in ("/", "/index.html"):
            return str(DIST / "index.html")
        file = (DIST / clean.lstrip("/")).resolve()
        built = file.is_file() and file.is_relative_to(DIST)
        return str(file if built else DIST / "not-served")

    def do_GET(self):
        if self.path.startswith("/api/pads/"):
            self.relay()
        else:
            super().do_GET()

    def relay(self):
        """Hands a phone's or the game's WebSocket on to the site, as if it had asked there."""
        self.close_connection = True
        # The site can't see who asked, so another site's page is turned away here.
        asker = urllib.parse.urlsplit(self.headers.get("Origin", "")).netloc
        if asker != self.headers.get("Host"):
            self.send_error(403, "Only this server's own pages may ask")
            return
        secure = SITE.scheme == "https"
        try:
            far = socket.create_connection((SITE.hostname, SITE.port or (443 if secure else 80)), 10)
            if secure:
                far = ssl.create_default_context().wrap_socket(far, server_hostname=SITE.hostname)
        except OSError:
            self.send_error(502, "The games' site cannot be reached")
            return
        far.settimeout(None)
        # The site answers its own pages only; a game in a window sends no Origin at all.
        own = ("host", "origin")
        lines = [f"GET {self.path} HTTP/1.1", f"Host: {SITE.netloc}"]
        lines += [f"{k}: {v}" for k, v in self.headers.items() if k.lower() not in own]
        far.sendall(("\r\n".join(lines) + "\r\n\r\n").encode())
        threading.Thread(target=pump, args=(far, self.connection), daemon=True).start()
        pump(self.connection, far)

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def log_message(self, *args):
        pass


if __name__ == "__main__":
    if not (DIST / "pkg/axiom_web_bg.wasm").exists():
        sys.exit("Nothing is built yet: run web/build.sh first")
    ip = address()
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(*certificate(ip))
    server = http.server.ThreadingHTTPServer(("0.0.0.0", PORT), functools.partial(Page))
    # The handshake happens in each connection's own thread, so a phone stuck on the
    # certificate warning cannot hold up the rest.
    server.socket = context.wrap_socket(server.socket, server_side=True,
                                        do_handshake_on_connect=False)
    print(f"On this computer:           https://localhost:{PORT}")
    print(f"On a phone on this Wi-Fi:   https://{ip}:{PORT}", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
