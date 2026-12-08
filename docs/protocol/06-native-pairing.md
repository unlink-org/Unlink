# Unlink — Protocol 06: Native pairing (Quest `xrspd` + PC client) — Step 3

Targets (all local, gitignored, in `_local/`):
- `libxrspdhelper.so` — 5,090,400 bytes, ARM64, from `/system_ext/lib64/`. The real
  Air Link daemon logic (statically links BoringSSL). Analyzed with capstone +
  ELF symbol table (Ghidra/Rizin failed on this ELF — see Tooling).
- `libossdk.oculus.so` — 850,424 bytes, Binder IPC client (`OSSDK::XrspBroker`).
- `libpclinkservicejni.so` — 61,296 bytes, JNI shim (dlopens `libossdk.oculus.so`).
- PC: `<Meta installation>\Support\oculus-platform-runtime\oculus-platform-runtime.exe`
  (OpenSSL, `cert.pem`, X509) and `...\oculus-runtime\server-plugins\RemoteHeadset*.dll`
  (the per-serial Air Link plugins; `RemoteHeadset_v55.dll` ↔ `cert_v55.pem`).
- PC server cert: `%LOCALAPPDATA%\Oculus\Airlink\cert.pem` (+ `cert_v55.pem`).

## ★ Central correction: the Quest does NOT pin the server cert at TLS

The prior root cause ("Quest pins Meta's server cert via FbPinningTrustManager and
rejects ours") is **wrong**. Direct decompilation of the TLS setup in
`libxrspdhelper.so`:

- `XrspSocketClientTransportSecureCreate(host, port, cert, key, token)` →
  `sub_1f0754` builds the SSL_CTX:
  - `XrspSslContextCreate`
  - min/max proto = `0x303` (**TLS 1.2 only**)
  - cipher list = `"AES256-GCM-SHA384"` (so ClientHello offers only `0x009d`)
  - `XrspSslContextSetCertificate(cert)` + `SetPrivateKey(key)` + `CheckPrivateKey`
  - `XrspSslContextSetVerifyCallback(ctx, 0x1f1934)` = `SSL_CTX_set_verify(ctx,
    SSL_VERIFY_PEER=1, cb=0x1f1934)`
- **The verify callback at `0x1f1934` is:**
  ```
  mov  w1, w0                 ; preverify_ok
  ...  XrspLogInfo("XrspSocketTransport cert preverify_ok: %d")
  mov  w0, #1                 ; return 1  -> ACCEPT
  ret
  ```
  It **always returns 1**. The Quest accepts **any** server certificate at the TLS
  layer — no chain build, no hostname check, no pin. (This matches the capture: the
  official PC presents a per-install self-signed `CN=localhost` cert that rotates;
  a rotating cert cannot be pinned, and indeed is not.)

Therefore our self-signed server cert is **accepted at TLS**. A TLS-layer cert
rejection is NOT why the live handshake stalled. The real blocker is elsewhere
(post-handshake capnp, or our server's TLS flight) — see "What this means".

## Fingerprint scheme (post-handshake, not TLS)
- `xrsp::PairingCodes::X509_to_Fingerprint(x509)` = `EVP_get_digestbyname("SHA256")`
  + `X509_digest(cert, sha256)` → 32-byte SHA-256 over the cert DER. Returned as a
  string. (Same as Java `AirlinkCertificateManager.computeCertFingerprint`.)
- `TransportBasedChannel::getPeerCertFingerprint` / `XrspSocketGetPeerCertFingerprint`
  expose the peer (server) cert fingerprint.
- The comparison is **post-handshake** at the capnp layer. Log strings:
  `clientFingerprint.size() == serverFingerprint.size()`,
  `Certificate fingerprints do not match` / `... returning`,
  `Failed to get cert fingerprint, exiting`,
  telemetry `oculus_xrs_xrspd_received_cert_fingerprint`.
- On first pair the stored "paired fingerprint" is empty
  (`Binder getPairedCertFingerprint` → `airlink_paired_pc_fingerprint` pref, unset),
  so the compare is **TOFU**: accept + record. Only a *later* connect with a stored,
  differing fingerprint yields "Certificate fingerprints do not match".

## Pairing protocol (capnp over the TLS channel)
State machine (symbols): `XrspInviteTransaction{InviteSent,InviteOkSent,InviteAckSent,
CodeGenerationSent,CodeGenerationAckSent,PairingSent,Connected,Disconnected}State`.
Messages (`arvr::xrsp::proto::handshake`): `Invite`, `InviteOk`, `InviteAck`,
`CodeGeneration`, `CodeGenerationAck`, `Pairing`, `PairingAck`, `Bye`, `InviteError`.
- `PairingCodes`: `generateRandomPairingValue`, `generateConfirmationCode`,
  `validateHash`, `generateStreamingSecret`, `sha256/sha512`, `generateKeyCertPair`,
  `PEM_to_X509`, `X509_to_PEM`, `X509_to_Fingerprint`.
- The PC side (`RemoteHeadset.dll`, `Pairing.cpp`) confirms the same flow and adds:
  "No random pairing value found in invite, skipping code generation",
  "Invalid pairing value received from client", "Valid pairing value received",
  `Confirmation Code: %s`, `pairing_invalid_cert`, `ERROR_PAIRING_INVALID`,
  `GetAirLinkPairingPcCertAndKey`, `RemoteHeadset/AirLinkPairing/{CertPath,CertKey,Devices/}`.
- So: TLS(accept-any) → capnp Invite (carries a random pairing value) → InviteOk →
  InviteAck → CodeGeneration (confirmation code, shown on HMD) → CodeGenerationAck →
  Pairing → PairingAck → Connected. Cert fingerprints are exchanged/compared in this
  layer, TOFU on first pair.

## PC-side server certificate (exact template the Quest accepts)
`%LOCALAPPDATA%\Oculus\Airlink\cert.pem` (and `cert_v55.pem`):
- X.509 **v1** (no extensions, **no SAN**), serial **1**, `subject=CN=localhost`,
  `issuer=CN=localhost` (self-signed), **SHA256WithRSA**, **RSA 2048**, validity
  exactly **1 year** (notBefore = generation time). Regenerated per install/launch
  (the on-disk copy is dated at each app start; the capture's differed).
- Our Unlink server must present a cert of this shape: **v1, CN=localhost,
  self-signed, serial 1, SHA256WithRSA, RSA-2048, no extensions, ~1-year validity.**
  (A v3 cert with SAN/basicConstraints/keyUsage is structurally different; even
  though TLS accepts any cert, matching the template is the safe choice and may
  matter to the PC-side/plugin when we later interop with the official PC.)

## PC-side components (for reference / later interop)
- `oculus-platform-runtime.exe`: OpenSSL, `cert.pem`, X509 (53×), `/auth/get_pc_fingerprint`
  (cloud), path `\Windows\System32\OpenSSL/cert.pem`.
- `OVRServer_x64.exe`: coordinates pairing via per-serial plugin
  (`SetAirLinkPcPairingResult`, `NotifyAirLinkPairing{Start,Stop,Result}`,
  "could not find plugin for serial").
- `RemoteHeadset.dll` / `RemoteHeadsetDisco.dll` / `RemoteHeadset_v55.dll`: the Air Link
  connection + pairing + capnp (DISCO = discovery; GK kill-switch gates; `skipAirlinkPairing`
  registry + `skipPairingConfirmationGk`).

## What this means / next step
The handshake stall is **not** cert pinning. Two candidates remain, and only a fresh
**logcat + capture** can disambiguate:
1. Our server's TLS flight is malformed for BoringSSL (e.g. CertificateRequest
   encoding, missing full flight, or the server waiting) → Quest logs
   `failed to finish TLS handshake result:%d ssl_err:%d`.
2. TLS actually completes and the **capnp/fingerprint** exchange fails (e.g. our
   server sends nothing / wrong pairing value) → Quest logs
   `Certificate fingerprints do not match` or a codeGeneration/pairing error, then closes.
Requested from operator (adb; this agent has none): a `logcat` during one failed
pair attempt, filtered for `xrsp|Xrsp|XRS|ossdk|pairing|cert`, plus a fresh
`unlink_live_NN.pcapng`.

## Implementation note (Rust plan)
- The Quest client offers **only** `0x009d` = `TLS_RSA_WITH_AES_256_GCM_SHA384`
  (static-RSA key exchange, TLS 1.2). **`rustls` cannot do static-RSA suites** — the
  Unlink server must use **BoringSSL or OpenSSL** (or a custom stack) to negotiate
  `0x009d`, present the v1 `CN=localhost` cert, and send a `CertificateRequest`.
  This overrides the earlier "tokio + rustls" assumption for the TLS terminator;
  tokio can still drive the async socket/capnp framing.

## Tooling notes (so this isn't rediscovered)
- **REA/Ghidra on Windows accepts PE/MZ only — NOT ELF ARM64** (`target_format_unsupported`).
  Confirmed the documented pitfall.
- **Ghidra 12.1 `analyzeHeadless`**: no Python (needs PyGhidra) → use a `.java`
  post-script; but the Java script failed to load ("Failed to get OSGi bundle",
  ClassNotFoundException) on this host (JDK 24). Not pursued further.
- **`rizin`/`rz-bin` fail on this `.so`**: "There is no program header" → cannot
  disassemble (the ELF has section headers but no program headers). `rz-bin -z/-s`
  are also very slow (5 MB static BoringSSL).
- **Working path: capstone (pip `capstone` 5.0.7) + a hand-rolled ELF section/symbol
  parser** (`_local/disasm*.py`). vaddr==file-offset here (image base 0). Annotate
  `bl/b` immediates against the symbol table. Fast and reliable.
## Step 3 update: server TLS is provably CORRECT; Quest Finished-hash mismatch
The split-socket server (scratch/split_server.py) is validated: decrypting the client's
RSA premaster with the server private key and recomputing the master + Finished reproduces
the server's `expected` verify_data EXACTLY, for BOTH the OpenSSL MemoryBIO client and the
real Quest (3 independent confirmations). GCM decrypt of the client Finished succeeds
(master/key correct). So the server's flight + key derivation are correct.
- ServerHello now matches official: cipher 009d, ext 0xff01(reneg,0x00)+0x0023(session_ticket);
  non-EMS (0x0017 omitted) -> master = PRF(pre,"master secret",client_random+server_random).
- Flight sent as SEPARATE records (SH, Cert, CertReq, SHD) like the official.
- The Quest's Finished verify_data differs from the server's expected -> BoringSSL computes a
  different handshake hash. Need the xrspd `failed to finish TLS handshake result:%d ssl_err:%d`
  line from a fresh logcat to see the exact BoringSSL error. (OpenSSL test harness also
  mismatches due to a harness byte-feeding bug, not the server.)
