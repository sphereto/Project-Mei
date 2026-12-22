# Slice 5b: her memory is encrypted

Status: built and verified on Linux (unit tests; the real app under a virtual display: taking over the plain file,
losing the key, unlocking with the recovery key). The **Windows data protection code is type-checked and linted but has
never been run**.

## What you can try

1. Start her on the folder you used with 5a. `memory.json` becomes `memory.enc` plus `memory.key`, and what she knew
   is still there.
2. **Memory** → **Show recovery key**. Write it down somewhere other than this computer.
3. To see the locked state: quit, rename `memory.key`, start her. She says she cannot open her memory and offers to
   take the recovery key.

## How it works

- `memory.enc` is sealed with XChaCha20-Poly1305 under a random 256-bit key, with a new nonce on every save.
- `memory.key` is that key protected with the Windows per-user data protection service (ADR-0021).
- If the memory cannot be opened, for any reason, she is **locked**: nothing is learned, nothing is written, the files
  are left as they are. The recovery key unlocks it and protects the key again. **Forget everything** is the other way
  out, and it destroys the old memory.
- The old plain file is removed only after the encrypted one has been read back successfully.

## What it does not protect against

- Other programs running as you: they can ask Windows to unprotect the key just as she does.
- Anyone at your unlocked computer: the Memory panel shows what she knows and, on request, the recovery key.
- What is sent to an AI service, if one is connected.
- Recovery of deleted data from the disk. A damaged old file set aside as `memory.json.bad` stays readable until you
  choose Forget everything.
- On Linux (development only) the key is stored unprotected beside the file, so the encryption protects nothing there.

## Not verified (needs Windows)

That the key is protected and unprotected by Windows, survives a restart and sign-out, and that the panel looks right.
