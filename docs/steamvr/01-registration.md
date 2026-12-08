# Unlink SteamVR driver: registration prototype

This is the first OpenVR milestone: a provider registers one prototype HMD.
It deliberately reports an invalid pose and supplies placeholder display
geometry. It does not yet connect to the Quest, report real tracking, provide
controllers, or deliver frames. Do not treat the display parameters as headset
calibration.

The included OpenVR driver header is from Valve's OpenVR SDK v2.5.1. Its
license is in LICENSE.openvr.

On Windows with Visual Studio C++ tools and CMake:

```powershell
cmake -S . -B build -G "Visual Studio 18 2026" -A x64
cmake --build build --config Release
python -B -m unittest test_factory
```

Register the `driver` directory with SteamVR's `vrpathreg.exe adddriver`;
use `vrpathreg.exe removedriver` with the same directory to undo registration.
Start SteamVR and inspect its server log for `Unlink provider loaded`,
`Unlink HMD registration accepted`, and `Unlink HMD activated`. Verify the
Unlink HMD appears in SteamVR before proceeding to real pose integration.

Validation: On 2026-12-05, SteamVR loaded the DLL, accepted registration,
activated the HMD, and selected it as the active HMD. The user also confirmed
the headset appeared in SteamVR. SteamVR reported input-binding warnings; no
input components are implemented at this milestone. This validates device
registration only, not real headset tracking or video.
