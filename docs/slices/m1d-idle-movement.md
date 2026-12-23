# M1d: idle movement

Status: built. Checked on Linux: unit tests, a picture of each gesture on the built-in model, and the real app under a
virtual display (gestures started by themselves). Not run on Windows.

## What you can see

She sways very slightly all the time. After a few quiet seconds, and then every 8 to 18 seconds, she makes one of:

| Slot | What she does |
|---|---|
| `idle.look_around` | Turns her head one way, then the other |
| `idle.shift_weight` | Shifts her hips, feet staying put |
| `idle.stretch` | Lifts both arms, leans back, closes her eyes |
| `idle.tilt_head` | Tilts her head with a small smile |

A gesture fades out as soon as she is picked up, poked, spoken to or talking. She does not look around while the
pointer is near her: she watches it instead. While a gesture plays she is drawn at 30 frames a second or more.

## Clips

An animation clip can take over a slot (see `m1e-animation-clips.md`). The code movement is the fallback.
In a browser tab, `?idle=stretch` (and the other names) holds one gesture to look at.
