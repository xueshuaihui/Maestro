"""Minimal pure-python CDP client (no third-party deps).

The verifier only needs one operation: Runtime.evaluate a JPEG-free JS
expression in the WebView2 renderer and read the by-value result. Doing the
WebSocket by hand keeps each capture at ~50-100 ms, which matters because the
Diagnostics screen polls system.getStatus every 1500 ms.
"""
import base64
import json
import os
import socket
import struct
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
PORT = int(os.environ.get("MAESTRO_CDP_PORT", "9339"))


def targets(port=None):
    port = port or PORT
    with urllib.request.urlopen("http://127.0.0.1:%d/json/list" % port, timeout=5) as fh:
        return json.load(fh)


def _recv_exact(sock, n):
    buf = b""
    while len(buf) < n:
        chunk = sock.recv(n - len(buf))
        if not chunk:
            raise ConnectionError("socket closed")
        buf += chunk
    return buf


def _read_frame(sock):
    b1, b2 = _recv_exact(sock, 2)
    opcode = b1 & 0x0F
    length = b2 & 0x7F
    if length == 126:
        length = struct.unpack(">H", _recv_exact(sock, 2))[0]
    elif length == 127:
        length = struct.unpack(">Q", _recv_exact(sock, 8))[0]
    masked = b2 & 0x80
    mask = _recv_exact(sock, 4) if masked else None
    payload = _recv_exact(sock, length)
    if mask:
        payload = bytes(c ^ mask[i % 4] for i, c in enumerate(payload))
    return opcode, payload


def _send_text(sock, text):
    data = text.encode("utf-8")
    mask = os.urandom(4)
    header = bytearray([0x81])
    n = len(data)
    if n < 126:
        header.append(0x80 | n)
    elif n < 65536:
        header.append(0x80 | 126)
        header += struct.pack(">H", n)
    else:
        header.append(0x80 | 127)
        header += struct.pack(">Q", n)
    header += mask
    masked = bytes(c ^ mask[i % 4] for i, c in enumerate(data))
    sock.sendall(bytes(header) + masked)


def evaluate(js, timeout=20.0, port=None):
    port = port or PORT
    page = None
    for t in targets(port):
        if t.get("type") == "page":
            page = t
            break
    if page is None:
        raise RuntimeError("no CDP page target")
    ws_url = page["webSocketDebuggerUrl"]
    host_port = ws_url.split("//", 1)[1].split("/", 1)[0]
    host, _, port_s = host_port.partition(":")
    sock = socket.create_connection((host, int(port_s)), timeout=timeout)
    key = base64.b64encode(os.urandom(16)).decode()
    req = (
        "GET %s HTTP/1.1\r\nHost: %s\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
        "Sec-WebSocket-Key: %s\r\nSec-WebSocket-Version: 13\r\n\r\n"
        % (ws_url.split(host_port, 1)[1], host_port, key)
    )
    sock.sendall(req.encode())
    buf = b""
    while b"\r\n\r\n" not in buf:
        buf += sock.recv(4096)
    if b" 101 " not in buf.split(b"\r\n", 1)[0]:
        raise RuntimeError("websocket handshake failed: %r" % buf.split(b"\r\n", 1)[0])
    msg = json.dumps({"id": 1, "method": "Runtime.evaluate",
                      "params": {"expression": js, "returnByValue": True}})
    _send_text(sock, msg)
    try:
        while True:
            opcode, payload = _read_frame(sock)
            if opcode == 0x8:
                raise RuntimeError("websocket closed early")
            if opcode != 0x1:
                continue
            obj = json.loads(payload.decode("utf-8", "replace"))
            if obj.get("id") == 1:
                if obj.get("result", {}).get("exceptionDetails"):
                    raise RuntimeError("JS exception: %s" % json.dumps(
                        obj["result"]["exceptionDetails"])[:800])
                return obj["result"]["result"].get("value")
    finally:
        try:
            sock.close()
        except OSError:
            pass
