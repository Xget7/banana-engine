# Place and model formats

Not yet checked against Studio: offline synthetic round trips on 2026-12-18.
Studio reopening is open and is being recorded separately from these findings.

`rook-formats` loads and saves binary (`.rbxl`, `.rbxm`) and XML (`.rbxlx`, `.rbxmx`) files through `rbx_binary` and `rbx_xml`.
The synthetic regression suite is `crates/rook-formats/tests/synthetic_places.rs`, which builds a place in code with no private input and round-trips it through both formats and through the runtime DOM.
`cargo test --offline -p rook-formats` covers the 25 unit tests, the 10 synthetic tests, the 6 content map tests and the ignored Studio fixture writer without external data.
The three `rbx-test-files` integration tests are ignored by default when `fixtures/rbx-test-files` is absent, present default-checkout fixtures are checked by `present_fixtures_are_checked`, and explicit opt-in with `-- --ignored` or `ROOK_RBX_TEST_FILES` fails when fixtures are unavailable.
`cargo clippy --offline -p rook-formats --all-targets -- -D warnings`, `cargo fmt -p rook-formats -- --check` and the root `npm run check` pass on 2026-12-18.
`cargo xtask roundtrip` reports no differences for the generated `out/be011/synthetic.rbxl`, `synthetic.rbxlx`, `unknown.rbxl` and `unknown.rbxlx` files.

## What the format wrappers normalize

These fixes were found by the synthetic round trips on 2026-12-18.

- **`BasePart.Color` decoding** (`normalize.rs`): both decoders left the serialized `Color3uint8` value in the tree instead of converting it to the canonical `Color3` property type.
  Loading now converts `Color3uint8` values on canonical `Color3` properties back to `Color3`.
  `from_dom` also no longer rewrites `Color3` properties to `Color3uint8`, so the runtime DOM round-trips without a type change.
  Saving still stores `Color3uint8`, so a color that is not an exact 8-bit multiple quantizes and `compare` reports the changed `Color`.

- **XML text** (`xml.rs`): Studio 0.751.0.7511598 reads only the first CDATA section of a property, so a split text opens cut there; escaped text (`&#13;`, `&#xD;`, `]]&gt;`, `&#16;`) and leading or trailing blank lines are read whole (observed, sets `rt-text-xml` and `rt-control-xml`).
  Rook intentionally reads consecutive CDATA sections in full, although Studio reads just the first, to preserve the scripts of older saves that split them (accepted exception for BE-011).
  Saving keeps a single CDATA section, and writes a text escaped, with no CDATA, when it holds a carriage return, another control character or `]]>`.
  Studio keeps a carriage return written literally inside CDATA or in text that holds anything but blanks, so loading keeps it in `string` and `ProtectedString` values.
  A text that is one CR LF reads empty, and a CR LF before or after a CDATA section is dropped (observed, Studio 0.751.0.7511598).
  Literal spaces, tabs, a lone LF or a lone CR also read empty, spaces and CR LF inside CDATA are kept, and blanks written as references (`&#10;`, `&#32;&#32;`) are kept (observed).
  Tab, LF, CR, CR LF, hexadecimal space and mixed blank references, and literal CR LF around a reference, read the same in Studio from the input and from Rook's export (observed).
  `&#32;` before a CDATA section holding `a` differs: Studio reads only the space, while Rook loads the space and `a`, and Studio reads both from Rook's export (observed).
  Studio writes each byte of a non-ASCII character as its own decimal reference (`&#195;&#169;` for `é`) and reads hexadecimal ones the same way, alone or mixed with decimal ones, so loading joins consecutive references from 128 to 255 that form UTF-8 (observed).
  Loading differs from Studio where Studio loses text or holds bytes that are not UTF-8, which a Rook string cannot hold (observed for each):
  - A higher reference stays its code point. Studio keeps its low byte, so `&#9786;` reads as `:`, and the text ends at `&#256;` or `&#128512;`.
  - A byte reference that forms no UTF-8 stays the code point of that number: a lone `&#233;`, `&#128;` or `&#195;`, overlong `&#192;&#175;`, surrogate `&#237;&#160;&#128;` and a character split by literal text. Studio keeps the raw bytes.
  - `&#239;&#191;&#190;` and `&#239;&#191;&#191;` are U+FFFE and U+FFFF, as Studio reads them in element text (observed).
    Rook reads them the same way in attributes, which hold class and property names.
  Files saved with split sections load whole.

- **Generated meshes** (`normalize.rs`): a `rbxrookgenerated://N` reference names a mesh held by the process that made it, and every process counts from 1, so a loaded file's reference took whichever mesh got that number.
  Loading XML or binary empties such a `Content` value, including one an old `MeshId` property becomes, and keeps every other value, including a string that holds the same text.
  A `SerializationService` buffer carries the geometry itself (`generated.rs`): each `MeshPart` that draws a generated mesh names `rbxrookgenerated://buffer` and holds the vertices and triangles in a `RookGeneratedMesh` shared string, stored once for parts that share a mesh. A buffer with no generated mesh is written as before.
  `DeserializeInstancesAsync` stores that geometry as a new mesh, so a buffer read after its parts are destroyed, or by another process, has the same shape and collision. It empties every other generated reference, so a number never takes an unrelated mesh.
  A buffer written before this holds only the number, so its parts read back with no mesh, and a Rook build from before this reads a new buffer the same way. Collision, which `PhysicalConfigData` carries, is unchanged in both.
  A mesh stays empty, without an error, when its data is cut off, carries trailing bytes, is a later version, or holds a non-finite position or a triangle that does not name three different vertices.
  A buffer holds at most 600,000 vertices and 200,000 triangles over its distinct meshes, parts sharing one or holding equal geometry counted once. Past that, `SerializeInstancesAsync` raises `SerializationService: binary encode failed: generated meshes hold more than 600000 vertices or 200000 triangles` instead of writing a buffer that would lose meshes, and `DeserializeInstancesAsync` raises the `binary decode failed` form and makes nothing. The refusal and the numbers are Rook's own; whether Studio limits this is not measured.
  A part whose own mesh is no longer held is written without one, with no error.
  Studio gave two `FragmentAsync` pieces the same size, position and downward ray hits before serializing, after destroying them and from a copy of the buffer (measured in the command bar, two identical runs, `out/be572-ids/studio-probe/`). What Studio draws for a read piece was not measured.

- **Unknown classes** (`normalize.rs`): an unknown class has no reflection descriptors, so both decoders returned its `AttributesSerialize` and `Tags` strings as `BinaryString`, and `rbx_binary` refused to encode a `Variant::Attributes` property on it.
  On load, an unknown class's `AttributesSerialize` and `Tags` strings are parsed into canonical `Attributes` and `Tags` properties when valid.
  On save, a canonical `Attributes` property on an unknown class is written as `AttributesSerialize` in both formats, and attributes on other unknown property names are written as `BinaryString` instead of failing the binary encoder.
  Saving a tree that contains a `Variant::Ref` to an instance outside the saved roots writes nil instead of assigning that reference a new dangling XML referent.
  A place that is only opened keeps these instances, their children and the references to them, so saving it loses nothing.
  Starting its server takes each one out of the playing world with everything inside it, before physics, scripts and replication, and references to what left read nil, except as below.
  Studio leaves the same instances out (saved captures `rt-unknown-bin` and `rt-unknown-xml`).
  An instance that a remaining `Content` property holds as an object stays readable on the server with no parent, and attributes and `ObjectValue.Value` holding it still reach it.
  Other references to the left out instances read nil (Studio 0.751.0.7511605).
  Reference properties of other classes were not measured and read nil.
  A `Content` object that points at the unknown class itself reads none, as in Studio.
  A `Script` held this way stays readable and does not run when play starts, enabled or not, as in Studio.
  Enabling it during play does not run it either, as in Studio.
  Giving it a parent in the game runs it there, as in Studio (0.751.0.7511605).
  A `ModuleScript` held this way stays readable too (Studio 0.751.0.7511605); requiring one was not measured.
  `LocalScript` was not measured, and Rook clears a `Content` object that points at one.
  The client reads all of them as nil and the content as none, because a `Content` object never replicates, even when its target does.

- **Content object references** (`compare.rs`, `normalize.rs`, `convert.rs`): binary files round-trip `Content::from_referent` values and `compare` matches them by target instance.
  XML has no representation for Content object references; saving one returns `SaveError::Xml` instead of reaching the encoder panic.
  Runtime DOM conversion maps Content object references between file referents and Rook instance handles in both directions, including unknown-class properties.

- **Shared string properties** (`normalize.rs`): a tree built at runtime holds the bytes of a union's `PhysicalConfigData` as `BinaryString`, and `rbx_binary` refused the whole place.
  Saving writes bytes held for any property the database types as `SharedString` as a shared string, in both formats.

- **Binary text that is not UTF-8** (`binary_types.rs`): `rbx_binary` 3.0.1 loads a `Name` or string property holding such bytes with U+FFFD in their place.
  Loading lists each one in `Loaded::skipped` with its stored bytes, its instance and the type `invalid UTF-8`.
  `Loaded::save` writes the stored bytes back to binary while the text still reads as loaded.
  Where it cannot, as in every XML export, it writes U+FFFD and lists the value in `Saved::replaced`; `xtask roundtrip` warns for each one and does not fail for it.
  In a running world, `from_dom_keeping` and `save_keeping` preserve the bytes on the instance and its clones.
  Calling `save` or `save_with_report` on a bare tree discards that information.
  `BinaryString` properties, attribute strings and unknown properties keep their bytes and are not listed.

- **Terrain content maps** (`property_types.rs`): Studio 0.751.0.7511598 saves `Terrain.VoxelGridAssetContentMap` in XML as an `AssetContentMap` element, a type `rbx_xml` 3.0.1 skips.
  Loading XML now keeps its text as a `String` value, the runtime DOM carries it as an unknown property, and saving XML writes the `AssetContentMap` element again.
  Rook does not interpret the text.
  Both captured Studio files hold the empty list `[]`; the non-empty values in `tests/content_map.rs` are synthetic.

- **Terrain content maps in binary** (`binary_types.rs`): one installed file stores the property, the Roblox player's `ExtraContent/places/Mobile.rbxl` (SHA-256 `f5e8cd9d4f9b317c135785af2c477311a21dea4823618cb535b00ff40ac44f79`).
  Its `PROP` chunk has type id `0x23`, one `Terrain` and the value bytes `02 00 00 00 00 00 00 00 00`.
  Its `SmoothGrid` is `01 05`, a header with no voxels.
  The other 238 binary files in the Studio 0.751.0.7511598 and player installations do not have the property.
  `rbx_binary` 3.0.1 skips type `0x23`.
  Loading now keeps the value bytes as a `BinaryString`, the runtime DOM carries them, and saving binary writes the observed bytes back under type `0x23`.
  A Studio 0.751.0.7511598 save of one filled place in both formats (2026-12-26) holds the same 1526 `SmoothGrid` bytes in each, the XML text `[]` and those nine binary bytes.
  Rook converts the observed bytes and the exact XML text `[]` in either direction only with a single Terrain whose `SmoothGrid` starts `01 05`.
  Non-empty maps have no observed binary form.

- **Binary transforms** (`transforms.rs`): Rook keeps the full matrix when a compact rotation id would change any bit in a CFrame or optional CFrame property.
  On 2026-12-21, an independent decoder found that all 1,146 transforms in the binary round trip of `Mobile.rbxl` matched.
  This check excludes transforms embedded in attributes.

- **Attribute transforms** (`transforms.rs`): `rbx_types` writes a near-axis CFrame attribute as a compact rotation id and drops the small terms.
  Rook writes the full matrix for those in binary and XML, and files without one keep the same bytes.
  Synthetic tests cover this, and no Studio file with such an attribute has been compared.

- **Comparison rules** (`compare.rs`): `Difference` is re-exported alongside `compare`.
  `MaterialColors` is compared by its 69-byte canonical encoding, since a file always stores all 21 materials and an implicit default equals the stored default.
  `Attributes` is compared by its canonical encoded bytes, since attribute text of type 0x02 is decoded as `BinaryString` and both encode to the same bytes.
  Its CFrame values are also compared like CFrame properties, because the encoded bytes hide the small terms of a near-axis rotation.
  Float tolerance covers `UDim`, `UDim2`, `Ray` and `PhysicalProperties` as well as the all-float types; integer offsets and integer fields in those types stay exact.

## Lossy conversions and deliberate limits

The synthetic suite reports these differences instead of hiding them.

- `Color3` to `Color3uint8` quantization on `BasePart.Color` saves is reported as a changed `Color`.
- Out-of-tree `Ref` properties and external `Content` objects cannot be preserved in the saved tree and are reported as changed or nil references.
- `save_with_report` returns the bytes and each content map it left out, with its referent, class, property and value.
  `save` returns an error naming the first omitted property if the report contains any omissions.
  An attribute a file can't hold is left out on its own: the report names it and the instance's full name, and the other attributes are written.
  In XML this includes an instance reference.
  The table below describes `save_with_report`.
  The report covers content maps and attributes; `compare` finds the other losses listed here.
- The layout of a populated binary content map has not been observed.
  | Value in the tree | Saved as XML | Saved as binary |
  | --- | --- | --- |
  | Empty XML map | Kept | Converted under the conditions above, otherwise omitted and reported |
  | Populated XML text | Kept | `SaveError::Binary` |
  | The observed binary bytes | Converted beside the observed empty grid, otherwise omitted and reported | Kept, or left out and reported when the tree has several `Terrain` instances |
  | Any other binary bytes | `SaveError::Xml` | `SaveError::Binary` |
- A property whose stored type the decoder cannot read is left out of the tree and listed in `Loaded::skipped` with its class, property, type and stored bytes.
  For an unqualified XML property with only a `name` attribute, Rook keeps the inner XML with the instance, including through cloning.
  `Loaded::save` and the runtime pair `from_dom_keeping` and `save_keeping` restore it to XML while the instance exists and no readable property replaces it.
  Rook does not interpret or remap references inside opaque values.
  `Saved::unwritten` lists values the output cannot carry, including XML properties exported to binary.
  `SerializeInstancesAsync` warns about those omissions.
  A binary entry holds the values of every instance of the class, and its type is the id, such as `0x24`.
  Rook cannot split an unknown binary column among instances or restore it after edits.
  Loading warns about these columns and about XML properties it cannot associate with an instance.
  A binary content map is listed there too when the file has several `Terrain` instances or repeats the property.
  Script bytecode, type `0x1D`, is not listed because `compiled_scripts` reads it.
- Unknown classes and unknown property names cannot carry all variant types through both formats.
  Binary files read an unknown string property as `BinaryString`; XML reads an unknown `BrickColor` property as `Int32`; attributes and tags on arbitrary unknown property names become `BinaryString`.
  Instance property names that Roblox defines (`Attributes`, `AttributesSerialize`, `Tags`) are preserved as attributes and tags.
- **Instance references in attributes** (`attribute_refs.rs`): a binary file holds one as attribute type 0x25 followed by the target's referent in that file as a little-endian `i32`, with -1 for an empty handle or a target outside the file (Studio model bytes from `SerializeInstancesAsync`, version 0.751.0.7511598).
  `rbx_types` rejects the whole attribute blob on this type, so Rook reads and writes it.
  The captured referents equal the instances' preorder positions, so the captures alone don't tell which of the two Studio reads.
  An XML file carries the same blob, but what its number refers to isn't known: Studio itself loads such a reference as nil and keeps the other attributes.
  Rook does the same and records `Attributes.<name>` in the load's skipped properties.
  A blob Rook can't read is kept as it is and recorded there too.
- Attribute string values use Roblox attribute type 0x02; `rbx_types` returns them as `BinaryString` and the attribute bytes are preserved.
- Terrain `SmoothGrid` bytes are exact across file load and save.
  Through the runtime DOM, a valid grid is decoded into voxels and re-encoded canonically, so a valid non-canonical encoding can change bytes without changing voxels.
- Binary script bytecode stored as `Source` property type 0x1D is exposed by `compiled_scripts` and is not part of the decoded DOM tree, so saving does not write it back.
- **XML control characters** (`xml.rs`): XML 1.0 forbids the control characters other than tab, line feed and carriage return, and `rbx_xml` wrote them literally, so Rook could not load a place it had saved (an installed `ServerCoreScripts.rbxm` holds U+0010).
  Saving writes each as a character reference, which Studio reads (observed for U+0010), and loading keeps them.
  XML saving writes U+FFFE and U+FFFF as three byte references, which Studio and Rook read back (Studio's own writing of them is not measured).
  Studio cuts a value at `&#0;` (observed), so XML saving writes U+FFFD for U+0000 in instance, class and property names and in string, content and font text, and lists each in `Saved::replaced`.
  A property whose new name is taken gets one more U+FFFD, so both values are saved.
  Class and property names holding other control characters, U+FFFE or U+FFFF load back unchanged; Studio was not measured on them.
  `save` returns the bytes alone, without that list.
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

## Round-trip notes

- The empty terrain content map reads `[]` in XML and nine bytes in binary; a round-trip comparison treats the two as equal.
- An XML `float` holding a whole number on an integer property loads as that integer, so the place saves as binary.
  Studio 0.751.0.7511605 reads a `float` of 7 on `SpawnLocation.Duration` as 7 when it opens the file (measured, `close91/reopen94`).
- In Play, a reference attribute that pointed into an unknown-class subtree reads as a handle to nil; the saved document keeps the reference.
