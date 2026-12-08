# Unlink — Protocol 08: The dual-socket split-TLS pairing transport (ROOT CAUSE)

Network addresses shown for individual devices are documentation examples.

This is the decisive finding. It explains every failed attempt: the Quest does **not**
run a standard TLS handshake on one socket. It runs a **split, full-duplex TLS 1.2
session across TWO TCP connections** — the "retransmit storm workaround" — where each
direction has its own socket and **the server speaks first on its socket without ever
receiving a ClientHello there**.

Source: `official_airlink_pairing_code_01.pcapng`, PC `198.51.100.11:52359`,
Quest `198.51.100.10` (two client ports 39650 and 39662). Parsed with a hand-rolled
pcapng/TCP re-assembler (`_local/parse_pcap2.py`, `_local/parse_tls.py`); streams saved
in `_local/streams/`.

## The two sockets (both client→PC:52359)

### Server socket — Quest port 39650 (PC → Quest = 2327 bytes FIRST; Quest → PC = 0 bytes)
The PC sends its **entire server side proactively**, before any ClientHello:
```
rec 0x16 v0303 len57   hs_type=2   ServerHello   (cipher 0x009d, ext: renegotiation_info,
                                                  extended_master_secret, session_ticket)
rec 0x16 v0303 len682  hs_type=11  Certificate   (CN=localhost, self-signed RSA-2048)
rec 0x16 v0303 len58   hs_type=13  CertificateRequest
rec 0x16 v0303 len4    hs_type=14  ServerHelloDone
rec 0x16 v0303 len874  hs_type=4   NewSessionTicket
rec 0x14 v0303 len1                  ChangeCipherSpec
rec 0x16 v0303 len40                 Finished (encrypted)
rec 0x00 v1703 len769                Application Data (server's first app msg, encrypted)
```
The Quest sends **0 bytes** on this socket. (The server can send ServerHello+Cert+CertReq+
SHD without a ClientHello because the cipher is fixed to 0x009d; it sends NewSessionTicket+
CCS+Finished only after it has the client's key exchange from the OTHER socket.)

### Client socket — Quest port 39662 (Quest → PC = 4182 bytes FIRST; PC → Quest = 12 bytes)
The Quest sends its **entire client side first**:
```
rec 0x16 v0301 len113  hs_type=1   ClientHello   (ciphers 0x009d + 0x00ff, no SNI/ALPN)
rec 0x16 v0303 len706  hs_type=11  Certificate   (CN=Oculus Air Link)
rec 0x16 v0303 len262  hs_type=16  ClientKeyExchange (RSA-encrypted premaster, 256B)
rec 0x16 v0303 len264  hs_type=15  CertificateVerify
rec 0x14 v0303 len1                  ChangeCipherSpec
rec 0x16 v0303 len40                 Finished (encrypted)
rec 0x17 v0303 len1136               Application Data (capnp Invite; 1112B plaintext)
rec 0x17 len168 / 72 / 72            more capnp (matches doc 04)
```
(The 4182B stream shows the flight twice — TCP retransmission in the capture; the real
client flight is ClientHello+Cert+KeyExchange+CertVerify+CCS+Finished, then app data.)
The PC sends **12 zero bytes** (`00`×12) on this socket — a placeholder/keepalive.

## Why every standard server failed
A normal TLS server (Python `ssl`, OpenSSL, rustls) **waits for a ClientHello on the
connection it will answer**. In this protocol the server's connection (39650) **never
receives a ClientHello** — the server must send ServerHello+Certificate+CertificateRequest+
ServerHelloDone **first, unprompted**. So a standard server blocks in `SSL_accept` /
`do_handshake` on the silent socket until the Quest's ~10s timeout, then the Quest RSTs
(`WSAECONNRESET`). That is exactly the `FIRST_BYTES len=0 → 10s → RST` we saw. Our earlier
server also sent ServerHello on the *client* socket (which expects 12 zero bytes), doubling
the confusion.

## What the server must implement (custom TLS 1.2, split sockets)
1. Accept TWO TCP connections from the Quest; correlate them as one session (by peer IP +
  the mDNS session; the Quest opens them back-to-back).
2. **Server socket**: immediately send ServerHello(0x009d)+Certificate(our v1 CN=localhost)+
  CertificateRequest+ServerHelloDone. Then read the client's key exchange from the CLIENT
  socket, derive keys, and send NewSessionTicket+CCS+Finished+ (later) app data.
3. **Client socket**: read ClientHello+Certificate+ClientKeyExchange+CertificateVerify+CCS+
  Finished; send the 12 zero bytes; then read capnp app data.
4. Crypto (cipher 0x009d = TLS_RSA_WITH_AES_256_GCM_SHA384, TLS 1.2, SHA-384 PRF):
  - RSA-decrypt the ClientKeyExchange premaster with our server private key.
  - master_secret = PRF(pre, "master secret", client_random‖server_random)[0:48]
  - key_block = PRF(master, "key expansion", server_random‖client_random)
  - AES-256-GCM keys/IVs (4-byte salt + 8-byte explicit nonce per record).
  - Verify client Finished; send server Finished.
5. Then exchange capnp (doc 04): Quest sends Invite (1112B) first on the client socket;
  server replies on the server socket.

## Certificate template (server)
X.509 v1, CN=localhost, self-signed, serial 1, SHA256WithRSA, RSA-2048, no extensions,
~1-year validity (matches `%LOCALAPPDATA%\Oculus\Airlink\cert.pem`). v1 (not v3) to match
the official exactly. Our current `scratch/cert.pem` is v3+SKID; regenerate as v1.

## Status / next
This doc is the complete wire-level model. The server must be a **custom split-socket TLS
1.2 implementation** (Python prototype with `cryptography` for RSA/PRF/AESGCM, then port to
Rust). Standard TLS libraries cannot do server-speaks-first on a socket with no ClientHello.
## Correction (frame order, from parse_order.py)
The server does NOT send completely unprompted: the exact order is
1. frame 129: Quest -> socket B (39662): ClientHello (118B, 0x16 03 01 00 71).
2. frame 130: PC -> socket A (39650): ServerHello+Certificate+CertificateRequest+
   ServerHelloDone (821B, 0x16 03 03 00 39 02...). Triggered by the ClientHello on B.
3. frame 132: Quest -> socket B: Certificate+ClientKeyExchange+CertificateVerify (1298B).
4. frame 134: PC -> socket A: NewSessionTicket+CCS+Finished (930B, 0x16 03 03 03 6a 04...).
5. frame 138+: capnp app data (Quest->B 1141B = 1136 record; PC->A 269B; ...).
The "12 zero bytes" on socket B are actually TWELVE separate 1-byte 0x00 packets
(keepalive / retransmit-storm probes) the PC sends on BOTH sockets throughout
(frames 392, 564, 571, 415, 253, ...). So: read ClientHello on B -> send server flight
on A -> read client key exchange on B -> send CCS+Finished on A -> app data. The server
must accept BOTH sockets and correlate them; ignore/handle the 1-byte 0x00 keepalives.

## Implementation status (scratch/split_server.py, gitignored)
Full custom split-socket TLS 1.2 server implemented in Python (cryptography primitives):
- mDNS responder (advertises Unlink, ephemeral port).
- Accept TWO sockets per Quest IP; the one whose first byte is 0x16 = client socket B,
  the silent one = server socket A.
- Read ClientHello on B; send ServerHello(0x009d)+Certificate(CN=localhost)+CertificateRequest
  +ServerHelloDone on A.
- Read client Certificate/ClientKeyExchange/CertificateVerify/CCS/Finished on B; RSA-decrypt
  the premaster; derive master_secret + key_block (SHA-384 PRF); verify client Finished.
- Send NewSessionTicket+CCS+Finished on A; then relay capnp app data (decrypt B -> encrypt A).
- Smoke test PASSED for the socket/flight layer: server sent the 791B flight on A after
  reading the ClientHello on B. The handshake crypto (Finished/GCM) is implemented but not
  yet validated against the Quest.
Bugs fixed during build: ClientHello must be hashed as-is (already has hs header);
NewSessionTicket must be added to the handshake hash before the server Finished.
Production port: Rust (custom TLS; rustls can't do static-RSA 0x009d or server-first).

## Fix: ServerHello must echo renegotiation_info (0xff01) — instant-reject cause
Diff of our SERVER_FLIGHT vs official (39650) showed our ServerHello sent ext 0x0023+0x0017
but the official sends 0xff01(renegotiation_info,len1,0x00) + 0x0023(session_ticket) +
0x0017(extended_master_secret). The Quest ClientHello carries renegotiation_info/SCSV, so
RFC 5746 requires the server to echo renegotiation_info; BoringSSL aborts instantly
(no alert) when it is missing. Fixed build_server_flight to match the official exactly
(cipher 009d, ext 0xff01+0x0023+0x0017) and CertificateRequest to types {1,2,0x40} + the
official 23-entry sigalgs. Added full ClientHello hex + parsed fields + TLS alert logging.

## Fix: Certificate message used 4-byte/2-byte lengths (decode_error 0x0232)
The Certificate handshake message must use 3-byte (uint24) lengths: certificate_list(3) +
per-certificate(3). Code used struct.pack(">I") (4 bytes) + ">H" (2 bytes) -> every field
misaligned -> BoringSSL fatal decode_error (alert 02 32). Fixed to (len+3).to_bytes(3) +
len.to_bytes(3) + cert_der. Unit test: a real OpenSSL MemoryBIO CLIENT now parses our flight
OK (STRUCT OK + "CLIENT PARSED OUR FLIGHT OK"). Also guard: on TLS Alert, return cleanly
(instead of KeyError/TypeError from key=None).

## Fix: stateful record reader (coalesced client flight) + 10s timeout
After CLIENT_CERT the read timed out because read_rec read a 4096B chunk, parsed ONE record,
and DISCARDED the rest (rest). BoringSSL coalesces Certificate+ClientKeyExchange+
CertificateVerify+CCS+Finished into one TCP segment, so those bytes were lost and the next
recv() blocked (also the socket still had the 3s peek timeout). Fixed: read_rec now persists
leftover bytes on sock._rbuf across calls; set B timeout to 10s before reading the client
flight. Client flight is on socket B (39662) per the capture.

## LOCAL END-TO-END TEST PASSES (scratch/split_server.py + scratch/split_client_test.py)
A faithful local split-TLS client (MemoryBIO ClientHello -> strip record header -> handshake
msg; RSA-encrypt premaster with server pubkey; Certificate/ClientKeyExchange/CertificateVerify
coalesced; AES-256-GCM Finished + app data) runs the FULL handshake against split_server.py:
  CLIENT_HELLO ver=0303 ciphers=009d00ff
  SERVER_FLIGHT sent A (839B)
  CLIENT_CERT/CLIENT_KEY_EXCHANGE(premaster 48)/CLIENT_CERT_VERIFY parsed (coalesced-safe)
  CLIENT_FINISHED match=True   (SHA-384 PRF + handshake hash + GCM correct)
  SERVER_FINISHED sent A -> client verifies match=True
  APP_FROM_QUEST len=21 hex=0000000044554d4d592d494e564954452d31313336  (decrypted)
Bugs fixed during local testing: socket buffer must be a wrapper class (SockReader), not
monkey-patched sock._rbuf; read coalesced handshake messages within/across records; GCM AAD
record type must be the actual content type (23 for app data); Certificate uint24 lengths;
ServerHello must echo renegotiation_info(0xff01). Capnp Invite framing (next): 4-byte seg
count-1, 4-byte seg len, segment; fields incl publicKey/fingerprint/confirmationCode.

## SOLVED: PRF label is "client finished" / "server finished" (not "finished")
The Quest's BoringSSL uses the TLS 1.2 PRF label "client finished" for the client Finished
and "server finished" for the server Finished (NOT the standard "finished"). Brute-forcing
the frozen .bin set proved: prf(EMS_master, "client finished", SHA384(ch+flight+hsbuf), 12)
== the Quest's cf_hex exactly (097d05aa...). Fixed scratch/split_server.py labels.
This was the sole remaining blocker: master (AES-GCM), transcript (CV verifies), and flight
all matched; only the Finished label differed. With this, CLIENT_FINISHED match=True and the
server sends SERVER_FINISHED -> the Quest sends the capnp Invite (APP_FROM_QUEST).
