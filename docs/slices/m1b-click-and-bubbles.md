# M1b: click to chat, speech bubbles

Status: built and verified on Linux (unit tests; the real app under a virtual display: double-click opens the chat,
the bubble appears on her left and, at the left screen edge, on her right; a long reply wraps, in a browser render).
Not run on Windows.

## What you can try

1. Double-click her. The chat window opens. A single click is still a poke (so the double-click's first click pokes).
2. Say something. Her reply appears in a bubble beside her head, pointing at her.
3. Drag her to a side of the screen and say something again. The bubble moves to the side that has room.

## Notes

- A double-click is two clicks within 0.4 s and 24 px, timed by when they happened, so a slow frame cannot break it.
- The bubble is drawn in the 3D scene and cannot be clicked. It fades by itself.
