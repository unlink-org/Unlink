# OpenVR head-pose milestone

The prototype can forward the Quest head pose from the existing stream
control connection to the SteamVR driver through UDP on IPv4 loopback port
29731. This is local, unencrypted prototype IPC and is not a trust boundary.
Only the head pose is forwarded; controllers, haptics and frame delivery are
not part of this milestone.

Packets carry a session identifier, sequence, PC monotonic sample timestamp,
quaternion in x/y/z/w order, and position in metres. The bridge converts the
Quest timestamp using the measured control-channel clock offset. The driver
validates packet shape, quaternion, finite values and timestamp freshness;
it rejects repeated or out-of-order samples within a session and marks the
device disconnected after 500 ms without valid updates. The current direct
coordinate mapping assumes both systems use the same axes; it must be
checked on a real Quest before treating it as verified.

To test, start SteamVR with the Unlink driver installed, then in PowerShell:

```powershell
Set-Location '<project-root>'
$env:UNLINK_OPENVR_POSE = '1'
$env:UNLINK_TEST_VIDEO = '0'
python -B -u .\scratch\split_server.py
```

Pair and launch from the headset. The server should log
`OPENVR pose_bridge=publishing` and the SteamVR server should log
`Unlink pose bridge receiving tracking`. Check SteamVR's device status while
turning and translating the headset, then stop the server and verify the
driver times out. No image is sent by this test.

Validation on 2026-12-05: SteamVR logged receipt of Quest poses; a background
OpenVR client observed 150 connected, valid raw-pose samples while the user
moved the headset, with up to 0.538 m translation and 131.6 degrees rotation.
SteamVR also logged a pose timeout after a prior stream ended. Axis signs,
absolute floor origin, and reconnect are not yet verified.
In a later run the user reported the test scene and controller markers were
visible with CBR encoding. Those markers are not SteamVR controller devices.
The user observed that the cube followed head translation. A local regression
test showed the synthetic renderer subtracted translation in the wrong
direction; the correction still needs headset confirmation.

The optional `pose_probe` build target samples the SteamVR raw HMD pose for
15 seconds without starting SteamVR. It reports movement magnitudes rather
than logging the user's positions. Set `UNLINK_OPENVR_DLL` to the OpenVR
client DLL if SteamVR is installed outside the default location.

SteamVR maintains seated and standing origins separately from the Quest's
boundary. OpenVR supports driver-provided chaperone data and a universe ID,
but this prototype has not yet obtained the Quest's floor transform or
boundary geometry. Do not invent play-space dimensions or replace the
headset's boundary to dismiss the setup prompt.
