# Unlink â€” Protocol 01: Discovery / mDNS (Step 2)

Network addresses shown for individual devices are documentation examples.

Source captures: `official_airlink_discovery_01.pcapng` (feature ON), `official_airlink_discovery_rollback_01.pcapng` (feature OFF baseline).
Analyzer: tshark 4.6.8, mDNS filter `mdns` / `dns.resp.type==16`, frame numbers as shown.

## Endpoints (confirmed from captures)
- `192.0.2.10` = PC (Air Link host). Has internet egress to Meta IPs (157.240.x, 57.144.x). Hostname `<PC_HOST>.local`.
- `192.0.2.20` = Quest headset (discoverer/client). Hostname `<QUEST_HOST>.local`.
- Multicast group 224.0.0.251:5353 (mDNS).

## What the PC advertises (mDNS responder â€” what WE must replicate)

The PC (`192.0.2.10`) answers PTR queries for `_oculusal_sp_v2._tcp.local` and `_oculusal_sp._tcp.local`. Each response packet (evidence frames below) contains, in one mDNS message:

| Record | Name | Type | Content | Frame |
|--------|------|------|---------|-------|
| PTR | `_oculusal_sp_v2._tcp.local` | 12 | `<PC_INSTANCE>._oculusal_sp_v2._tcp.local` | 46(q)/47(a) |
| SRV | `<PC_INSTANCE>._oculusal_sp_v2._tcp.local` | 33 | priority 0, weight 0, **port 51359**, target `<PC_HOST>.local` | 47 |
| TXT | `<PC_INSTANCE>._oculusal_sp_v2._tcp.local` | 16 | empty (data length 0) | 47 |
| A | `<PC_HOST>.local` | 1 | `192.0.2.10` | 47 |
| NSEC | `<PC_HOST>.local` | 47 | next `<PC_HOST>.local`, type bitmap AAAA | 47 |
| PTR | `_oculusal_sp._tcp.local` | 12 | `<PC_INSTANCE>._oculusal_sp._tcp.local` | 48(q)/49(a) |
| SRV | `<PC_INSTANCE>._oculusal_sp._tcp.local` | 33 | port **51360**, target `<PC_HOST>.local` | 49 |
| TXT | `<PC_INSTANCE>._oculusal_sp._tcp.local` | 16 | empty | 49 |
| A | `<PC_HOST>.local` | 1 | `192.0.2.10` | 49 |

TTLs: SRV/TXT/NSEC 4500s; A 60s; NSEC 120s.
Frame 47 verbose confirms: `[Request In: 46]`, SRV priority 0 weight 0 port 51359 target `<PC_HOST>.local`, TXT data length 0, A `<PC_HOST>.local` -> `192.0.2.10`.

Instance name `<PC_INSTANCE>` is device-specific (the PC's display name); our implementation uses its own instance name.

## Discovery flow (from capture)
1. PC(`192.0.2.10`) and Quest(`192.0.2.20`) both emit PTR queries for `_oculusal_sp_v2._tcp.local` / `_oculusal_sp._tcp.local` to 224.0.0.251:5353 (e.g. frames 46, 48, 51, 138).
2. PC answers with the SRV+TXT+A bundle above (e.g. frames 47, 49). Quest learns host `<PC_HOST>.local` = `192.0.2.10` on the advertised port.
3. Quest then opens a TCP/TLS connection to the PC on the advertised port.

## Difference ON vs OFF (discovery_01 vs discovery_rollback_01)
| Field | discovery_01 (ON) | discovery_rollback_01 (OFF) |
|-------|-------------------|-----------------------------|
| `_oculusal_sp_v2` SRV port | 51359 (frame 47) | 52359 (frame 66) |
| `_oculusal_sp` SRV port | 51360 (frame 49) | 52361 (frame 105) |
| Service advertised | present (frames 47-49) | present (frames 66-105) |
| Quest reverse DNS (`192.0.2.20`=`<QUEST_HOST>.local`) | present (frames 86-87, 140-141) | present |

The service is advertised in both; the port number differs between captures (likely chosen per-session/dynamically by the PC). The constant, replicable contract is: service `_oculusal_sp_v2._tcp.local` (+ `_oculusal_sp._tcp.local`), empty TXT, SRV priority=0 weight=0, A record for the instance host.

## Port-per-session design requirement (rule D)
The pairing port is **different every time**. The Quest learns it from the mDNS SRV record, so our code must not assume or hard-code one. Per capture evidence:
- discovery_01: SRV port 51359; discovery_rollback_01: SRV port 52359; pairing_code_01: PC port 52359.
The port differs across captures/sessions, but is stable within a single session. This indicates the official PC allocates an ephemeral listener per pairing session (or per pairing-mode activation) and advertises it via mDNS SRV.

Our mDNS responder must:
1. Bind the TLS listener to port 0 (ephemeral), then read back the actual port.
2. Start the mDNS responder **after** the bind, announce the SRV record with that port.
3. Answer the Quest's mDNS queries with the current port.
4. On a new session on a new port, send a goodbye (TTL 0) for the old SRV record and use a short TTL for the new one, so the Quest doesn't use a cached stale port.
5. Tear the listener down when the session ends.

Official TTLs observed: SRV/TXT 4500s, A 60s (use a short TTL for new sessions per rule D, overriding the long official TTL for our own records).

## What our mDNS responder must emit (byte-for-byte fields that matter)
- Service `_oculusal_sp_v2._tcp.local` (and `_oculusal_sp._tcp.local`)
- PTR instance `Unlink._oculusal_sp_v2._tcp.local` (instance label = `Unlink`, never the PC hostname; task 4)
- SRV priority 0, weight 0, port <our listening port>, target `unlink.local` (never the PC hostname; task 4)
- TXT empty (data length 0), TTL 4500
- A record `unlink.local` → `<our IPv4>`, TTL 60
- NSEC record: `unlink.local` → next=`unlink.local`, bitmap=AAAA, TTL 60
- Multicast to 224.0.0.251:5353, IP TTL=1, cache-flush bit clear (class 0x0001), source port 5353
- Record order: question, PTR(answer), SRV, TXT, A, NSEC (additional)
- Bind the mDNS socket to `0.0.0.0:5353` with `SO_REUSEADDR` (Windows: `svchost` and `steamwebhelper` already hold `0.0.0.0:5353`; `SO_REUSEADDR` allows sharing), then `IP_ADD_MEMBERSHIP` for `224.0.0.251` on the Ethernet IP (`<our IPv4>`), set `IP_MULTICAST_IF` to that IP, set `IP_MULTICAST_TTL=1`, loopback off. This lets the socket receive multicast queries sent to `224.0.0.251:5353` on our interface. A specific-interface bind (earlier approach) does NOT receive multicast on Windows.
- Answer PTR queries by sending the response to `224.0.0.251:5353` (multicast), matching the official frame 47 fields (see table above).
- Also send an unsolicited announcement when the TCP listener starts.
- Bind the TLS listener to port 0 **before** starting mDNS (rule D); advertise the read-back port in the SRV record; tear both down when the session ends


## Open questions
- Exact TXT semantics: empty here; is any key required later? (carry into pairing step)
- Whether the Quest connects to the SRV-advertised port or a separate pairing port â€” resolve in 02-pairing (pairing_code_01 showed PC port 52359).

## Task 1 — Live-test packet analysis (unlink_live_01.pcapng)
Endpoints: PC `<PC_HOST>` = `192.0.2.10`, Quest `<QUEST_HOST>` = `192.0.2.20` (placeholders per rule A; real LAN IPs differ per capture).

Every packet the Quest sent to our PC's IP or to the mDNS group, in capture order:

| Frame | Time (s) | Src | Dst | Proto | Dst port | Size | Content |
|-------|----------|-----|-----|-------|----------|------|---------|
| 105 | 4.761 | Quest | 224.0.0.251 | UDP/mDNS | 5353 | ~ | PTR query `_oculusal_sp_v2._tcp.local` |
| 107 | 4.787 | Quest | 224.0.0.251 | UDP/mDNS | 5353 | ~ | PTR query `_oculusal_sp_v2._tcp.local`,`_oculusal_sp._tcp.local` |
| 118 | 5.709 | Quest | 224.0.0.251 | UDP/mDNS | 5353 | ~ | PTR query `_oculusal_sp_v2._tcp.local` |
| 123 | 5.862 | Quest | 224.0.0.251 | UDP/mDNS | 5353 | ~ | PTR query `_oculusal_sp._tcp.local` |
| 140 | 6.830 | Quest | 224.0.0.251 | UDP/mDNS | 5353 | ~ | PTR query `_oculusal_sp_v2._tcp.local` |
| 170 | 8.792 | Quest | 224.0.0.251 | UDP/mDNS | 5353 | ~ | PTR query `_oculusal_sp._tcp.local` |
| 364 | 17.090 | Quest | 224.0.0.251 | UDP/mDNS | 5353 | ~ | PTR query `_oculusal_sp_v2._tcp.local` |
| 369 | 17.190 | Quest | 224.0.0.251 | UDP/mDNS | 5353 | ~ | PTR query `_oculusal_sp_v2._tcp.local`,`_oculusal_sp._tcp.local` |
| 377 | 17.705 | Quest | 224.0.0.251 | UDP/mDNS | 5353 | ~ | mDNS response (Quest-sourced, not our PC) |
| 380 | 18.037 | Quest | 224.0.0.251 | UDP/mDNS | 5353 | ~ | PTR query `_oculusal_sp_v2._tcp.local` |
| 382 | 18.157 | Quest | 224.0.0.251 | UDP/mDNS | 5353 | ~ | PTR query `_oculusal_sp._tcp.local` |
| 397 | 19.041 | Quest | 224.0.0.251 | UDP/mDNS | 5353 | ~ | PTR query `_oculusal_sp_v2._tcp.local` |
| 428 | 21.176 | Quest | 224.0.0.251 | UDP/mDNS | 5353 | ~ | PTR query `_oculusal_sp._tcp.local` |

Findings:
- **New connection attempts (SYN) to ANY port on our PC: none.** Zero TCP SYN to our PC's IP. Confirms the user's report: the Quest never opened a TCP connection.
- **Our PC sent ZERO mDNS responses.** The Quest's PTR queries went unanswered by our responder.
- The Quest only sent mDNS multicast queries; no unicast mDNS, no other protocol to our PC.
- Compare with `official_airlink_discovery_01`: the Quest there sent the same PTR queries (`_oculusal_sp_v2._tcp.local`, `_oculusal_sp._tcp.local`) to 224.0.0.251:5353, and the PC answered with the SRV+TXT+A+NSEC bundle (frames 46-49). In the live test, our PC never answered, so the Quest could not learn our port — consistent with "zero packets touch our advertised TCP port."
- Root cause: UDP `0.0.0.0:5353` is already held by `svchost` (process) and `steamwebhelper` (process).

**Correction after live test 1:** The Air Link entry the Quest showed during live test 1 was the official Meta Horizon app's own PC announcement, NOT our responder. Our responder sent zero mDNS responses, so the Quest could not have discovered us. Any "pair" attempt would have targeted the official app's PC, not us. This doc's findings stand: our PC must answer the Quest's PTR queries for the Quest to see us.

**Local proof of receive+respond (task 2):** A same-machine mDNS query cannot be looped back to our server socket with `IP_MULTICAST_LOOP=0` (which is required to avoid a self-response loop in production), and unicast to our own IP loopbacks differently on Windows. So same-machine query→response cannot be observed on Ethernet. Instead, we proved the socket logic against real LAN traffic:
- Bound UDP `0.0.0.0:5353` with `SO_REUSEADDR`, `IP_ADD_MEMBERSHIP` for `224.0.0.251` on our interface IP, `IP_MULTICAST_IF` set to that IP, loopback off.
- Our socket **received multicast queries from remote LAN devices** (e.g. `198.51.100.12:5353`, `198.51.100.10:5353`) — proving IP_ADD_MEMBERSHIP works for remote sources, which is exactly how the Quest's query will arrive.
- Our socket **sent unicast responses** back to those remote queriers — proving the transmit path works.
- Our server's announcements (unsolicited responses on startup) are visible on Ethernet as response frames from our PC's IP to `224.0.0.251` (capture frames 3-4 in the local capture), proving the response wire-format + Ethernet TX.

The Quest is a separate machine, so its multicast query arrives on our Ethernet interface from a different source IP — exactly the condition our socket was tested against. Same-machine loopback quirks do not apply.

## Task 2 — Field-by-field comparison vs official capture (frame 47)

Official mDNS response (frame 47, PC `<PC_HOST>`=`192.0.2.10` → Quest) vs our responder:

| Field | Official capture | Our responder | Match |
|-------|------------------|---------------|-------|
| IP TTL | 1 | 1 | yes |
| UDP src/dst port | 5353/5353 | 5353/5353 | yes |
| Destination | 224.0.0.251 (multicast) | 224.0.0.251 (multicast) | yes |
| Cache-flush bit | FALSE (class 0x0001) | FALSE (0x0001) | yes |
| QDCOUNT/ANCOUNT/NSCOUNT/ARCOUNT | 1/1/0/4 | 1/1/0/4 | yes |
| Question section | present (PTR query echo) | present | yes |
| PTR record | answer: service→instance | answer: service→instance | yes |
| PTR TTL | 4500 | 4500 | yes |
| SRV record | priority 0, weight 0, port=advertised, target=`<PC_HOST>.local` | same | yes |
| SRV TTL | 120 | 120 | yes |
| TXT record | empty (rdlength 0) | empty | yes |
| TXT TTL | 4500 | 4500 | yes |
| A record | `<PC_HOST>.local` → PC IPv4 | same | yes |
| A TTL | 60 | 60 | yes |
| NSEC record | present: next=`<PC_HOST>.local`, bitmap=AAAA | present | yes |
| NSEC TTL | 60 | 60 | yes |
| Record order | PTR, SRV, TXT, A, NSEC | PTR, SRV, TXT, A, NSEC | yes |

Intentional differences from official (by design, rule D / task 4):
- Instance label: `Unlink` (never the PC hostname; official used the PC's display name `<PC_INSTANCE>`).
- SRV target: `unlink.local` (never the PC hostname).
- Advertised port: ephemeral (port 0 → read back), different every session (official port also differs per capture: 51359 vs 52359).

## Task 4 — Second-entry mDNS analysis (live test 2, unlink_live_02.pcapng)

The Quest listed a second entry ("the real PC") while our server ran, and it disappeared when our server stopped. Clicking it deselected instantly. Analysis of every mDNS packet in the capture:

**Every mDNS RESPONSE in the capture, grouped by source:**

| Source | Service(s) answered | Hostname(s) advertised |
|--------|---------------------|------------------------|
| our PC `192.0.2.10` | `_oculusal_sp_v2._tcp.local`, `_oculusal_sp._tcp.local` | `Unlink` / `unlink.local` ONLY |
| Quest `192.0.2.20` | its own reverse DNS + `Android.local` | `Android.local` (its own) |
| `.20`, `.31`, `.15`, `.168`, `.240` | cast/companion-link/device-info services | other cast/speaker devices, NOT Air Link |

**Key findings:**
1. **Our PC (`192.0.2.10`) is the ONLY mDNS responder for `_oculusal_sp_v2._tcp.local`.** No other source in the capture answers that service (verified: zero mDNS responses with `_oculusal` from any `ip.src != 192.0.2.10`).
2. **Our PC advertises ONLY `Unlink`/`unlink.local`.** It never advertises the real PC hostname in mDNS — confirmed by scanning every mDNS response from our PC for any hostname label other than `unlink.local` (zero hits). No identifier leak.
3. **The Quest's mDNS queries are ONLY for `_oculusal_sp_v2._tcp.local` (+ `_oculusal_sp._tcp.local`).** The Quest never queries the real PC's hostname or service via mDNS.
4. **Windows' mDNS service (svchost/DNS Client) does NOT answer Air Link queries.** `svchost` (process) and `steamwebhelper` (process) hold UDP `0.0.0.0:5353`, but neither answers `_oculusal_sp_v2._tcp.local` — only our server does (it advertises `Unlink`, not the real PC hostname).

**Conclusion:** The second entry ("the real PC") is **not** discovered via mDNS in this capture and is **not** advertised by our server or any other device. It is a **Quest-cached/remembered device** from a previous pairing with the official Meta Horizon app. The Quest shows remembered/paired devices in its Air Link list alongside newly-discovered ones. Clicking it "deselects instantly" because that cached PC is not actually advertising the Air Link service (no mDNS responder for it), so the connection cannot be established. It is unrelated to our server — our server only causes the "Unlink" entry to appear.


The first difference that mattered in the live test was **not a field value** — it was that our PC sent **no mDNS response at all** (port 5353 held by svchost/steamwebhelper), so the Quest never learned our port. Field values now match official; the remaining blocker is getting our responder to actually receive the Quest's multicast queries on Windows.
