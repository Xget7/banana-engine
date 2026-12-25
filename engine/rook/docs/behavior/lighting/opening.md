# Opening an older place

Measured in Studio 0.751 on 2026-12-24, by opening a place that holds only a Workspace and a Lighting, with the properties under test written in the file, and reading Lighting from the command bar (Confirmed, except where noted).

Studio changes a place's Lighting once, as it opens the file, to the one lighting system it has now.
`Lighting.Technology` in the file decides how.

## Style and quality

| Saved `Technology` | `LightingStyle` | `PrioritizeLightingQuality` |
| --- | --- | --- |
| None, or 2 (Compatibility) | Soft | off |
| 0 or 1 (Voxel) | Soft | off |
| 3 (ShadowMap) | Soft | on |
| 4 (Future) | Realistic | on |

- The file's own values of these two properties are ignored, unless Lighting has the attribute `RBX_LightingTechnologyUnifiedMigration`.
  With it they are kept, and one the file leaves out reads Realistic, or on.
- Studio then sets that attribute.

## The Compatibility look

A file with no `Technology`, or with 2, also gets the look of the old Compatibility lighting.
No attribute prevents it, `RBX_LightingCompatibilityMigrated` included.

- The first `ColorGradingEffect` gets `TonemapperPreset` Retro.
  Without one, Studio adds one named `ColorGrading`.
- Without a `BloomEffect`, Studio adds one named `Bloom`, with `Intensity` 0, `Size` 24 and `Threshold` 0.95.
- `ExposureCompensation` becomes 0.
- `Brightness` changes by the table below.
- The old values stay in the attributes `RBX_BackupBrightness` and `RBX_BackupExposureCompensation`.
- `Ambient`, `OutdoorAmbient`, `ShadowSoftness` and both environment scales keep their values, and none of them changes the new `Brightness`, nor does the hour.

| Saved `Brightness` | New `Brightness` |
| --- | --- |
| 0 to just under 0.5 | 1.44611 times the old one |
| 0.5 to 0.65 | 0.5606 |
| 0.7 to 0.96 | 1.4115 |
| 1 to 1.1 | 1.9812 |
| 1.15 and 1.2 | 2.3627 |
| 1.24 to 1.3 | 2.6180 |
| 1.4 | 2.7890 |
| 1.5 | 2.9801 |
| 1.6 | 3.0314 |
| 1.75 | 3.1144 |
| 1.9 | 3.1290 |
| 1.99 to 2.01 | 3.1334 |
| 2.1 | 3.1347 |
| 2.25 | 3.1352 |
| 2.5 to 10 | 3.1353 |

It runs in steps, and drops at 0.5; where one step ends between two measured values is not known.

## In Rook

`DataModel::load_place` makes the same change (`rook-engine/src/unified_lighting.rs`), so the renderer reads only `LightingStyle` and `PrioritizeLightingQuality`.
`Brightness` between two rows of the table is a straight line between them (Approximation).

**One difference is deliberate.**
A file with no `Technology` and no attribute that does save `LightingStyle` or `PrioritizeLightingQuality` keeps its look in Rook, where Studio makes it Soft with the Retro curve.
Only tools other than Studio write such a file, Banana's older worlds among them, and their authors chose that look.

Every place opened in Rook leaves with the attribute and with `Technology` 1, as Studio saves its own.
Studio then keeps its `LightingStyle`, its quality, its `Brightness` and its tone curve.
