# VRM model readiness checklist

Use for any model, including the development model. Third-party models: read and record the license first
(ADR-0031). Never commit models.

## Report to collect (Blender with the VRM add-on)

1. VRM version (0.x or 1.0) and the meta and license fields (author, avatar permissions, commercial use,
   redistribution).
2. Triangle count of the VRM (Statistics overlay), number of materials, largest texture sizes.
3. Number of spring-bone joints and colliders.
4. Names of the expression presets that are set, and which custom shape keys exist.
5. Shader family of the materials (MToon or something else).
6. Humanoid bones present (required, plus neck, eyes, fingers).

## Targets

| Item | Low-end target (reference laptop) | Standard ceiling |
|---|---|---|
| Triangles | About 25k to 40k | 70k |
| Materials | At most 8 | 12 (hard cap 16) |
| Texture memory (decoded) | At most about 64 MB | 96 MB |
| Spring-bone joints | At most about 64 | 128 |
| Colliders | At most about 16 | 24 |
| Skinned meshes | One, merged | One preferred |
| MToon outlines | Optional; they add a render pass | Allowed |

## If the model is heavy

You may make a local low-poly variant (check the license allows modification): remove props you do not use,
merge materials, reduce texture sizes, decimate hair and clothing carefully, trim unused shape keys, reduce
spring-bone joints. Keep the variant local too. A pack may list such variants for the Potato and Low
graphics presets (ADR-0033).

## VRM 0.x

The development model may be VRM 0.x (ADR-0034). Packs require 1.0. Convert by importing with the VRM add-on
and exporting 1.0, then check humanoid, expressions (0.x Joy, Angry, Sorrow, Fun, A, I, U, E, O, Blink map to
happy, angry, sad, relaxed, aa, ih, ou, ee, oh, blink; surprised needs a shape-key mapping), spring bones and
materials in three-vrm.
