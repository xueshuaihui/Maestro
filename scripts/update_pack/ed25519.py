#!/usr/bin/env python3
"""Pure-Python Ed25519 (RFC 8032), dependency-free.

Why hand-rolled instead of `cryptography` / `openssl`:

  * the repo's dev machines ship LibreSSL 3.3.6, whose `genpkey` rejects
    `ED25519` ("Algorithm ED25519 not found"), so the openssl CLI route is out;
  * `cryptography` is not installed in either the system python or `.venv`, and
    the repo explicitly avoids adding runtime dependencies for tooling;
  * the production verifier will use a real library (ed25519-dalek) inside the
    Rust shell, so only the *artifact signer* and the *reference verifier* need
    an implementation here.

This module is therefore a small, self-contained reference implementation:
extended twisted-Edwards coordinates internally, affine at the boundary.
Correctness is pinned by the RFC 8032 test vectors and by an interop check
against Node's `crypto` (which is a real OpenSSL-backed Ed25519) in
`verify.py --selftest`.

Speed: pure Python, but extended coordinates avoid a modular inversion per
point addition, so a sign/verify pair costs a few milliseconds — enough for
pack builds and the negative-test matrix.
"""
from __future__ import annotations

import hashlib

BITS = 256
Q = 2**255 - 19
L = 2**252 + 27742317777372353535851937790883648493


def _sha512(data: bytes) -> bytes:
    return hashlib.sha512(data).digest()


def _inv(x: int) -> int:
    return pow(x, Q - 2, Q)


D = (-121665 * _inv(121666)) % Q
SQRT_M1 = pow(2, (Q - 1) // 4, Q)


def _x_recover(y: int) -> int:
    """Recover x from y on the curve -x^2 + y^2 = 1 + d x^2 y^2."""
    xx = (y * y - 1) * _inv(D * y * y + 1)
    x = pow(xx, (Q + 3) // 8, Q)
    if (x * x - xx) % Q != 0:
        x = (x * SQRT_M1) % Q
    if (x * x - xx) % Q != 0:
        raise ValueError("point is not on the curve")
    if x & 1:
        x = Q - x
    return x


_BY = (4 * _inv(5)) % Q
_BX = _x_recover(_BY)
# Base point in extended coordinates (X, Y, Z, T)
B = (_BX, _BY, 1, (_BX * _BY) % Q)
IDENTITY = (0, 1, 1, 0)


def _add(p, q):
    x1, y1, z1, t1 = p
    x2, y2, z2, t2 = q
    a = ((y1 - x1) * (y2 - x2)) % Q
    b = ((y1 + x1) * (y2 + x2)) % Q
    c = (2 * t1 * t2 * D) % Q
    d = (2 * z1 * z2) % Q
    e = b - a
    f = d - c
    g = d + c
    h = b + a
    return ((e * f) % Q, (g * h) % Q, (f * g) % Q, (e * h) % Q)


def _double(p):
    x1, y1, z1, _ = p
    a = (x1 * x1) % Q
    b = (y1 * y1) % Q
    c = (2 * z1 * z1) % Q
    d = -a
    e = ((x1 + y1) * (x1 + y1) - a - b) % Q
    g = d + b
    f = g - c
    h = d - b
    return ((e * f) % Q, (g * h) % Q, (f * g) % Q, (e * h) % Q)


def _scalar_mult(p, e: int):
    if e == 0:
        return IDENTITY
    q = IDENTITY
    addend = p
    while e:
        if e & 1:
            q = _add(q, addend)
        addend = _double(addend)
        e >>= 1
    return q


def _encode_point(p) -> bytes:
    x, y, z, _ = p
    zinv = _inv(z)
    x = (x * zinv) % Q
    y = (y * zinv) % Q
    return (y | ((x & 1) << 255)).to_bytes(32, "little")


def _decode_point(data: bytes):
    if len(data) != 32:
        raise ValueError("point must be 32 bytes")
    y = int.from_bytes(data, "little")
    sign = (y >> 255) & 1
    y &= (1 << 255) - 1
    if y >= Q:
        raise ValueError("y out of range")
    x = _x_recover(y)
    if (x & 1) != sign:
        x = Q - x
    return (x, y, 1, (x * y) % Q)


def _clamp(h: bytes) -> int:
    a = int.from_bytes(h[:32], "little")
    a &= (1 << 254) - 8
    a |= 1 << 254
    return a


def _hash_to_scalar(data: bytes) -> int:
    return int.from_bytes(_sha512(data), "little") % L


def public_key(secret_seed: bytes) -> bytes:
    """Derive the 32-byte public key from a 32-byte secret seed."""
    if len(secret_seed) != 32:
        raise ValueError("secret seed must be 32 bytes")
    h = _sha512(secret_seed)
    a = _clamp(h)
    return _encode_point(_scalar_mult(B, a))


def sign(message: bytes, secret_seed: bytes, public: bytes | None = None) -> bytes:
    """Produce a 64-byte detached signature over `message`."""
    if len(secret_seed) != 32:
        raise ValueError("secret seed must be 32 bytes")
    public = public or public_key(secret_seed)
    if len(public) != 32:
        raise ValueError("public key must be 32 bytes")
    h = _sha512(secret_seed)
    a = _clamp(h)
    prefix = h[32:]
    r = _hash_to_scalar(prefix + message)
    r_enc = _encode_point(_scalar_mult(B, r))
    k = _hash_to_scalar(r_enc + public + message)
    s = (r + k * a) % L
    return r_enc + s.to_bytes(32, "little")


def verify(signature: bytes, message: bytes, public: bytes) -> bool:
    """Return True iff `signature` is valid for `message` under `public`."""
    if len(signature) != 64 or len(public) != 32:
        return False
    try:
        r_point = _decode_point(signature[:32])
        a_point = _decode_point(public)
    except ValueError:
        return False
    s = int.from_bytes(signature[32:], "little")
    if s >= L:
        return False
    k = _hash_to_scalar(signature[:32] + public + message)
    left = _scalar_mult(B, s)
    right = _add(r_point, _scalar_mult(a_point, k))
    return _encode_point(left) == _encode_point(right)


def _hex(data: bytes) -> str:
    return data.hex()


def _selftest() -> int:
    """RFC 8032 section 7.1 test vectors 1 and 2."""
    vectors = [
        (
            "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60",
            "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
            "",
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
        ),
        (
            "4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb",
            "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c",
            "72",
            "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
        ),
    ]
    failures = 0
    for seed_hex, pub_hex, msg_hex, sig_hex in vectors:
        seed = bytes.fromhex(seed_hex)
        pub = public_key(seed)
        msg = bytes.fromhex(msg_hex)
        sig = sign(msg, seed, pub)
        if _hex(pub) != pub_hex:
            print(f"FAIL public key: {_hex(pub)} != {pub_hex}")
            failures += 1
        if _hex(sig) != sig_hex:
            print(f"FAIL signature: {_hex(sig)} != {sig_hex}")
            failures += 1
        if not verify(sig, msg, pub):
            print("FAIL verify of a valid signature")
            failures += 1
        bad = bytearray(sig)
        bad[0] ^= 1
        if verify(bytes(bad), msg, pub):
            print("FAIL verify accepted a tampered signature")
            failures += 1
    if failures:
        return 1
    print("ed25519: RFC 8032 vectors 1-2 OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(_selftest())
