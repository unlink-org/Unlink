# Unlink — Protocol 10: Deep decompile of the Quest Air Link native daemon (`libxrspdhelper.so`)

Target: `_local\libxrspdhelper.so` — 5,090,400-byte ARM64 ELF, image
base 0 (vaddr == file offset), symbols intact, statically linked BoringSSL.

Tooling: rizin fails on this ELF ("no program headers"); REA's Ghidra MCP accepts PE only.
All evidence below is from capstone (5.0.7) + the ELF section/symbol parser in
`_local/elf_syms.py`, driven by the purpose-built disassembler `_local/da.py` (resolves
`adrp+add` string literals, `bl`/`b` targets to ELF symbol names, and `func_of()` for
static-function boundaries). Reproduce any block with:

```
python _local\da.py <vaddr> <size> [label]
```

This doc answers the central question: **why the Quest's BoringSSL computes a Finished
`verify_data` that differs from the standard
`SHA384(ClientHello ‖ server_flight ‖ client_flight)`.** The answer is **not** a custom
transcript, custom BIO, or non-standard message order inside the daemon — the daemon runs
**stock BoringSSL `SSL_connect`**. The divergence comes from the **extended_master_secret
(RFC 7627) key schedule** negotiated in the ClientHello, which our reconstruction scripts
did not implement.

---

## 1. Executive summary (the reason the Finished differs)

1. The daemon builds **one** `SSL` object and drives it with **stock BoringSSL**
   `SSL_connect` (client role). The SSL_CTX/SSL wrappers (`XrspSslCreate`,
   `XrspSslSetWriteFd`, `XrspSslSetReadFd`, `XrspSslConnect`, …) are **4-byte tail-call
   thunks** straight into BoringSSL (`SSL_new`, `SSL_set_wfd`, `SSL_set_rfd`,
   `SSL_connect`). There is **no** custom BIO, **no** memory BIO, **no**
   `SSL_set_cert_verify_callback`, **no** manual transcript handling anywhere in the daemon
   code region (`0x1c0000–0x1f3000`). Verified by xref: every `SSL_set_bio` /
   `BIO_new_mem_buf` / `SSL_do_handshake` call site lives inside BoringSSL itself
   (`0x23xxxx`/`0x2exxxx`), never in daemon code.

2. The split full-duplex transport is achieved purely with **`SSL_set_rfd(socketA)` +
   `SSL_set_wfd(socketB)`** on the single SSL object. BoringSSL creates two independent
   `BIO_s_socket` BIOs (method type `0x505`) — read BIO on socket A, write BIO on socket B.
   The handshake transcript is therefore hashed by BoringSSL's **standard state machine in
   standard processing order** (ClientHello written → server flight read → client flight
   written). That order is exactly `ClientHello ‖ server_flight ‖ client_flight`.

3. Because the wire bytes and the transcript order are standard, the **only** remaining
   variable that changes `verify_data` is the **master-secret derivation**. The Quest's
   ClientHello advertises **extended_master_secret (ext `0x0017`)** (and `0x0023`
   session_ticket, `0x0016` encrypt_then_mac, `0x000d` sigalgs). The server flight echoes
   `0x0017` (doc 08). With EMS negotiated, BoringSSL (RFC 7627) computes:

   ```
   master_secret = PRF(pre_master, "extended master secret", session_hash)
   session_hash  = Hash(handshake messages up to and including ClientKeyExchange)
   ```

   Our reconstruction scripts (`_local/fresh_fin.py`, `_local/quest_fin.py`,
   `scratch/split_server.py`) instead used the **legacy** derivation:

   ```
   master_secret = PRF(pre_master, "master secret", client_random ‖ server_random)
   ```

   Different label + different seed ⇒ different `master_secret` ⇒ different `key_block` ⇒
   different Finished `verify_data`, **even though every handshake byte on the wire is
   identical**. This is the root cause. Fix: implement RFC 7627 EMS in the server (use
   `session_hash` = SHA-384 of the handshake transcript truncated at ClientKeyExchange, label
   `"extended master secret"`).

---

## 2. `XrspSocketClientTransportSecureCreate` — socket pairing & SSL wiring

`0x1eaebc`, 1772 bytes. Signature (from the mangled name
`_Z37XrspSocketClientTransportSecureCreatePKctP7x509_stP11evp_pkey_stPN4arvr12system_utils17InterruptionTokenE`):

```
XrspSocketClientTransportSecureCreate(const char* host, uint16_t port,
                                      X509* cert, EVP_PKEY* key,
                                      InterruptionToken* token)   // x0..x4
```

Prologue saves args: `x21=host(x0)`, `w19=port(w1)`, `x25=cert(x2)`, `x24=key(x3)`,
`x23=token(x4)`. Then:

```
0x1eaf04  bl  OPENSSL_init_ssl
0x1eaf08  bl  XrspSocketStackAcquire
0x1eaf3c  bl  XrspSocketAddrByHostName(host, &addr, ...)   ; resolve host
0x1eafa0  mov w0,#0x1f0 ; bl 0x48fc7c                       ; operator new(0x1f0) -> this (x19)
          ... zero-initialise this[0..0x1e8] ...
0x1eb034  bl  sub_1ecb70   (tag="regular connection",        addr, token)  ; -> w22 = socket A
0x1eb050  bl  sub_1ed784   (tag="regular connection",        fd=w22)        ; connect A
0x1eb0f8  ... if A failed, fall through to retransmit path ...
0x1eb110  bl  sub_1ecb70   (tag="retransmit storm workaround", addr, token) ; -> w23 = socket B
0x1eb12c  bl  sub_1ed784   (tag="retransmit storm workaround", fd=w23)      ; connect B
0x1eb140  bl  getpeername_or_throw(w22, &sockaddr)          ; peer addr of A
0x1eb14c  bl  XrspCreateQOSManager                          ; -> this+0x1c8
0x1eb1f0  bl  sub_1eeb34   (QOSMgr, fdA=w22, ...)            ; attach socket A (QoS)
0x1eb210  bl  sub_1eeb34   (QOSMgr, fdB=w23, ...)            ; attach socket B (QoS)
0x1eb23c  bl  sub_1f0754   (this=x19, cert=x25, key=x24, as_server=w3=0)  ; SSL SETUP
```

Key structural facts:

- **Two TCP sockets**, both `connect()`ed to the PC. Socket **A** is created with the tag
  `"regular connection"` and stored at **`this+0x138`** (`w22`). Socket **B** is created with
  the tag `"retransmit storm workaround"` and stored at **`this+0x13c`** (`w23`). The tag
  strings are at `0xd43ff` and `0xda0b27` respectively.
- The `this` object is `0x1f0` bytes; the two fds live at `+0x138` (A) and `+0x13c` (B).
- `sub_1eeb34` is **QoS/socket-option setup only** (sets `"RemoteHeadset/DefaultQosType"`,
  reads `"dataset"`/`"label"` markers). It does **not** touch the TLS transcript.
- `w3` (the `as_server` flag passed to `sub_1f0754`) is **0** here → **client role**.

### Socket creation/connect helpers
- `sub_1ecb70(tag, addr, token)` — `XrspSocketCreate`-style: allocates a socket, applies the
  connection tag (`SO_MARK`/QoS label) and the `retransmit storm workaround` marker.
- `sub_1ed784(tag, fd)` — connects the socket (TCP connect to the resolved PC address).
- Both are static (no ELF symbol); sizes bounded by the next symbol `0x1eede4`.

---

## 3. `sub_1f0754` — SSL_CTX / SSL configuration (the decisive function)

`0x1f0754`, ~1400 bytes (next symbol `XrspSocketErrNo` at `0x1f1a04`). Args:
`(this=x22, cert=x23, key=x20, as_server=w21)`. It installs a transport vtable into `this`
and builds the SSL_CTX/SSL exactly as follows:

```
; --- install transport vtable into this+0x20..0x58 (post-handshake app transport) ---
0x1f07a4  str  x(0x1f1174) -> this+0x20
0x1f07b0  stp  xzr, x(0x1f1590) -> this+0x38
0x1f07bc  str  x(0x1f160c) -> this+0x50
0x1f07c4  str  x(0x1f13a0) -> this+0x30
0x1f07cc  str  w8(=9 or 8) -> this+0     ; state/refcount

; --- SSL_CTX (client method because as_server bit0 = 0) ---
0x1f07d4  bl  XrspSslContextCreate(as_server)      ; -> x19 = SSL_CTX
0x1f07e8  bl  XrspSslContextSetMinProtoVersion(0x303)   ; TLS 1.2
0x1f07f4  bl  XrspSslContextSetMaxProtoVersion(0x303)   ; TLS 1.2
0x1f0804  bl  XrspSslContextSetCiherList("AES256-GCM-SHA384")  ; -> cipher 0x009d only
0x1f0818  bl  XrspSslContextSetCertificate(cert)
0x1f082c  bl  XrspSslContextSetPrivateKey(key)
0x1f083c  bl  XrspSslContextCheckPrivateKey
0x1f0854  bl  XrspSslContextSetVerifyCallback(ctx, 0x1f1934)  ; SSL_CTX_set_verify(PEER, cb)

; --- one SSL object ---
0x1f085c  bl  XrspSslCreate(ctx)                   ; -> x20 = SSL

; --- split read/write fds on the SAME SSL object ---
0x1f0868  add x24, this, #0x13c          ; &fdB
0x1f0870  ldar w8,[x24]                  ; fdB
0x1f087c  csel x8, 0x138, 0x13c, eq      ; if fdB==-1 use 0x138 else 0x13c  (WRITE fd)
0x1f088c  bl  XrspSslSetWriteFd(ssl, fd) ; SSL_set_wfd(ssl, fdB)   <-- socket B
0x1f0894  add x23, this, #0x138          ; &fdA
0x1f08a0  bl  XrspSslSetReadFd(ssl, fdA) ; SSL_set_rfd(ssl, fdA)   <-- socket A

0x1f08a8  tbz w21,#0, 0x1f0a94           ; as_server==0 (client) -> SSL_connect path
...
0x1f0a94  mov x0,x20 ; bl XrspSslConnect  ; SSL_connect(ssl)
0x1f0b20  mov w25,w0                     ; result
0x1f0b2c  bl  XrspSslGetPeerCert(ssl)    ; SSL_get_peer_certificate
0x1f0b48  stp x19,x20,[this,#0x1d8]      ; store ctx, ssl
0x1f0b4c  str x23,[this,#0x1e8]          ; store peer cert
```

(The `as_server==1` branch, `0x1f08ac`, does non-blocking + `select()` on both fds then
`XrspSslAccept` → `SSL_accept`; that is the *server* transport
`XrspSocketServerTransportSecureCreate` at `0x1eb5a8`, not used by the Quest client.)

### The wrappers are stock BoringSSL thunks
Each `XrspSsl*` is a 4-byte `b` into BoringSSL (confirmed by disassembly):

| Wrapper | Addr | Target |
|---|---|---|
| `XrspSslContextCreate` | `0x1f2c50` | `TLS_client_method`/`TLS_server_method` → `SSL_CTX_new` |
| `XrspSslCreate` | `0x1f2c78` | `SSL_new` (`0x239a64`) |
| `XrspSslSetWriteFd` | `0x1f2cbc` | `SSL_set_wfd` (`0x23b928`) |
| `XrspSslSetReadFd` | `0x1f2cc0` | `SSL_set_rfd` (`0x23ba40`) |
| `XrspSslConnect` | `0x1f2cc8` | `SSL_connect` (`0x23c158`) |
| `XrspSslAccept` | `0x1f2cc4` | `SSL_accept` (`0x23bf54`) |
| `XrspSslGetPeerCert` | `0x1f2ce4` | `SSL_get_peer_certificate` |
| `XrspSslContextSetCiherList` | `0x1f2ca0` | `SSL_CTX_set_cipher_list` (`0x23d7ec`) |
| `XrspSslContextSetVerifyCallback` | `0x1f2cb0` | `SSL_CTX_set_verify(ctx, 1, cb)` |

`SSL_set_wfd` (`0x23b928`) and `SSL_set_rfd` (`0x23ba40`) both create a **`BIO_s_socket`**
(method type `0x505`, `BIO_new(BIO_s_socket())` at `0x23bab0`/`0x23bab4`) and attach it via
`SSL_set_bio` to the SSL's wbio (`ssl+0x18`) / rbio (`ssl+0x20`). No custom BIO method, no
memory BIO.

**Conclusion:** the TLS handshake and its transcript hashing are 100% stock BoringSSL. The
daemon contributes only: TLS1.2, cipher 0x009d, client role, split rfd/wfd, verify-mode PEER
with an always-1 callback.

---

## 4. Verify callback `0x1f1934` (full)

```
0x1f1934  stp x29,x30,[sp,#-0x10]!
0x1f1938  mov x29,sp
0x1f193c  mov w1,w0                                   ; w0 = preverify_ok
0x1f1940  adrp x0,#0xdd000
0x1f1944  add  x0,x0,#0x968                           ; "XrspSocketTransport cert preverify_ok: %d"
0x1f1948  bl   XrspLogInfo
0x1f194c  mov  w0,#1                                  ; return 1  (ALWAYS accept)
0x1f1950  ldp  x29,x30,[sp],#0x10
0x1f1954  ret
```

The callback logs `preverify_ok` and **unconditionally returns 1** — the Quest accepts any
server certificate (no pinning, no chain validation). This matches doc 06. It has **no**
effect on the Finished computation.

---

## 5. Post-handshake application transport (NOT the TLS BIO)

The vtable installed at `this+0x20..0x58` is the **application-data** `XrspTransport`
(vtable methods `_XrspSocketTransportTcpRead` `0x1edd7c`,
`XrspSocketTransportConnectedWritev` `0x1edfac`, etc.). These are used **after** the TLS
handshake to shuttle capnp bytes, and they read/write the raw fds directly:

- `_XrspSocketTransportTcpRead` (`0x1edd7c`): `XrspSocketRecv(fdA=*(this+0x138), buf, len,
  0x100)`.
- `XrspSocketTransportConnectedWritev` (`0x1edfac`): picks a target fd by comparing
  `*(this+0x138)` vs `*(this+0x13c)` against `-1`, then `XrspSocketSend(fd, …)`; when the
  "connected" flag (`this+0x100`) is set it writes to the **other** socket too
  (branch `0x1ee130`). This dual-write is the application-layer retransmit-storm
  workaround — it is **not** in the TLS path (TLS uses the kernel socket BIOs created by
  `SSL_set_rfd/wfd`, which bypass this vtable entirely).

So the "split socket" behaviour at the TLS layer is entirely explained by
`SSL_set_rfd(A)`/`SSL_set_wfd(B)`; the vtable is irrelevant to the handshake hash.

---

## 6. Fingerprint handling (post-Finished, pairing layer)

- `PairingCodes::X509_to_Fingerprint` (`0x1ca238`) = SHA-256 over the DER cert (per doc 03).
- `TransportBasedChannel::getPeerCertFingerprint` (`0x1c4930`) →
  `XrspSocketGetPeerCertFingerprint` (`0x1e9180`).
- The `"Certificate fingerprints do not match"` strings (`0xd6856`, `0xd6862`, `0xd726e`,
  `0xd727a`) and `"Failed to get cert fingerprint, exiting"` (`0xd6e8a`) live in the
  pairing/capnp layer (the `initializeParticipant`/pairing-result code), **not** in the TLS
  Finished path. The only daemon-side xref that resolves cleanly is
  `"oculus_xrs_xrspd_received_cert_fingerprint"` at `0x19b884` inside
  `XrspdHelper::initializeParticipant` — a telemetry event, not a comparison.
- `X509_to_PEM` `0x1ca070`, `PEM_to_X509` `0x1c9fc0`, `generateKeyCertPair` `0x1c9b60`,
  `generateConfirmationCode` `0x1c8f6c`, `validateHash` `0x1c8e74` are the pairing-code
  helpers and do not participate in the TLS transcript.

These fingerprint checks run **after** a successful handshake and are a separate concern from
the Finished mismatch.

---

## 7. Root cause — extended_master_secret (RFC 7627)

### Evidence from the wire (ClientHello, `_local/fresh_fin.py`)
Parsed ClientHello extension block (length 58):

```
ext 0x0023 len 0     session_ticket (empty)
ext 0x0016 len 0     encrypt_then_mac (empty)
ext 0x0017 len 0     extended_master_secret (empty)   <-- EMS offered
ext 0x000d len 42    signature_algorithms
```

Cipher suite offered: `0x009d` (TLS_RSA_WITH_AES_256_GCM_SHA384) + `0x00ff` (EMPTY_RENEG).
The server flight (doc 08) echoes `0xff01` (renegotiation_info) + `0x0023` + **`0x0017`**
(extended_master_secret). With `0x0017` present in **both** ClientHello and ServerHello,
**EMS is negotiated**.

### What BoringSSL does under EMS (stock behaviour)
Per RFC 7627 §4, when EMS is negotiated the master secret is:

```
session_hash  = Hash(HandshakeType ClientHello ... HelloRequest || ClientKeyExchange)
                (i.e. the handshake transcript truncated *at and including* ClientKeyExchange,
                 excluding CertificateVerify, ChangeCipherSpec, Finished)
master_secret = PRF(pre_master_secret, "extended master secret", session_hash)
```

The PRF label is `"extended master secret"` (not `"master secret"`) and the seed is
`session_hash` (not `client_random ‖ server_random`). For TLS 1.2 with the SHA-384 PRF the
hash is SHA-384.

### What our reconstruction scripts did (legacy, wrong under EMS)
`_local/fresh_fin.py` and `_local/quest_fin.py`:

```python
master = prf(pre, "master secret", client_random + sr, 48)          # legacy
handshake_hash = sha384(ch + flight + hsbuf).digest()
exp_cf = prf(master, "finished", handshake_hash, 12)
```

Output (representative):

```
INDEPENDENT exp_cf 6ed4d4a6619154c2341d7307   # our legacy computation
server expected    6a683df01608facd3eafc929   # what the Quest actually sent/derived
```

They never implement EMS, so `master_secret` (and therefore `key_block` and the Finished
`verify_data`) is wrong, despite the handshake bytes being byte-identical.

### Why this is "the server is standard-correct but the Finished differs"
A standard TLS **server** that honours EMS derives keys exactly as the Quest does, so it
would interop — the wire handshake is standard. The mismatch appears only in a *re-implementation*
that hard-codes the legacy PRF. The Quest's BoringSSL is behaving per RFC 7627; our
`split_server.py` key schedule is not.

### The fix for `scratch/split_server.py` (and the Rust port)
1. Detect EMS: `0x0017` present in both ClientHello and ServerHello.
2. Compute `session_hash = SHA384(ClientHello ‖ ServerHello ‖ Certificate ‖
   ServerHelloDone ‖ ClientKeyExchange)` — i.e. the transcript **up to and including
   ClientKeyExchange**, *before* the client's CertificateVerify/CCS/Finished.
   (For full-mTLS with CertificateRequest, include the server CertificateRequest in the hash
   as sent; the hash covers every handshake message the peer has processed so far.)
3. `master_secret = PRF(pre, "extended master secret", session_hash, 48)`.
4. `key_block = PRF(master, "key expansion", server_random ‖ client_random)` (unchanged).
5. Finished `verify_data = PRF(master, "finished", Hash(handshake transcript incl. all
   messages through this Finished's predecessor), 12)` (unchanged except it now uses the
   EMS-derived master).

After this change the locally computed `exp_cf` will equal the Quest's value.

---

## 8. Address map (quick reference)

| Address | Symbol / role |
|---|---|
| `0x1eaebc` | `XrspSocketClientTransportSecureCreate` (socket pair + SSL wiring) |
| `0x1eb5a8` | `XrspSocketServerTransportSecureCreate` (server variant, unused by Quest) |
| `0x1ecb70` | `sub_1ecb70` socket create (tags `"regular connection"` / `"retransmit storm workaround"`) |
| `0x1ed784` | `sub_1ed784` socket connect |
| `0x1eeb34` | `sub_1eeb34` QoS/socket-option attach (`RemoteHeadset/DefaultQosType`) |
| `0x1f0754` | `sub_1f0754` **SSL_CTX/SSL setup + SSL_connect** |
| `0x1f1934` | verify callback (logs `preverify_ok`, returns 1) |
| `0x1f2c50` | `XrspSslContextCreate` → `SSL_CTX_new` |
| `0x1f2c78` | `XrspSslCreate` → `SSL_new` |
| `0x1f2cbc` / `0x1f2cc0` | `XrspSslSetWriteFd`/`SetReadFd` → `SSL_set_wfd`/`SSL_set_rfd` |
| `0x1f2cc8` / `0x1f2cc4` | `XrspSslConnect`/`Accept` → `SSL_connect`/`SSL_accept` |
| `0x1f2cb0` | `XrspSslContextSetVerifyCallback` → `SSL_CTX_set_verify(ctx,1,cb)` |
| `0x23b928` / `0x23ba40` | BoringSSL `SSL_set_wfd` / `SSL_set_rfd` (create `BIO_s_socket`) |
| `0x1edd7c` | `_XrspSocketTransportTcpRead` (app transport, recv fdA) |
| `0x1edfac` | `XrspSocketTransportConnectedWritev` (app transport, dual-write) |
| `0x1c4cc8` / `0x1c4bb0` | `Channel::tlsClient` / `tlsServer` (wrap the Secure*Create) |
| `0x1ca238` | `PairingCodes::X509_to_Fingerprint` (SHA-256 of cert) |
| `0x1c4930` / `0x1e9180` | `getPeerCertFingerprint` / `XrspSocketGetPeerCertFingerprint` |

String literals: `"AES256-GCM-SHA384"` `0xe5294`; `"regular connection"` `0xd43ff`;
`"retransmit storm workaround"` `0xda0b27`; `"XrspSocketTransport cert preverify_ok: %d"`
`0xdd968`; `"Certificate fingerprints do not match"` `0xd6856`/`0xd6862`.

---

## 9. What was ruled out

- **Custom / memory BIO:** none. `SSL_set_bio`/`BIO_new_mem_buf` call sites are all inside
  BoringSSL; daemon uses only `SSL_set_rfd`/`SSL_set_wfd` → `BIO_s_socket`.
- **Two SSL objects / one-SSL-per-socket:** no. Exactly one `SSL_new`, with rfd=A, wfd=B.
- **`SSL_set_cert_verify_callback`:** absent. Only `SSL_CTX_set_verify` with the always-1
  callback.
- **Manual transcript / `SSL_get_finished` tricks:** none in daemon code.
- **Non-standard message order:** no. Order is BoringSSL's standard client state machine,
  which equals `ClientHello ‖ server_flight ‖ client_flight`.
- **Certificate pinning:** no (verify callback returns 1).

The single remaining degree of freedom that changes `verify_data` is the **key schedule**,
and the ClientHello's `0x0017` extension selects **RFC 7627 extended_master_secret** — the
root cause of the Finished mismatch.
