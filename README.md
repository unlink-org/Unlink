<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/WideLogoLight.png">
  <source media="(prefers-color-scheme: light)" srcset="assets/WideLogoDark.png">
  <img alt="Unlink logo" src="assets/WideLogoDark.png" width="400">
</picture>
<hr>

### Your Quest. Your PC. An open source way to connect them.

An independent, open source reimplementation of the PC server of **Meta Quest Air Link**.

![Status: experimental](https://img.shields.io/badge/status-early%20prototype-f59e0b?style=flat-square)
![Quest 3: tested](https://img.shields.io/badge/Quest%203-tested-7c3aed?style=flat-square)
![Windows: prototype](https://img.shields.io/badge/Windows-prototype-0078d4?style=flat-square)
[![License: MIT](https://img.shields.io/badge/license-MIT-22c55e?style=flat-square)](LICENSE)

[The idea](#the-idea) · [Where things are](#where-things-are) · [Roadmap](#whats-next) · [Get involved](#get-involved)

</div>


## The idea

We want to make the Quest's native wireless PC VR connection something the community can understand, build on, and improve. Unlink is being built from the ground up to speak the Air Link protocol on the PC and connect the headset to SteamVR.

The long-term plan is a **Rust server** with an **OpenVR driver**. Right now, the working research prototype is mostly Python, with an experimental C++ SteamVR driver.

```mermaid
flowchart LR
    A[Quest Headset] <-->|Air Link Protocol| B[Unlink Server]
    B <-->|IPC| C[OpenVR Driver]
    C <--> D[SteamVR]
```


## Where things are

**This is real, but it is very early.** Unlink is not ready to replace your everyday VR setup, and there is no supported release or installation guide yet.

On a Quest 3, the prototype has paired through the headset's native Link interface, streamed a SteamVR scene to the headset, and shown tracked head and controller movement. One test reached roughly **72 frames per second**. Seeing SteamVR through our own implementation is a huge milestone—and there's still a lot to fix.

| Area | Current state |
| --- | --- |
| **Pairing & connection** | A Quest 3 can connect; pairing is not reliably retained across server restarts. |
| **SteamVR video** | Real frames reach the headset, but image quality, latency, and stability need work. |
| **Tracking** | Head and controller poses flow into SteamVR; calibration and prediction need work. |
| **Controller input** | A right-trigger mapping is being tested. Other controls and haptics are unfinished. |
| **Compatibility** | Quest 3 on Windows has been tested. Other headsets and configurations need validation. |

The public repository is currently an initial project snapshot. The local research prototype is not yet available here as a runnable release.

## What's next

- **Make the controllers useful:** triggers, grips, buttons, thumbsticks, and haptics.
- **Make the stream feel good:** better image quality, lower latency, accurate headset calibration, and reliable frame delivery.
- **Make connections stick:** persistent pairing, reconnects, and useful error handling.
- **Build the Rust server:** carry the verified protocol and streaming work into the long-term implementation.
- **Get ready for real use:** test more headsets and SteamVR applications, then make setup repeatable.

## Get involved

**Human and AI-assisted contributors are welcome.** Whether you enjoy reverse engineering, Rust, VR, testing, documentation, or finding the bug everyone else missed, we'd love your help. Contributions should be reviewed and tested on real hardware, however they were made.

Found something interesting? [Open an issue](https://github.com/unlink-org/Unlink/issues). Please keep private keys, certificates, packet captures, and personal device identifiers out of public reports.

### AI Use

To be upfront about it, Unlink is researched and built with heavy assistance from **AI coding agents** (such as Codex and Claude). Because AI generated C++ and Rust code can contain hallucinations:
- **Tested on hardware:** Everything is verified against real personal Quest hardware.
- **Extra scrutiny is welcome:** If you spot an unverified offset or memory safety issue, please flag it in an issue or PR.

## License & Disclaimer

Unlink is available under the [MIT License](LICENSE).

**Disclaimer:**
- **Independent project:** Unlink is an independent, community-driven clean-room reimplementation and is not affiliated with, authorized, maintained, or endorsed by Meta Platforms, Inc. or Valve Corporation. All product names, trademarks, and registered trademarks are property of their respective owners.
- **Use at your own risk:** This is experimental, early-stage software that interacts with VR drivers and network protocols. It is provided "as is" without warranty of any kind—use it at your own risk.

<div align="center">
  <img alt="Unlink logo" src="assets/Logo.png" width="100">
</div>
