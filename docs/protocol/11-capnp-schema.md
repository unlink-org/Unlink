# Unlink — Protocol 11: Cap'n Proto schema, framing & pairing-value math

Scope: the `arvr.xrsp.proto.handshake` capnp messages exchanged over the split-socket
TLS channel (docs 04/08), the capnp wire framing, and the confirmation-code /
streaming-secret derivation. Companion to 06 (native pairing) and 08 (split TLS).

Evidence sources (all local / gitignored):
- Quest `libxrspdhelper.so` (ARM64) — ELF symbol table + capstone disassembly. This is
  the authoritative source for the **math** and the **Invite** layout.
- PC `RemoteHeadset.dll` / `RemoteHeadsetDisco.dll` / `RemoteHeadset_v55.dll` (x86-64 PE)
  — RTTI, log strings, `Pairing.cpp` symbols. Authoritative for the **state machine** and
  the PC-built messages.
- `official_airlink_pairing_code_01.pcapng` — TLS record lengths (plaintext is encrypted;
  only lengths are recoverable).

Confidence legend: **[V]** verified from disassembly/symbols/wire; **[I]** inferred from
RTTI + log strings + message sizes + capnp conventions (field ordinals not yet
disassembled); **[?]** unknown / needs more work.

---

## 1. Message catalog & the capnp package

All handshake messages live in capnp package `arvr.xrsp.proto.handshake`. The C++ types
(`Invite::Reader/Builder`, `InviteOk`, `InviteAck`, `CodeGeneration`, `CodeGenerationAck`,
`Pairing`, `PairingAck`, `InviteError`, `Bye`) appear verbatim in the ELF dynsym and in the
PE RTTI (`.?AV...Reader@Invite@handshake@proto@xrsp@arvr@@`). **[V]**

There is also a `SessionType` enum in `capnp.schemas` (`SessionType_f1edd75aaf921a15`,
64-bit type id `0xf1edd75aaf921a15`) used by `Invite.sessionType`. **[V]**

> Note: the handshake capnp **reflection blob is NOT compiled into either binary** — there
> are no `_capnpPrivate::schema` symbols for the handshake structs (only `oafInterface` and
> `capnp.StreamResult` retain them), and no field-name strings (`sessionId`, `pairingValue`,
> …) exist in `.rodata`. The generated accessors are fully inlined with hard-coded offsets.
> Therefore exact field **ordinals/types** must be read from the inlined accessor code
> (method in §6); what is directly recoverable is each struct's **data/pointer word size**
> (the `initStruct(StructSize)` immediate) and the offsets touched by the build/parse code.

---

## 2. State machine (who sends what, in order) **[V]**

States (vtable symbols `XrspInviteTransaction*State`):
`InviteSent → InviteOkSent → InviteAckSent → CodeGenerationSent → CodeGenerationAckSent →
PairingSent → Connected` (plus `Disconnected`, `…StateWithHandler`).

The PC-side `std::function` handler signatures (PE RTTI, `ActiveSessionCallbacks`) pin the
transition table exactly — each handler **reads** one message and **builds** the next:

| State (on entry)        | Inbound message read | Outbound message(s) built |
|-------------------------|----------------------|---------------------------|
| `InviteSent`            | `Invite` (Reader)    | `InviteOk` (Builder) + `InviteError` |
| `InviteOkSent`          | `InviteAck` (Reader) | `CodeGeneration` (Builder) + `InviteError` |
| `InviteAckSent`         | `CodeGenerationAck` (Reader) | `Pairing` (Builder) + `InviteError` |
| `CodeGenerationAckSent` | (ack)                | → `Connected` |
| `PairingSent`           | `PairingAck` (Reader)| → `Connected` (`announceSessionEstablished(PairingAck)`) |

The Quest is the **client** and speaks first. Mapping the 8 captured app-data records to the
state machine (Quest = client, PC = server):

| # | Dir | Plaintext len | Message (built by) |
|---|-----|---------------|--------------------|
| 1 | Q→PC | **1112** | `Invite` (Quest) |
| 2 | PC→Q | **240**  | `InviteOk` (PC) |
| 3 | Q→PC | **144**  | `InviteAck` (Quest) |
| 4 | PC→Q | **120**  | `CodeGeneration` (PC) — carries the confirmation code |
| 5 | Q→PC | **48**   | `CodeGenerationAck` (Quest) |
| 6 | PC→Q | **48**   | `Pairing` (PC) |
| 7 | Q→PC | **48**   | `PairingAck` (Quest) |
| 8 | PC→Q | **40**   | first post-pairing / session-established message |

(`InviteError` and `Bye` are alternate/error messages built with the same structs; `Bye`
carries a termination reason, `InviteError` a message string.) **[V for sizes/order, I for the
exact field that is the "confirmation code" vs "ack".]**

---

## 3. Cap'n Proto wire framing **[V]**

Standard capnp serialization, **single segment** for every observed message:

```
uint32 LE  segmentCountMinusOne   (= 0 for single segment)
uint32 LE  segment0LengthInWords
uint8[segment0LengthInWords * 8]  segment0   (zero-padded to 8-byte boundary)
```

The 8-byte header + an 8-aligned segment explains every captured plaintext length exactly:

| Plaintext | = 8 (header) + words*8 | segment words |
|-----------|------------------------|---------------|
| 1112 | 8 + 138*8 | 138 |
| 240  | 8 + 29*8  | 29  |
| 144  | 8 + 17*8  | 17  |
| 120  | 8 + 14*8  | 14  |
| 48   | 8 + 5*8   | 5   |
| 40   | 8 + 4*8   | 4   |

All divide cleanly as `8 + N*8`, which is the single-segment signature (a multi-segment
message would insert extra 4-byte length words and break the pattern). A capnp message is
read with `capnp::readMessageCopy(InputStream&, MessageBuilder&, …)` (symbol present) and the
segment is the root struct's segment. Pointers/offsets inside the segment are relative to the
end of each pointer word, 8-byte aligned — standard capnp. **[V]**

> The 138-word `Invite` segment is large because the root struct (7 data + 13 pointer words =
> 20 words) plus its pointed-to children (nested session/benchmark/HMD-desc structs, the
> 64-byte pairing value, cert/fingerprint text) fill the rest.

---

## 4. Struct sizes & the Invite layout

### 4.1 Struct word sizes (from `capnp::_::PointerBuilder::initStruct(StructSize)`) **[V]**
`StructSize` is a 32-bit immediate `(pointerCount << 16) | dataWordSize`.

| Message (builder) | data words | ptr words | source |
|-------------------|-----------|-----------|--------|
| `Invite` | **7** | **13** | `sendInvite`/`decodeInvite` `initStruct(0x000d0007)` |
| `InviteAck` | **2** | **2** | Live capture: 144-byte framed message; ptr0 is a 64-byte byte list, ptr1 is a 5-element UInt16 list |
| `CodeGenerationAck` / `PairingAck` / `Bye` | **2** | 0 | `initStruct(0x00000002)` in the ack/bye builders |
| `InviteError` | 4 | 0 | `initStruct(0x00000004)` in `handleInboundMessage` |
| (nested) session/benchmark | 15 | 0 | `initStruct(0x0000000f)` in `handleInviteMessage` |
| `InviteOk` | ≤ 29 total words | — | PC-built; bounded by 29-word segment **[I]** |
| `CodeGeneration` | ≤ 14 total words | — | PC-built; bounded by 14-word segment **[I]** |
| `Pairing` | ≤ 5 total words | — | PC-built; bounded by 5-word segment **[I]** |

(The PC-built `InviteOk`/`CodeGeneration`/`Pairing` are compiled into `RemoteHeadset.dll`;
their `initStruct` sites are inlined x86-64 and were not extracted here — see §6 for the
method. Their root structs must fit the segment word counts above.)

### 4.2 `Invite` field offsets (Quest → PC) **[V for the two below, I for the rest]**
From `XrspSession::sendInvite` (0x1e62bc):
- `initStruct(0x000d0007)` → root = 7 data words (0x00–0x37) + 13 pointers.
- `XrspSessionTypeToCapnp(sessionType)` result `strh [data+0x00]` →
  **`sessionType` : enum(u16) at data word 0, byte 0** (field ordinal 0).
- `sessionId` (uint64, the session object's `[+0x18]`) `str [data+0x30]` →
  **`sessionId` : uint64 at data word 6 (offset 0x30)**.
- A `bool` flag is read from the session object (`ldarb [session+0x805]`) and a nested list
  is populated (pointer section) — the per-session/benchmark payload.

The remaining `Invite` pointers contain metadata, nested session/benchmark/HMD descriptions, and
   numeric lists. The decoded Invite has no 64-byte byte list. `clientValue` is carried later in
   `InviteAck` (see ?25); the TLS Certificate message supplies the certificate for its fingerprint.

---

## 5. PairingCodes — confirmation-code & secret math **[V]**

Class `xrsp::PairingCodes` (vtable order = virtual slot order):
`sha256(vector)`, `sha256(string)`, `sha512`, `generateRandomPairingValue`,
`validateHash`, `generateConfirmationCode`, `generateStreamingSecret`, `generateKeyCertPair`,
`PEM_to_EVP_PKEY`, `EVP_PKEY_to_PEM`, `PEM_to_X509`, `X509_to_PEM`, `X509_to_Fingerprint`.
Virtual dispatch is via vtable slots `+0x10` = `sha256(vector)`, `+0x20` = `sha512`.

All multi-byte integers are little-endian; `SHA_INPUT_LENGTH = 64` (asserts
`"clientValue.size() == SHA_INPUT_LENGTH"`, `"serverValue.size() == SHA_INPUT_LENGTH"`).

### 5.1 Primitives
- `generateRandomPairingValue(out)` → `out = RAND_bytes(64)` (64 random bytes). **[V]**
- `sha256(in) -> 32B` : `SHA256(in)` (OpenSSL `SHA256_Init/Update/Final`). **[V]**
- `sha512(in) -> 64B` : `SHA512(in)`. **[V]**
- `X509_to_Fingerprint(x509) -> string(32)` :
  `EVP_get_digestbyname("sha256")` + `X509_digest(x509, sha256, buf)` → the **raw 32-byte
  SHA-256 of the certificate DER** (stored as a 32-byte binary string, **not** hex). **[V]**

### 5.2 `validateHash(expected, value) -> int`
Computes `sha256(value)` and compares to `expected` **in constant time**.
Returns **0 iff `sha256(value) == expected`**, else `0x1f` (31). **[V]**

### 5.3 `generateConfirmationCode(clientValue, serverValue, clientFingerprint, serverFingerprint, out)`
Preconditions: `clientValue` and `serverValue` are each **64 bytes** (else throws). **[V]**

```
x = clientValue XOR serverValue            // 64 bytes, byte-wise
S = clientFingerprint || serverFingerprint || x     // string concat (c then d, then x)
h = SHA256(S)                              // 32 bytes
n = uint32_LE(h[0..3])                     // first 4 bytes of the digest, little-endian
code = n mod 1_000_000                      // magic: 0x431bde83 / >>50 ; 0x000f4240 = 1e6
out = decimal_string(code)                  // the confirmation code shown to the user
```
The constant division is `n % 1000000` via `umull(n,0x431bde83)>>50` then `msub`. The two
string args are the **cert fingerprints** (`clientFingerprint`/`serverFingerprint`, each the
32-byte value from §5.1); order is `(client, server)` matching the value order. **[V for the
math; I for the exact string order]**

So **the confirmation code is deterministic from both 64-byte pairing values and both cert
fingerprints** — both peers compute the same 6-digit code, which is why it can be compared
out-of-band.

### 5.4 `generateStreamingSecret(clientValue, serverValue, out)`
Preconditions: both values 64 bytes. **[V]**
```
x = clientValue XOR serverValue            // 64 bytes
out = SHA512(x)                            // 64-byte streaming secret
```
(Virtual slot `+0x20` = `sha512`.) This secret seeds the post-pairing encrypted topics. **[V]**

### 5.5 `generateKeyCertPair()` **[V, summary]**
`RAND` → RSA-2048 (`RSA_generate_key_ex`) → self-signed X.509 v1, `CN=localhost`, serial 1,
SHA256WithRSA, ~1-year validity (matches doc 06/08 cert template). PEM<->X509/PKey helpers
use OpenSSL `PEM_*`/`BIO_s_mem`.

---

## 6. How to fully recover the remaining field ordinals/types

The reflection blob is absent, so the only ground truth is the inlined capnp accessor code.
Method (already used for `Invite`):
1. For a **PC-built** message (`InviteOk`, `CodeGeneration`, `Pairing`), open
   `RemoteHeadset.dll` in a disassembler, find the builder (`configureInviteOkAfterScalabilityInit`,
   the `CodeGeneration`/`Pairing` builders) and read the `initStruct` immediate
   `(ptr<<16)|data`, then each `setXxx` writes `str`/`mov` to `[data + off]` (data fields) or
   allocates + stores a pointer at `[ptr + idx*8]` (pointer fields). The capnp **field ordinal**
   = `offset/… ` per capnp's data/pointer packing (data fields packed by size; pointer fields
   indexed by ordinal among pointer fields).
2. For **Quest-built** messages, the same on `libxrspdhelper.so` (the `initStruct` sites are
   listed in §4.1; e.g. `InviteAck`/`CodeGenerationAck`/`PairingAck` = data 2 / ptr 0, so they
   are pure-scalar — sessionId `u64` + a `bool`/enum).
3. Cross-check field meaning against log strings: `"Requested session id is %llu"`,
   `"Secure pairing not reported in Ack"`, `"Confirmation Code: %s"`,
   `"Certificate fingerprints do not match"`, `"Invalid pairing value received from client"`,
   `"No random pairing value found in invite, skipping code generation"`.

A `capnp` reflection dump is impossible from these binaries; if a `.capnp` source is ever
needed, it must be reconstructed from the accessor offsets above.

---

## 7. Post-pairing launch / streaming setup (high level) **[I]**

After `PairingAck` → `Connected`:
- `announceSessionEstablished(PairingAck)` fires; the 64-byte **streaming secret**
  (§5.4) is installed (`"Failed to set ee2ee secret!"` on error).
- The PC logs `basicSessionGotCodeGenerationAck` / `onPairingAck`; `disco.pairing_state`
  reaches `TerminalState` (the `RemoteHeadsetDisco.dll` "highwind/dap" pairing SM:
  `Construction → ExchangingCert → Confirmation → AwaitingUser → PairingAck/TerminalState`).
- Topic creation begins (`TopicCreateReq`/`Ack`, `disco.types.channel`), then the
  `video.capnp` `EncodedSlice` stream (`EncodedSlice.FovPort`, `frame.renderPose`,
  `slice.metrics`) flows over the channel. The 8th captured message (40 B) is the first such
  post-pairing control message.
- The HMD/streaming config negotiated in `InviteOk` (codec HEVC/AVC, `numSlices`,
  `refreshRate`, `Session.Benchmark`) drives the encoder (`"Starting streaming session using
  HEVC, numSlices=%u, refreshRate=%u"`).

---

## 8. Implementation checklist for Unlink (server side)

1. Read the Quest `Invite` (1112 B, single-segment capnp): parse root (7 data/13 ptr),
   `sessionType`@word0 and `sessionId`@word6. Read the client certificate from the TLS Certificate
   message and compute its SHA-256 fingerprint.
2. Generate our **serverValue** = 64 random bytes; build `InviteOk` (240 B framed) with the
   session ID, SHA-256 commitment to the server pairing value, and captured streaming configuration.
3. Read `InviteAck` (144 B framed): root data2/ptr2; ptr0 is the 64-byte **clientValue**. Compute
   `generateConfirmationCode(clientValue, serverValue, clientFp, serverFp)` for the PC display;
   send `CodeGeneration` carrying the same `serverValue`.
4. On `CodeGenerationAck` ? build `Pairing`; on `PairingAck` ? `Connected`, install
   `generateStreamingSecret(clientValue, serverValue)` = `SHA512(clientValue XOR serverValue)`.
5. Cert template: X.509 v1, `CN=localhost`, self-signed, serial 1, SHA256WithRSA, RSA-2048,
   ~1 yr (docs 06/08). Fingerprints are raw 32-byte SHA-256(DER), compared TOFU on first pair.

---

## 9. Tooling notes (so this isn't rediscovered)
- `libxrspdhelper.so` has **no program headers** → rizin/Ghidra/REA ELF loaders fail; use a
  hand-rolled section/symbol parser + capstone (scripts `_local/dis_pc.py`, `_local/dis2.py`,
  `_local/findstructs.py`, `_local/pc_syms.py`). vaddr == file offset here.
- The handshake capnp **schema/reflection is not embedded** (no field-name strings, no
  `_capnpPrivate::schema` for handshake) — only `oafInterface`/`StreamResult` keep theirs.
- `RemoteHeadset.dll` is x86-64 PE; capnp `initStruct` is inlined (a `mov esi,imm32` scan did
  not surface the handshake sites cleanly) — recover via the builder functions in §6.
- pcapng app-data is TLS-encrypted; only record lengths (minus 24 for AES-GCM) are usable —
  they uniquely fix the single-segment framing (§3).
## 10. Phase B — CONFIRMED layouts (live Invite + Quest disassembly, 2026-11-25)
The split-TLS handshake completes (CLIENT_FINISHED match=True) and the Quest sends a live
1112-byte `Invite`. The following are now **[V]** from the Quest `libxrspdhelper.so`.

### 10.1 XrspBuiltinMessageType enum (from `XrspBuiltinMessageTypeToStr` jump table @0xf6fd0)
| val | name | direction (Quest=client) |
|----|------|--------------------------|
| 0 | PAIRING_ACK | Q->PC (last) |
| 1 | INVITE | Q->PC (first) |
| 2 | OK (InviteOk) | PC->Q |
| 3 | ACK (InviteAck) | Q->PC |
| 4 | ERROR (InviteError) | either |
| 5 | BYE | either |
| 7 | PAIRING | PC->Q |
| 9 | CODE_GENERATION | PC->Q |
| 10 | CODE_GENERATION_ACK | Q->PC |
| 11 | PROCESS_RECOVERED | either |

Flow: INVITE(1) -> OK(2) -> ACK(3) -> CODE_GENERATION(9) -> CODE_GENERATION_ACK(10)
-> PAIRING(7) -> PAIRING_ACK(0) -> Connected.

### 10.2 Wire framing (16-byte prefix) — [V]
`[outer transport 8B][capnp-wrapper 8B][capnp single-segment]`
- **outer 8B** (transport `net::MultipleMsgHdr`): Quest sent `10 01 15 01 00 00 00 00`
  = version 0x0110, 0x0115, seq=0. Mirror it; seq in the last u32 (start 0, increment).
- **capnp-wrapper 8B**: `word0 = (payloadLen<<12) | 0xc80 | type(low nibble)`, `word1 = 1`.
  `payloadLen` = bytes from the wrapper start = `8 + len(capnp)`. The message **type is the
  low nibble of word0** (matches `handleInboundMessage`'s `ldr w8,[msg]; and w8,#0xf`).
  For the Invite: word0=0x00450c81 -> len 0x450=1104, type nibble 1 (INVITE). [V]
- capnp stream begins at offset 8 (the `XrspBuiltinMessageSchemaInputStream` ctor reads
  `word0>>12 & 0xffffc` as length and requires `word1==1`). [V]

### 10.3 Struct sizes (from inlined `initStruct(StructSize)` sites) — [V]
- `Invite`        : data 7 / ptr 13  (`initStruct(0x000d0007)` @0x1e63fc). sessionType@data0(u16),
  sessionId@data word6 (byte 48, u64). [V, matches live parse]
- `InviteOk` (OK) : data 2 / ptr 2    (`initStruct(0x00020002)` @0x1e8248).
  data word0 = sessionType(u16), data word1 (byte 8) = sessionId(u64). ptr0/ptr1 set by the
  registered handler = serverValue (Data 64B) + serverFingerprint (Data 32B). [V for size+data;
  I for which ptr is which]
- `InviteAck`: data 2 / ptr 2; captured ptr0 is the 64-byte clientValue and ptr1 is a 5-element UInt16 list.
- `CodeGenerationAck`/`PairingAck`/`Bye`: data 2 / ptr 0 (`initStruct(0x2)`). [V]
- `InviteError` : data 4 / ptr 0 (`initStruct(0x4)`). [V]
- `CodeGeneration` / `Pairing` : PC-built; Quest reads them. Built here as data2/ptr1 (code Text)
  and data2/ptr0 respectively. [I — verify on live run]

### 10.4 Confirmation code — [V math, I on Quest-side validation]
`code = uint32_LE(SHA256(clientFp || serverFp || (clientValue XOR serverValue))[0:4]) % 1_000_000`.
The Quest computes and displays its code through `getPairingCode`. The live Quest `InviteAck`
contains `clientValue` as root ptr0, a byte list of length 64. The client certificate comes from the
TLS Certificate message, so both certificate fingerprints and both pairing values are available to
compute the matching six-digit PC display code. `CodeGeneration` carries the 64-byte serverValue.

### 10.5 Tooling
- `scratch/mycapnp.py`: early single-segment reader/builder used for basic session fields. The live
  pairing handler now uses standard list-pointer tag 1 when extracting byte lists.
- `scratch/split_server.py`: Phase B state machine wired (send_app/frame_msg/build_*).

## 11. InviteOk fix (2026-11-25, live logcat)
Live logcat on the InviteOk rejection showed NO capnp error (only a TLS reset on the other
split socket) -> the Quest silently drops a malformed InviteOk. Root cause: the Quest's
`InviteSentState::handleInboundMessage` reads InviteOk via `getStruct(0x00010004)` on ROOT
PTR0 -- it expects ptr0 to be a nested `Session` struct (data4/ptr1). The first attempt put a
Data list (serverValue) in ptr0, so getStruct returned null and the Quest aborted.
Fix: root = data2/ptr2 { sessionType@0, sessionId@8, ptr0=Session(data4/ptr1){ptr0=serverValue
64B}, ptr1=serverFingerprint 32B }. `capnp.Builder.set_ptr_struct` now drops the sub-builder's
root-ptr word when nesting. Official InviteOk is 240B/29words; ours is ~184B (config/benchmark
fields still minimal). If the Quest still drops it, the remaining gap is the Session data4
config + Benchmark sub-struct (PC-built in RemoteHeadset.dll, not in the workspace).

## 12. Historical InviteOk hypothesis (superseded by §14, 2026-11-26)
An earlier Ghidra interpretation of `serializeInviteOk` (FUN_1802e6f90) and
`configureInviteOkAfterScalabilityInit` (FUN_1802d3170) proposed this sessionType==1 layout:
- root = data2/ptr2. data: sessionType@0(u16), byte2..3=0, byte4 bit0=flag, sessionId@8(u64)
  [sessionType+sessionId set by the caller before serializeInviteOk].
- ptr0 = serverValue (Data, 64B)        [FUN_18028d260 sets a Data from the 64B pairing vector]
- ptr1 = struct(data1/ptr0){ uint = ~flag }  [FUN_180288380 getStruct size 1; value = ~*(intermediate+0x24)]
The decrypted official InviteOk in §14 disproves this interpretation: the official sessionType==1
response is 240 bytes framed with a data15/ptr4 root, includes a 32-byte server certificate
fingerprint and config fields, and has no 64-byte serverValue pointer. The 64-byte serverValue is
in CodeGeneration (§24). Keep this section only as the record of the earlier misread; use §14 and
§24 for implementation.

## 13. ROOT CAUSE of "invalid data" — hand-rolled capnp list-pointer bug (2026-11-26)
The Quest logged `HOST CONNECTION FAILED: invalid data` on our InviteOk. Installed pycapnp 2.2.4
and parsed our hand-built InviteOk -> `KjException` (real capnp rejects it!). Diff vs a
pycapnp-built reference showed ONLY ptr0 (serverValue Data list) differed:
  mine = 0x000000010000080a   (buggy hand-rolled list pointer)
  ref  = 0x0000020200000005   (pycapnp / real capnp)
So the hand-rolled `capnp.Builder` list-pointer encoding was wrong. FIX: build all handshake
messages with **pycapnp** (`scratch/pairing.capnp` schema), which is the same engine the PC uses.
InviteOk/CodeGeneration/Pairing now round-trip with no KjException. `scratch/capnp.py` renamed to
`scratch/mycapnp.py` (was shadowing the real `capnp` package) and is kept only for reading.
Schema field ordinals: InviteOk{ sessionType@0 u16, flags@1 u32, sessionId@2 u64,
serverValue@3 Data, extra@4 struct{value u32} } = data2/ptr2, matching serializeInviteOk.

## 14. BREAKTHROUGH: decrypted official InviteOk + outer-header per-type channel (2026-11-26)
Used the PC Air Link key (DPAPI CertKey @ HKCU\Software\Oculus\RemoteHeadset\AirLinkPairing ->
_local/pc_airlink_key.pem) to decrypt official_airlink_pairing_02.pcapng (memory-safe, _local/decrypt_fresh.py
+ brute2.py). The pairing is DUAL-SOCKET on port 52162: ClientHello 58906->52162, ServerHello 52162->58900.
Master = EMS (SHA384 CH..CKE), key order server+client, IV 4B. Decrypted all PC->Q msgs.
TWO bugs found:
1. Outer header 2nd u16 is a PER-MESSAGE-TYPE channel id (NOT constant 0x0115):
   INVITE(1)=0x115, OK(2)=0x3b, ACK(3)=0x23, PAIRING(7)=0x0b, CODE_GENERATION(9)=0x1d,
   CODE_GEN_ACK(10)/PAIRING_ACK(0)=0x0b. The 4-8 field = per-direction seq (0,1,2,3).
   My server used 0x0115 for all -> Quest silently dropped them. FIXED frame_msg (TYPE_XXXX map).
2. Official InviteOk is data15/ptr4 (240B framed), NOT data2/ptr2. serializeInviteOk's initStruct(0x20002)
   was a NESTED struct. Now build_invite_ok uses the captured official capnp as a template
   (scratch/inviteok_template.bin), patching sessionId (seg word 11). See §33 for the corrected
   interpretation of words 22–25.
   Framed outer+wrapper now byte-identical to official (10013b00...828c0e0001000000).
Official templates saved: _local/official_app0.bin (InviteOk 240), app1 (CodeGen 120), app2 (Pairing 48).

## 15. PAIRING SOLVED + post-pairing keep-alive (2026-11-26)
FULL pairing works end-to-end (Invite->InviteOk->InviteAck->CodeGeneration->CodeGenerationAck->
Pairing->PairingAck->CONNECTED) with the template-based messages + per-type outer channel.
After CONNECTED the Quest sends **type 5 = BYE** (data2/ptr0 {sessionType@0, sessionId@word1}) ~4s
later and closes, because the PC never sent the **8th post-pairing message**. The official 8th
message (capture app3, 40B) is **type 11 = PROCESS_RECOVERED**, data1/ptr0 { sessionId@word0 },
outer XXXX=0x09, seq=3. FIX: on PairingAck, immediately send type 11 (scratch/postpair_template.bin,
sessionId patched) -> keeps the session alive past CONNECTED. Type 5 (BYE) is now handled (logged).
Message type enum: 0=PAIRING_ACK 1=INVITE 2=OK 3=ACK 4=ERROR 5=BYE 6=ECHO 7=PAIRING 9=CODE_GENERATION
10=CODE_GENERATION_ACK 11=PROCESS_RECOVERED 15=RESERVED.

## 16. Post-pairing: type 5 = BYE, topic setup required (2026-11-26)
After CONNECTED the Quest sends **type 5 = BYE** (data2/ptr0 {sessionType@0, sessionId@word1}, no reason)
~2-4s later and closes -> headset shows OculusLinkDisconnectedDialogActivity ("connection lost").
Sending type 11 (PROCESS_RECOVERED, the official 40B msg #8) is necessary but NOT sufficient: the Quest
then waits for the **post-pairing topic/channel setup** and BYEs on timeout. The pairing capture ends at
msg #8; topic creation is a SEPARATE protocol (NOT in the pairing pcap). Relevant Quest symbols:
XrspTopicCreate(XrspParticipant*, XrspTopicDescription), XrspBuiltinTopic::doProcessInboundMessage,
ReliableChannel, ClientChannelFactory, TransportBasedChannel, "Channel %s received transactional message %s",
"No channel found when attempting to write to topic %d". This is the control-channel/session-establishment
phase (prereq for streaming). NEXT: RE XrspTopicCreate / TopicCreateReq capnp layout (PC RemoteHeadset.dll
or Quest libxrspdhelper.so) and send it after type 11 so the Quest stays connected.

## 17. Disconnect root cause: 3rd connection = streaming channel (2026-11-26)
Fresh logcat (xrspd_topic_fresh.logcat) shows: after CONNECTED the Quest goes
STATE_HOST_CONNECTED(4) -> STATE_DISCONNECTED(2) reason REASON_HOST_DISCONNECTED(6), and the
Quest's xrstreaming process opens a NEW TCP connection:
  xrstreaming: trying to create transport with 'tcpclient,<PC>,52161'
  xrstreaming: Created TCP regular connection socket 206 to <PC>:52161
So after pairing the Quest opens a 3rd TCP connection (to the same mDNS port) for the
STREAMING/CONTROL channel (ReliableChannel / XrspBuiltinTopic). Our server pairs only the first
2 sockets (A+B) and ignores the 3rd -> the streaming channel never establishes -> the Quest
disconnects. NEXT PHASE: accept the 3rd connection and speak the ReliableChannel/XrspTopicCreate
protocol (the streaming control channel; prereq to stay connected). Pairing itself is DONE.

## 18. ConnectedState analysis (2026-11-26)
`XrspInviteTransactionConnectedState::handleInboundMessage` (0x1e4ffc) dispatches on type&0xf:
- 0xb (11 PROCESS_RECOVERED) -> calls the registered session-established handler at [session+0xa30]
  (announceSessionEstablished / topic setup). This is where the Quest tries to bring up the
  streaming/control channel; on failure it sends BYE.
- 5 (BYE) -> handleByeMessage; 1 (INVITE) -> handleInviteMessage; else -> base (returns 0x35).
So type 11 IS accepted; the Quest then needs the streaming/control channel (3rd TLS connection +
ReliableChannel + XrspTopicCreate) which the handler at [session+0xa30] sets up. Without it the Quest
BYEs ~2s after CONNECTED (before Launch). NEXT PHASE = streaming/control channel: accept the 3rd
connection, do a 2nd split-TLS handshake seeded by the streaming secret (SHA512(clientValue XOR
serverValue)), then ReliableChannel/XrspTopicCreate. Pairing is DONE.

## 19. Stream control channel is a second XrspBuiltin pairing exchange (2026-11-26)
The port 52161 raw split-socket run and the official launch capture use the same XrspBuiltin message
-types as the TLS pairing channel. Reassembling the official port 51358 streams on TCP sequence
boundaries gives:

| Direction | Sequence | Type | Message |
|---|---:|---:|---|
| Q→P | 0 | 1 | Invite (1,144 bytes total; outer channel 0x011d) |
| P→Q | 0 | 2 | OK (216 bytes total; outer channel 0x0035) |
| Q→P | 1 | 3 | InviteAck (120 bytes) |
| P→Q | 1 | 9 | CodeGeneration (56 bytes; outer channel 0x000d) |
| Q→P | 2 | 10 | CodeGenerationAck (48 bytes) |
| P→Q | 2 | 7 | Pairing (48 bytes; outer channel 0x000b) |
| Q→P | 3 | 0 | PairingAck (48 bytes) |
| P→Q | 3 | 6 | Echo (48 bytes; outer channel 0x000b) |
| Q→P | 4 | 6 | Echo (48 bytes) |

The server must continue the pairing state machine on this second transport. It uses its own
session values and per-message outer channel IDs. The captured Echo payload is 32 zero bytes. The
current client handler had incorrectly treated type 0 (PairingAck) as a CTP negotiation message and
waited after InviteAck, which explains why the test's control socket closed after `Invite → OK →
ACK`.

The raw control CodeGeneration is a compact `data2/ptr0` root (40-byte Cap'n Proto body). TLS
pairing CodeGeneration is a different `data2/ptr1` root with a 64-byte Data list (104-byte body).
The templates and builders must remain transport-specific.

## 20. Stream OK framing and channel IDs (2026-11-26)
The port 51358 session is a dual-socket split: Quest-to-PC messages arrive only on the client-write
socket and PC-to-Quest messages leave only on the server-write socket. Captured channel IDs are
0x011d for Quest Invite/InviteAck, 0x0035 for PC OK, 0x000d for PC CodeGeneration, and 0x000b for
Pairing, acknowledgements, and Echo. The active `STREAM_XXXX` mapping now covers these message
types. The 200-byte `stream_ok_template.bin` is byte-identical to the Cap'n Proto body in the
official 216-byte OK frame.

## 21. CTP extraction was misaligned; do not use its template (2026-11-26)
The earlier `_local/official_stream_ctp.bin` and `scratch/stream_ctp_template.bin` are not a CTP
message. The extraction used the wrapper payload length as an offset from the start of the full
frame and omitted the outer 8-byte header from its length calculation. Its 216 bytes equal the
official PC→Quest stream bytes beginning at offset 208: the final 8 bytes of OK followed by later
messages. The apparent `CTP\0` prefix is the OK frame's tail. There is no CTP exchange at the
InviteAck boundary in this capture; the next messages are CodeGeneration, Pairing, PairingAck, and
Echo. The handler no longer sends this malformed byte sequence.

## 22. Data-channel ClientHello parser offset (historical run, 2026-11-26)
At the time of that run, the supplied live log reached `PAIRING_ACK -> CONNECTED`, sent
PROCESS_RECOVERED, and then received BYE on the pairing channel. The raw stream-control channel
reached INVITE -> OK -> ACK; that server run did not send the CodeGeneration message shown in the
official capture, and the Quest closed the control socket. The later data-channel handler in that
run raised `IndexError` before logging the ClientHello or sending a server flight. This section is
historical; later capture analysis and implementation notes are in §§19–21 and §26.

Root cause: TLS ClientHello body bytes `[0:2]` are the version and `[2:34]` are the 32-byte client random. `handle_stream_tls` started its cursor at 32, so subsequent session-id/cipher/compression vector parsing was misaligned and indexed beyond the actual body. The parser now reads `client_random=ch_body[2:34]` and starts the cursor at 34. This explains the observed server-side exception; the log does not yet show a TLS rejection or a headset crash.

The parser correction was made before the later SteamVR capture analysis. That capture contains
high-volume custom TCP flows on port 52358; their outer framing is now identified in §26. The
payload/topic meanings and the relationship between those flows and the split-TLS data channel
remain separate questions.

## 23. Data TLS application Invite length and first response (2026-11-26)
The latest run completes the split TLS handshake (`0x009d`, EMS) and decrypts a 1,112-byte application record. Its wrapper word0 is `0x00452c81` (type 1). The payload length is stored in bits 16..31 in 16-byte units: `(word0 >> 16) * 16 = 0x450 = 1,104` bytes from the wrapper start; adding the 8-byte outer header gives the observed 1,112 bytes. The lower flag bits must not be included in the length. The plaintext is one complete Cap'n Proto Invite, not a TLS failure or a truncated TLS record.

At the time of this run, the handler incorrectly used `(word0 >> 12)` as a byte length and never reached the Invite parser. That parser is now corrected. The run then showed that the captured InviteOk was sent with only sessionType/sessionId patched; §24 records the additional live fields now patched. The type-4 error body was not logged, so the rejection's exact reason remains unconfirmed.

The detailed log shows CodeGeneration sent 146 ms after the first TLS activity and CodeGenerationAck 7 ms later. PairingAck follows about 3.01 seconds after CodeGenerationAck, consistent with waiting for the headset confirmation step; the log does not identify the user's exact click time or explain the time from clicking Pair until the code first appears. The clientValue was not in Invite; offline decoding found it in InviteAck ptr0. The server now computes the matching six-digit PC display from that value, the TLS client certificate fingerprint, the serverValue, and the server certificate fingerprint. Secret values are not written to the log.

## 24. InviteOk and CodeGeneration layouts (2026-11-26)
The decoded official templates establish these layouts:
- InviteOk is 224 bytes of Cap'n Proto (240 framed), root data15/ptr4. Root ptr0 is a 32-byte
  list at segment words 22..25 (SHA-256 of the server value, verified in §33). Root ptr1 has five
  64-bit config values and ptr2 is a one-word flags struct.
- CodeGeneration is 104 bytes of Cap'n Proto (120 framed), root data2/ptr1. Root ptr0 is a
  64-byte Data list at segment words 4..11 (serverValue). The same fresh server value must be
  used for InviteOk's hash, CodeGeneration, and local code derivation.

The decoded pairing Invite still has no reachable 64-byte byte list; its byte lists are 15, 37, 13,
10, 26, and 32 bytes, with the remaining payload in structs and numeric lists. `clientValue` is in
InviteAck ptr0. The server now computes the six-digit PC display from that value and the TLS client
certificate fingerprint. The next reverse engineering target is the data-channel InviteError reason
and native topic setup after Echo.

## 25. Client pairing value is in InviteAck (2026-11-26)
A standard Cap'n Proto pointer walk over the supplied live pairing messages found the Quest's
InviteAck root as data2/ptr2. Root ptr0 is a List(UInt8) of exactly 64 bytes; ptr1 is a 5-element
UInt16 list. This corrects the earlier search that looked only in Invite. The TLS Client Certificate
message in the same split-TLS handshake provides the certificate DER for the client fingerprint.

`scratch/split_server.py` now extracts the 64-byte value from InviteAck, hashes the client
certificate DER, computes the six-digit confirmation code using the recovered pairing formula, and
prints only that code for the PC. Raw pairing values, certificate fingerprints, and decrypted app
payloads are no longer printed or saved by the server. The latest logcat/capture pair has not yet
been replayed to confirm the computed code against the headset display.

## 26. Commlib TCP stream frame boundary (capture + APK, 2026-11-26)
The first TCP payloads in the official SteamVR capture on port 52358 have a repeatable 4-byte
prefix. Treat it as `{frameClass:u8, channelTag:u8, payloadWords:u16-le}`; the declared payload is
`payloadWords * 4` bytes and the complete frame is `4 + payloadWords * 4` bytes. This rule exactly
accounts for independent payloads in both directions and for one large frame split across TCP
segments:

| Captured prefix | Declared words | Complete frame |
|---|---:|---:|
| `10 06 03 00` | 3 | 16 bytes |
| `10 06 c7 03` | 967 | 3,872 bytes |
| `10 22 83 00` | 131 | 528 bytes |
| `10 23 2b 00` | 43 | 176 bytes |
| `18 0a 09 00` | 9 | 40 bytes |
| `18 0a 39 00` | 57 | 232 bytes |
| `10 0a 4f 61` | 24,911 | 99,648 bytes |

For the last row, the capture's subsequent TCP payload lengths are 63,712 and 35,936 bytes,
which sum to the declared 99,648-byte frame. This independently validates the length unit and
shows why TCP segment boundaries cannot be treated as message boundaries. Observed frame-class
bytes include `0x10` and `0x18`; channel tags include `0x06`, `0x0a`, `0x22`, and `0x23`. Their
semantics and the body schemas are still unknown. These are commlib transport frames, not the
outer XrspBuiltin 8-byte header or a Cap'n Proto segment header. The APK's `libxrstreamingclient.so`
imports `ChannelTransportServer::make`, `TransportTcpServer::make`, and
`TransportSynchronizer::syncClient`; the symbol-rich `lib_connectivity_merged.so` contains those
implementations and the streaming/reliability `TopicDescription` constructor. Its ARM64 signature
is `(name, uint32 topicId, StreamingMode, ReliabilityMode, bool)`. The constructor stores the topic
ID at object offset `0x18`, the two mode arguments at `0x20` and `0x24`, and the bool at `0x28`
(function VA `0x230f24`); it writes a literal discriminator at `0x1c`. This ties the observed
framing investigation to the Quest's commlib path, but does not prove which wire tag maps to video
or control, nor that the channel tag itself is the topic ID.

`scratch/inspect_transport_frames.py` decodes only these four prefix fields and frame lengths; it
does not print payload contents. The local, gitignored `_local/steamvr_flow_00.bin` and
`_local/steamvr_flow_01.bin` excerpts parse to the 16+3,872-byte and 16+528-byte frame pairs shown
above. The high-volume body remains to be mapped to topic IDs, reliability modes, and video slices.

## 27. Raw stream CodeGeneration builder mismatch (2026-11-26)
The current source reused TLS pairing's 104-byte CodeGeneration body on the raw port-52161 stream
control channel. The official port-51358 launch capture instead has a 40-byte Cap'n Proto body
(`data2/ptr0`) inside a 56-byte framed message. This would have broken control setup immediately
after InviteAck even if the client stayed connected. `scratch/stream_code_generation_template.bin`
now comes from that captured type-9 frame, and `build_stream_code_generation` patches only its
session type and session ID; the TLS pairing builder remains unchanged.

The 15:16 console log supplied with this turn predates the current source: it shows the raw control
socket closing after InviteAck and shows the old data-channel InviteOk rejection. The current source
later sent the capture-sized raw CodeGeneration and changed data-channel InviteOk. The
first interpretation of its 32-byte field was corrected in §33. The next offline gap is the
data-channel state after InviteAck and the Commlib topic setup;
the Quest type-4 body itself was not captured in that run, so its specific error code is unrecoverable
from that text log.

## 28. Quest Commlib topic IDs for video and pose (2026-11-26)
Targeted ARM64 disassembly of the Quest APK's `libxrstreamingclient.so` resolves two of the
Commlib topics seen in §26. The streaming/reliability `TopicDescription` constructor is called
with `topicId=0x22`, SSO name `UNRELIABLEVIDEO`, `StreamingMode=1`, `ReliabilityMode=0`, and
`bool=false`. A second call uses `topicId=0x23`, name `UNRELIABLEPOSE`, and the same mode values.
The official SteamVR capture carries matching tags `0x22` and `0x23` on the Quest-to-PC
socket. The APK establishes the topic names and enum values. The tag-to-ID mapping is inferred
from those values and the capture. See §30 for the PC-to-Quest video topic.

This maps video and pose traffic at the topic-name/ID level. It does not decode their payload
schemas. See §29 for socket roles in this capture.

## 29. Commlib TCP endpoints and missing transport (2026-11-26)
The Quest APK's `libxrstreamingclient.so` calls
`commlib::TransportTcpServer::make(unsigned short, Params)` at `0x273068` with a value produced by
`sub_3c269c` from a runtime string/config argument; the caller checks bit 16 and passes the low 16
bits as the TCP port. It then passes the byte-stream server and topic list to
`commlib::ChannelTransportServer::make` at `0x273098`. This proves the Quest APK constructs a
Commlib TCP server on a runtime-configured port.

The PC owns port 52358 in the official SteamVR capture. The two Ethernet and IPv4 endpoints
match the official Air Link launch capture, where the Quest initiates both connections to the
PC on port 51358. The SteamVR capture starts after the TCP handshakes on port 52358.
Each socket carries application payload in one direction. The Quest sends from ephemeral port
35186 to the PC. The PC sends from port 52358 to Quest port 35182. The Quest's own TCP server
constructor belongs to a separate connection path.

The current `scratch/split_server.py` implements neither Commlib TCP endpoint: it binds port 52161
for raw XrspBuiltin control and handles a separate split-TLS data channel. The next required work is
to trace the PC descriptor selection and how it advertises the stream endpoint to the Quest.
Then implement synchronization and topic handling on the paired sockets. Port 52358 is the
runtime value in this capture.

## 30. PC video slices use SLICE0 on tag 0x0a (2026-11-26)

In the Quest APK, the role-based `TopicDescription` constructor call at `0x3ef5b0`
uses ID 10 and name `SLICE0`. The subsequent calls assign IDs 11–13 to
`SLICE1`–`SLICE3`. TCP sequence reassembly validates the four-byte framing for both captured
data directions, across 216,175,048 bytes. For this Ethernet capture, packets with an IPv4 total
length of zero must use the captured packet end. Those packets contain large TCP payloads due to
capture offload. Omitting them drops nearly all of the PC's slice traffic.

| Direction | Tag | Frames | Payload bytes |
|---|---:|---:|---:|
| PC → Quest | `0x0a` | 5,091 | 192,903,452 |
| Quest → PC | `0x22` | 27,649 | 7,409,676 |
| Quest → PC | `0x23` | 27,648 | 2,543,616 |

Use tag `0x0a` as the target for decoding PC-to-Quest encoded slices in this TCP
configuration. The APK's `UNRELIABLEVIDEO` topic name and ID in §28 do not identify
the outbound PC video stream. The slice payload and initialization messages still need decoding.

## 31. Pairing socket classification added a fixed wait (2026-11-26)

The split TLS handler previously peeked at both sockets sequentially, allowing three seconds
for each. The server-flight socket is silent until the PC sends its first handshake flight,
so peeking on it consumed the entire three-second timeout before the handshake could proceed.
The pairing and data handlers now wait for readability on both sockets together, then identify
the socket carrying ClientHello. This explains a fixed delay in the prototype. Total click-to-code
latency and the PC code display still need measurement on the headset.

## 32. TLS Pairing carries the launch listener port (2026-11-26)

The Quest daemon logs `Received pairing message` and then `Received streaming port`.
In `libxrspdhelper.so`, the instructions at `0x1a6938–0x1a6968` check for at least 48
data bits, load a little-endian UInt16 at data offset 4, and pass it to that log statement.
The TLS Pairing template has 52161 at this offset, matching the saved prototype log.
The official raw XrspBuiltin type-7 Pairing on port 51358 has zero there.

The prototype now writes the bound raw listener port into TLS Pairing and zero into the
raw control reply. This establishes how the Quest receives this TCP port in the basic
session. The transport selection that leads to the official Commlib session still needs
to be traced.

## 33. Pairing validates the server value commitment (2026-11-26)

The 17:35 prototype run reached `CodeGeneration`, then the Quest sent type 4 and closed
the connection. Read-only ADB logcat reported `failed to process codeGeneration request:
invalid pairing code (31)`. The official TLS `InviteOk` body at offsets 184–215 contains
exactly SHA-256 of the 64-byte value in the official `CodeGeneration` body at offsets 40–103.
This matches the behavior of `PairingCodes::validateHash` in §5.2.

`build_invite_ok` now writes that commitment from the same fresh value later sent in
`CodeGeneration`. TLS certificate fingerprints remain inputs to the local confirmation code.
The prototype also keeps the peer unpaired until the expected `PairingAck`. Previously it
marked the peer paired on socket accept, so the next attempt after an error went into its
unfinished data handler and stalled at `InviteAck`.

## 34. Live launch reached Connected and video receiver initialization (2026-11-26)

The 17:41 run completed TLS pairing and the raw control handshake. The Quest reported
`Connected` for the streaming session, registered RIPC, and created a one-strip
VideoReceiver. The log has no first video frame. The Python raw control worker crashed
on the Quest's zero-word Echo body. The parser now treats that body as having no root.
An offline replay of the empty Echo reached the Echo handler and continued reading.

The Quest measured 6,112 ms from streaming Invite to acceptance. The accept loop
and the worker each previously spent up to three seconds peeking at the silent socket.
The accept loop now hands both sockets to the worker, which waits on them together.
The next protocol gap is post-Echo RIPC and delivery of the first video slice.

## 35. Raw TCP switches topics after Echo (2026-11-26)

In the 17:44 run, the Quest accepted the raw Invite in 12 ms and created its
video receiver. It then reported peer disconnect when the Python worker treated
the first non-builtin topic frame as an XrspBuiltin wrapper. The official raw TCP
capture shows the same transition after Echo, starting with tag `0x1a` on both
sockets, followed by topics including `0x21` and `0x1f`.

The worker now reads frame length from the shared four-byte transport prefix.
It interprets the builtin wrapper only for class `0x10`, tag `0x01`, and
consumes other complete frames with header-only logging. The two official
control excerpts contain 108 such topic frames in total alongside 32 builtin
frames. Topic replies and video output still need implementation.

After the raw socket closed, the separate TLS attempt came from the Quest's
basic-session daemon reconnecting. ADB reported `pairing_invalid_cert (34)`
and a mismatch over paired state. The reconnect handler still sends a fresh
pairing InviteOk. The paired-state response and certificate fields need their
own trace before changing that path.

## 36. Live launch reaches topics and waits for PC output (2026-11-26)

The 17:49 run accepted the streaming Invite in 11 ms, registered the RIPC transport,
and created a one-strip VideoReceiver. The PC read the first audio control and logging
frames, followed by `0x22` and `0x23` traffic. Unlike §35, this run made it past
Echo and the topic parser did not report a wrapper error. ADB recorded a peer
disconnect about 28 seconds after video receiver initialization. No first video
frame was observed. The later basic TLS reconnect still returned
`pairing_invalid_cert (34)`.

The Quest APK's topic-table constructor resolves the following IDs:

| Tag | Topic | Constructor call in libxrstreamingclient.so |
|---|---|---|
| `0x1a` | `AUDIOCONTROL` | `0x3ef8d4` |
| `0x1f` | `RUNTIMEIPC` | `0x3ef9ec` |
| `0x21` | `LOGGING` | `0x3efa6c` |

In the official raw PC-to-Quest excerpt, offsets 368 and 384 carry AUDIOCONTROL.
Offsets 416 and 432 carry the first RUNTIMEIPC message, then offsets 456 and 472
carry the next one. AUDIOCONTROL appears in both directions, and the PC and Quest
send different bodies. The Quest's LOGGING frames therefore do not identify the
missing PC response. The reconstruction target is the outbound RUNTIMEIPC
startup exchange plus video slice delivery. The current prototype sends neither.

## 37. Captured RUNTIMEIPC startup records (2026-11-26)

The official PC send stream begins its RUNTIMEIPC exchange at offset 416.
The same outer prefix as §26 applies, with topic tag `0x1f`. The first four
body bytes contain a per-topic little-endian sequence. The first four frames are:

| Stream offset | Class | Sequence | Body bytes | Evidence |
|---:|---:|---:|---:|---|
| 416 | `0x10` | 0 | 12 | Two words after the sequence: 0 and 2 |
| 432 | `0x10` | 1 | 20 | Four words after the sequence: 0, 1, 8, 27 |
| 456 | `0x10` | 2 | 12 | Starts with marker `34 32 75 ff` after the sequence |
| 472 | `0x18` | 3 | 32 | Includes `link` and a process-address-shaped field |

The Quest begins its captured exchange at offset 4000 in the reverse excerpt.
Its first frame has the same 12-byte shape. Its second ends in 23 instead of 27.
The marker also appears in the Quest-to-PC direction, with a different following
value. These fields are direction dependent. The first four PC frames round-trip
through the transport codec byte for byte. The meanings of the negotiation words
and how to generate the live endpoint fields remain unresolved.

## 38. SLICE0 encryption envelope (2026-11-26)

The first SLICE0 frame in the official Air Link launch capture starts at byte
285172 of the reassembled PC-to-Quest TCP stream. Its per-topic sequence starts
at zero. Following the outer four-byte transport header, the payload contains
`topic_sequence:u32-le`, then an encryption header with `version:u8 = 1`,
`header_length:u8 = 22`, `crypto_sequence:u32-le`, and a 16-byte AES-GCM tag.
Ciphertext begins at byte 26 of the outer payload. Both captures show this layout.
The repeating `00 00 01 16` near the start is a sequence/header boundary.

The Quest native send path at `0x1dd618–0x1dd688` in `libxrspdhelper.so` writes
the version and length, writes the crypto sequence, and calls AES-GCM with the tag
destination at encryption-header byte 6 and ciphertext destination at byte 22.
The complementary receive path calls AES-GCM at `0x1d4324`. The inspector now
decodes the header and reports ciphertext lengths without dumping payloads.

This envelope carries PC-to-Quest SLICE0 frames on tag `0x0a`. The `0x22` and
`0x23` topics observed in the examples flow from Quest to PC. Neither topic
substitutes for the outbound slice. The active key and nonce selection, the
decrypted EncodedSlice layout, and the RUNTIMEIPC negotiation are needed to
write a sender that can produce an authenticated placeholder stream.

## 39. Initial live topic routing and tracking reassembly (2026-11-26)

After Echo, the raw server now sends the first two RUNTIMEIPC frames in §37
once per socket pair. The peer's corresponding two frames advance the local
startup state and retain the peer's last negotiation word. The next two
outbound frames are still unimplemented. Their capture contains session-specific
values and copying it would not negotiate a new endpoint.

The captured class `0x10` tracking traffic on tags `0x22` and `0x23` begins each
message with a 12-byte frame containing three little-endian UInt32 words:
topic sequence, zero, and message length in eight-byte units. The next frame
has the incremented sequence followed by the indicated number of bytes.
The server validates both fields and retains the latest complete message per tag.
An offline replay of the official excerpt reassembled both tags and received
the peer RUNTIMEIPC startup. Pose coordinates and controller IDs remain unmapped.

The live topic handler logs at most one periodic count summary every five
seconds, along with startup transitions. It no longer dumps each frame.
`EncryptedSliceFrame.encode` writes the envelope in §38 from a caller-provided
authentication tag and ciphertext. This does not select the active crypto
context or produce the plaintext EncodedSlice.

## 40. RUNTIMEIPC receive continuation and SLICE0 nonce (2026-11-26)

The final UInt32 of the initial offer matches the unpadded size of the next raw
body in both directions (27 bytes from the PC and 23 from the Quest). The
class-`0x10` frame ahead of that body carries `<sequence:u32, marker:u32,
version:u16, kind:u16>`. The marker is `0xff753234`, the version is 2,
and the first kind is 1 from the PC and 2 from the Quest. The class-`0x18`
frame carries the next sequence followed by the body rounded to four bytes.
The live receive path now verifies those sizes and retains the unpadded peer
startup body. This layout does not establish the semantics of its fields.

At Quest native send address `0x1dd61c–0x1dd688`, the AES-GCM nonce is
the little-endian crypto sequence, the one-byte topic ID, then seven protocol
constant bytes `81 73 a0 ee d0 66 84`. The encrypt function at `0x1dc60c`
supplies the plaintext directly to the encryption update and does not
supply additional authenticated data on that path. The codec now seals
already serialized and aligned slice bytes with a caller-supplied 16-byte key.
An offline test authenticated a synthetic payload with an independently
constructed nonce. It did not authenticate an official captured slice.

The outbound RUNTIMEIPC body, key selection for the active session, and
EncodedSlice plaintext metadata still need implementation. The topic handler
does not emit video, and incoming tracking coordinates remain undecoded.
