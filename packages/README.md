# packages/

TypeScript packages (pnpm workspace). Today: `stage/`, the renderer (three.js, VRM, gaze, blink, presets, hit-map).
Later: `companion` (UI) and generated IPC types (ADR-0005; do not hand-edit those).

```
pnpm install
pnpm web:check    # typecheck, unit tests, production build
pnpm web:dev      # renderer in a browser tab: http://localhost:1420/?debug=1
```

`stage/test-fixtures/make_test_vrm.py` regenerates the tiny synthetic VRM used by the loader tests.
