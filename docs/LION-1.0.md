# LION/1.0

Status: **types implemented, transport pending (M1)**. This document is the
contract the browser and `liond` will implement.

## Transport

- TCP port **5466**.
- TLS 1.3 only, ALPN `lion/1`, certificate issued by LIONCA.
- LIONDNS on TCP port **5467**; classic DNS on UDP/TCP 53 from the same zone.

## Handshake

```
client                                            server
  | ------------ TCP connect :5466 ----------------> |
  | ------------ LION/1.0 HELLO (clear) -----------> |
  | <----------- LION/1.0 HELLO-ACK (clear) -------- |
  | <=========== TLS 1.3 handshake ===============> |
  | ------------ LION/1.0 GET / (encrypted) -------> |
  | <----------- LION/1.0 200 OK (encrypted) ------ |
```

### HELLO

```text
LION/1.0 HELLO
host: blog.lion
version: 1.0
ua: Lion/0.1 (Windows 11; x64) LionCSS/1
caps: tls1.3, lua, ws, ranges
nonce: a91f...
```

### HELLO-ACK

```text
LION/1.0 HELLO-ACK
version: 1.0
status: 101 Switching Protocols
upgrade: tls/1.3
cert-key: sha256:4c2e...
caps: tls1.3, lua, ws
```

If the server does not speak `1.0` it answers with `status: 601` and no
`upgrade`, and the client closes the socket. The connection is never upgraded.

### After the upgrade

```text
LION/1.0 GET /index.lion
host: blog.lion
accept: text/lion-html, text/lioncss, script/lua, image/*
```

```text
LION/1.0 200 OK
content-type: text/lion-html; charset=utf-8
content-length: 5123
cache: max-age=60
server: liond/0.1
```

Framing is `content-length` or chunked. LION/1.0 allows one request in flight
per connection; multiplexing is a later version, not a patch to this one.

## Why the 101 is safe

The `101` is sent before encryption, so an active attacker could strip it and
substitute a plaintext reply, or terminate TLS with a different certificate.

LIONDNS publishes a `CERT` record and a `LION` record for every domain. Both are
signed by the zone key chain (root → `.lion` → domain). The `LION` record
contains the SHA-256 of the certificate's public key. During the TLS handshake
the browser requires the leaf key to match that hash. A substituted certificate
therefore fails even if it chains to a trusted CA. `lion+tls://` skips the
cleartext phase entirely for hostile networks.

## Status codes

1xx–5xx keep HTTP's meaning. Lion adds:

| Code | Meaning |
|---|---|
| 601 | Protocol Version Mismatch |
| 602 | Untrusted Certificate |
| 603 | Lua Runtime Error |
| 604 | Node Handler Error |
| 605 | Domain Not Registered |
| 606 | Invalid DNS Signature |
| 607 | Registry Rate Limited |
| 608 | Registry Challenge Pending |

## LIONDNS

```text
LIONDNS/1.0 RESOLVE A blog.lion
client: lion/0.1
```

```text
LIONDNS/1.0 200 OK
name: blog.lion
record: A 10.0.0.12; ttl=300; sig=ed25519:9ab3...
record: CERT sha256:4c2e...; ttl=300; sig=ed25519:...
record: LION host=blog.lion, port=5466, cert=sha256:4c2e...; ttl=300; sig=...
```

Operations: `RESOLVE`, `REGISTER`, `VERIFY`, `RENEW`, `TRANSFER`, `DELETE`,
`LIST`.

Registration (`lion://register.dns`): `REGISTER` with the subscriber's Ed25519
key returns `201 Created` and a challenge token. The subscriber publishes the
token as a `TXT` record (or `/.well-known/lion.txt`), calls `VERIFY`, and the
domain becomes active. LIONCA then issues a short-lived certificate bound to
the same key, and the `CERT`/`LION` records make it self-verifying.
