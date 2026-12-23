# M1c: size, always on top, start with Windows

Status: built. Size checked in the real app on Linux under a virtual display (150% with chat and dragging, 60% after a
restart). The Windows startup code is type-checked only and has never run. "Always on top" being off could not be
checked (the test display has no window manager). Nothing here has been run on Windows.

## What to try on Windows

Chat window → **Settings** → **Her**:

1. **Size** (60% to 150%): drag the slider and let go. She changes size at once and stays where she was.
2. **Always on top**: untick it and bring another window over her. She should go behind it.
3. **Start with Windows**: tick it, then sign out and in. She should appear. Task Manager → Startup apps lists her.

## Notes

- Size changes the screen scale (pixels per meter), not the model, so hair and cloth physics behave as before.
- With "always on top" off, windows can cover her, including one she is sitting on.
- "Start with Windows" is an entry under the user's `Run` registry key, read back each time the panel opens. If you move
  the program to another folder the box shows unticked; tick it again. Untick it before deleting the program.
