# Controller input research

The headset-to-PC topic 0x23 includes a Cap'n Proto root with two data words
and one pointer. In a captured two-controller message, that pointer references
a composite list of two entries with eight data words each; the first byte
identifies the same controller IDs used by the pose stream. This makes it a
candidate source of button and analog state, but field meanings are not yet
verified.

The Python prototype has an opt-in `UNLINK_INPUT_DIAGNOSTICS=1` mode that
prints bounded changes to those entries. Controlled single-input tests are
needed to establish which bytes correspond to trigger, grip, thumbstick and
buttons before publishing them as OpenVR input components. The diagnostic
does not modify the headset or create files.
