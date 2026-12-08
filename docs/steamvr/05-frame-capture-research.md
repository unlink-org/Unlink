# SteamVR frame capture research

The current HMD driver supplies tracking and display geometry, but does not
receive compositor frames. OpenVR's virtual display component is intended for
wireless output. The SDK documents a separate display-redirect device and a
driver manifest with `redirectsDisplay` enabled.

An experimental candidate driver registers a display redirect when installed.
SteamVR loaded it and reported a virtual display; no frame callbacks were seen
in an initial test with synthetic poses and no scene. The previous driver and
manifest are backed up under `_local/steamvr-driver-backup`. A
local D3D11 smoke test passed with a keyed shared BGRA texture, cross-device
copy, asynchronous RGB conversion, and a shared-memory snapshot. The test also
checks that a busy mutex is skipped and the virtual clock advances without
frames. This does not validate
SteamVR interoperability or video on the headset.

Before integration, verify that `Present` avoids blocking under real workloads,
verify graphics adapter selection and shared-texture synchronization, replace
the provisional 72 Hz clock with verified display timing, and establish the pose corresponding to each
composited frame. SteamVR's frame-timing structure contains an application
render pose, but its relationship to the final compositor backbuffer and the
virtual-display frame ID is not established. Identity distortion and per-eye
geometry also require headset validation.

The opt-in `steamvr` video probe reads full-size snapshots, attaches an estimated
capture-time Quest pose, and passes them to NVENC and the encrypted video
transport. A local hardware test passed from a synthetic shared-memory frame
through HEVC encoding, encryption, decryption and FFmpeg decoding. A frame can
exceed the transport record limit; such frames are dropped until fragmentation
is understood. The path remains unverified with a headset and real SteamVR
compositor frames.

The right controller's state float at offset 0x30 is a provisional index
trigger candidate, supported by a controlled squeeze capture. The optional
OpenVR trigger bridge must still be validated in SteamVR and does not imply
that other controls are mapped.
