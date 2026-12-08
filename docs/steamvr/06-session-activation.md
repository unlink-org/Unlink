# Experimental SteamVR session activation

SteamVR should not select Unlink merely because its driver is installed. The
manifest disables `alwaysActivate`, and the provider registers its redirect,
headset and controllers only when the Python server signals an established
Quest stream and no other connected HMD is reported at driver initialization.
The session marker is a local named event held for the lifetime of the stream;
it is reset and closed on disconnect. The driver does not watch for a later
session after it has initialized, so restart SteamVR after the Quest stream is
ready. This conservative startup order is experimental and must be verified
with both another headset and an Unlink session.

The right controller's offset 0x30 is a touch/proximity signal, not a squeeze.
In a controlled headset test, analog squeeze at offset 0x34 rose from zero to
one and the flags at offset 0x08 distinguished touch (0x08) and press (0x40).
The bridge publishes those separately as SteamVR touch, analog value and click.
This mapping still needs a live SteamVR input check. Set `UNLINK_TRIGGER_PROBE=1`
for bounded diagnostic output. The left trigger and other inputs are not mapped.
