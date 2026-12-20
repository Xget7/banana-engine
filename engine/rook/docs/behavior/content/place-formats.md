# Place and model formats

Not yet checked against Studio: offline synthetic round trips on 2026-12-18.
Studio reopening is open and is being recorded separately from these findings.

`rook-formats` loads and saves binary (`.rbxl`, `.rbxm`) and XML (`.rbxlx`, `.rbxmx`) files through `rbx_binary` and `rbx_xml`.
The synthetic regression suite is `crates/rook-formats/tests/synthetic_places.rs`, which builds a place in code with no private input and round-trips it through both formats and through the runtime DOM.
`cargo test --offline -p rook-formats` covers the 23 unit tests, the `rbx-test-files` integration tests when those fixtures are present, and the 7 synthetic tests.
`cargo clippy --offline -p rook-formats --all-targets -- -D warnings`, `cargo fmt -p rook-formats -- --check` and the root `npm run check` pass on 2026-12-18.
`cargo xtask roundtrip` reports no differences for the generated `out/be011/synthetic.rbxl`, `synthetic.rbxlx`, `unknown.rbxl` and `unknown.rbxlx` files.

## What the format wrappers normalize

These fixes were found by the synthetic round trips on 2026-12-18.

- **`BasePart.Color` decoding** (`normalize.rs`): both decoders left the serialized `Color3uint8` value in the tree instead of converting it to the canonical `Color3` property type.
  Loading now converts `Color3uint8` values on canonical `Color3` properties back to `Color3`.
  `from_dom` also no longer rewrites `Color3` properties to `Color3uint8`, so the runtime DOM round-trips without a type change.
  Saving still stores `Color3uint8`, so a color that is not an exact 8-bit multiple quantizes and `compare` reports the changed `Color`.

- **XML carriage returns** (`xml.rs`): XML 1.0 normalizes literal `\r` to `\n`, and `xml-rs` classifies whitespace-only character events so `rbx_xml` skips a `&#13;` that stands alone between CDATA pieces.
  Saving XML now writes carriage returns as `&#13;` in text and attributes and splits CDATA sections around the reference.
  Before decoding, `&#13;` references outside CDATA are swapped for an unused private-use character; after decoding, that character is restored to `\r` in instance names, `String` properties, `ContentId`, URI `Content`, `Font` strings and `EnumItem` type names.
  Scripts and string values with CRLF now round-trip byte for byte in XML, including leading CR and text containing `]]>`.

- **Unknown classes** (`normalize.rs`): an unknown class has no reflection descriptors, so both decoders returned its `AttributesSerialize` and `Tags` strings as `BinaryString`, and `rbx_binary` refused to encode a `Variant::Attributes` property on it.
  On load, an unknown class's `AttributesSerialize` and `Tags` strings are parsed into canonical `Attributes` and `Tags` properties when valid.
  On save, a canonical `Attributes` property on an unknown class is written as `AttributesSerialize` in both formats, and attributes on other unknown property names are written as `BinaryString` instead of failing the binary encoder.
  Saving a tree that contains a `Variant::Ref` to an instance outside the saved roots writes nil instead of assigning that reference a new dangling XML referent.

- **Content object references** (`compare.rs`, `normalize.rs`): binary files round-trip `Content::from_referent` values and `compare` matches them by target instance.
  XML has no representation for Content object references; saving one returns `SaveError::Xml` instead of reaching the encoder panic.

- **Comparison rules** (`compare.rs`): `Difference` is re-exported alongside `compare`.
  `MaterialColors` is compared by its 69-byte canonical encoding, since a file always stores all 21 materials and an implicit default equals the stored default.
  `Attributes` is compared by its canonical encoded bytes, since attribute text of type 0x02 is decoded as `BinaryString` and both encode to the same bytes.
  Float tolerance covers `UDim`, `UDim2`, `Ray` and `PhysicalProperties` as well as the all-float types; integer offsets and integer fields in those types stay exact.

## Lossy conversions and deliberate limits

The synthetic suite reports these differences instead of hiding them.

- `Color3` to `Color3uint8` quantization on `BasePart.Color` saves is reported as a changed `Color`.
- Out-of-tree `Ref` properties and external `Content` objects cannot be preserved in the saved tree and are reported as changed or nil references.
- Unknown classes and unknown property names cannot carry all variant types through both formats.
  Binary files read an unknown string property as `BinaryString`; XML reads an unknown `BrickColor` property as `Int32`; attributes and tags on arbitrary unknown property names become `BinaryString`.
  Instance property names that Roblox defines (`Attributes`, `AttributesSerialize`, `Tags`) are preserved as attributes and tags.
- Attribute string values use Roblox attribute type 0x02; `rbx_types` returns them as `BinaryString` and the attribute bytes are preserved.
- Terrain `SmoothGrid` bytes are exact across file load and save.
  Through the runtime DOM, a valid grid is decoded into voxels and re-encoded canonically, so a valid non-canonical encoding can change bytes without changing voxels.
- Binary script bytecode stored as `Source` property type 0x1D is exposed by `compiled_scripts` and is not part of the decoded DOM tree, so saving does not write it back.
- XML text containing NUL or other XML 1.0 forbidden control bytes survives Rook's own XML parser offline, but Studio may reject the file; the synthetic fixture omits those bytes and the Studio condition remains open.
- Shared string values and their deduplication are preserved in both formats.
  XML writes a truncated 16-byte blake3 hash as the MD5 attribute and binary writes zero hash fields in `SSTR`; whether Studio preserves or recomputes those hashes is still unobserved.

The legacy XML upgrade and binary retyping passes are unchanged; their reports stay in [legacy XML](legacy-xml.md) and `rook-formats::Loaded::legacy` / `retype.rs`.

## Studio verification fixture

`out/be011/` holds deterministic synthetic places generated with:

```sh
cd engine/rook
cargo test --offline -p rook-formats --test synthetic_places -- --ignored write_studio_fixture
```

`EXPECTED.md` lists the file hashes, hierarchy, values, lossy cases and Studio checks.
`verify.luau` is a command-bar check for the core place.
The core place covers references (including a forward reference), all attribute value kinds, three scripts with CRLF and unicode text, terrain voxels and material colors, shared strings and `NetAssetRef`, modern types (`Font`, `Content`, `ContentId`, `UniqueId`, `SecurityCapabilities`, `MaterialColors`, `PhysicalProperties`, `OptionalCFrame`, integer and float 64-bit values, sequences, `Rect`, `UDim2`, `Vector2`, `Vector3int16`, axes and faces), and known hierarchy.
A separate `unknown.rbxlx` and `unknown.rbxl` pair adds the unknown class with its attributes, tags and references.
Studio reopening of all four files, the unknown class behavior and the shared-string hash behavior remain open.
