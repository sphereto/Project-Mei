# M1a: she stays put

Status: built and verified on Linux (unit tests; the real app under a virtual display: drag into the air, restart,
turn gravity on). Not run on Windows.

## What you can try

1. Start her. She stands and stays; she no longer walks, rests or sleeps on her own.
2. Drag her anywhere. She dips, springs back and stays there, also after a restart.
3. Drag her past a side of the screen: she hides at that height, and peeks when the pointer comes near.
4. Chat window → **Settings** → tick **Fall to the taskbar or windows when I let go**. She drops, and dragging onto a
   title bar makes her sit on it.
5. **Settings** → **Discontinued** → **Life simulation** brings the old behaviour back (it implies gravity).

## Notes

- Pats, pokes and chat work wherever she is. Poking her repeatedly no longer makes her run away.
- With the switch on, sitting on a window is restored after a restart only while that window still exists.
- Saved settings: `gravity` and `lifeSimulation` in `settings.json`. For development: `COMPANION_GRAVITY=on`,
  `COMPANION_LIFE=on`.
