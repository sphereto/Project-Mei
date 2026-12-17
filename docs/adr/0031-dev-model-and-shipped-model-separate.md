# ADR-0031: Development model and shipped model are separate
Status: Accepted
Date: 2026-12-16
Supersedes / Related: ADR-0022, ADR-0026

## Context
The development test model is a free-download third-party character model. Its terms (summarized from its product page, not legal advice): personal and non-commercial use and modification allowed; redistribution of the data, commercial use, uses that significantly damage the character's image, uses against public order, and defamatory, political or religious uses prohibited; the latest terms take precedence. The project is personal only for now and bundles no assets.

## Decision
The model is a **local development asset**. It stays in `assets-local/` (git-ignored), is never committed, never uploaded to GitHub, CI artifacts or cloud storage, and is recorded only in the asset ledger (name, hash, source, license summary). The engine, default profile and default animations are model-agnostic. Before any public release, the default shipped character must be a model the project has the right to redistribute. Do not publish clips that show the model saying content that could damage the character's image. Do not imitate or clone the character's voice.

## Consequences
Development is unblocked now. A replacement default model is a later art task; animations authored now must retarget to it (VRM humanoid retargeting).

## Alternatives
Commit the model; use only a placeholder model.

## Revisit when
You decide to publish, or obtain written permission covering distribution.
