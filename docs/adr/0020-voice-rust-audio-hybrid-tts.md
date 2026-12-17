# ADR-0020: Voice: Rust audio, hybrid TTS, staged input modes
Status: Accepted (hybrid TTS, English default); Accepted (by default) (details)
Date: 2026-12-16
Supersedes / Related: v0.3 section 11.4-11.5

## Context
Cloud TTS is acceptable, with local TTS used if the device can handle it. English by default. The reference laptop is a 15 W dual-core.

## Decision
Audio capture, playback, the audio clock and the speech timeline live in Rust. **TTS is hybrid:** a capability probe synthesizes a test sentence with the local engine and measures speed against audio length and memory use; if it stays comfortably ahead of real time local TTS is recommended, otherwise cloud. The user can override; the fallback chain is preferred, then the other, then text only. **STT** defaults to local (English-only models first); cloud STT is a separate consent. **Input modes are staged by risk:** push-to-talk, then wake word, then continuous listening, each with indicators, a hard mute that closes the device stream, and the panic hotkey. Half-duplex while she speaks. Cloud speech counts against the spend cap.

## Consequences
Works on weak and strong machines. Wake-word approach and idle cost are decided by spike S10 on battery and AC; default voice by listening tests (S15).

## Alternatives
Cloud only; local only.

## Revisit when
S10 or S15 results, or unreliable probe results.
