# M1e: animation clips

Status: built. Checked on Linux with a tiny generated clip: unit tests on a 1.0 model and the built-in 0.x model, and
the real app under a virtual display. No real clip has been tried yet. Not run on Windows.

## How to use it

1. Chat window → **Settings** → **Animation clips** shows the folder.
2. Put `.vrma` files there, named after the slot, and restart her.

| File | When it plays |
|---|---|
| `idle.stand.vrma` | Loops while she stands |
| `idle.look_around`, `idle.shift_weight`, `idle.stretch`, `idle.tilt_head` | Replaces that gesture; lasts as long as the clip |
| `reaction.pat.vrma` | When she is pleased (a pat) |
| `reaction.poke.vrma` | When poked |
| `reaction.alert.vrma` | When a reminder or timer is due |
| `sit.edge.vrma` | Loops while she sits on a window |
| `held.dangle.vrma` | Loops while you hold her |

A slot without a file keeps the movement made in code. A file that cannot be read is skipped, and the reason is in the
log (`COMPANION_LOG=1`).

## What is taken from a clip

- Bone rotations, and hip movement (except while sitting or held, where the Stage places her).
- Not expressions or eye direction: her face stays driven by what is happening.
- She keeps watching the pointer on top of the clip.
- One-off clips longer than a reaction are cut off when the reaction ends (about 1.6 to 2 seconds for a poke).

## Note on licences

Clips you add are yours to check. Add any that ship with the app to `docs/measurements/asset-ledger.md` first.
