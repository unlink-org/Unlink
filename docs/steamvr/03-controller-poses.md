# OpenVR controller pose milestone

The prototype registers two controller devices alongside the Unlink HMD.
The Python server forwards the two controller pose IDs from the existing Quest
tracking messages over the local loopback pose bridge. The driver checks packet
shape, timestamp freshness, quaternion, and per-device ordering, then reports
valid poses to SteamVR. A controller is marked disconnected when its pose
updates stop.

Quest pose ID 0 is assigned the left role and ID 1 the right role. This
handedness was confirmed with one-at-a-time physical controller movement.
The absolute orientation axes remain to be verified.
No button, trigger, thumbstick, hand skeleton or haptic components are
implemented in this milestone.

Run the head-pose test in 02-head-pose.md with both controllers active.
Confirm both devices appear in SteamVR and move each controller separately.
Verify left/right assignment and orientation before implementing inputs.

Validation on 2026-12-05: SteamVR activated both controller devices and
logged tracking from both IDs. A 15-second OpenVR raw-pose probe observed
133 connected and valid samples for each controller and movement of both
devices. This verifies that two changing controller poses reach SteamVR.
In separate controlled 15-second tests, moving the physical left controller
changed the left-role rotation by 159.3 degrees while the right changed by
0.4 degrees; moving the physical right changed the right-role rotation by
148.7 degrees while the left changed by 0.8 degrees. The roles are confirmed,
but absolute orientation axes are not yet confirmed.
