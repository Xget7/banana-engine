# Encoding

Checked against Studio 0.748 on 2026-11-22.

EncodingService's Base64, hashing and Zstandard methods (creator-docs
EncodingService), as Rook's `rook_lua::api::methods::encoding` implements
them.
Every method takes a `buffer` and returns a new one, except
`ComputeStringHash`, which takes and returns a string.

- `Base64Encode` uses the standard alphabet with padding. `Base64Decode`
  requires the padding and refuses whitespace and the URL-safe alphabet,
  all with `Base64Decode: input is not a base64 string`; an empty buffer
  decodes to an empty one.
- `ComputeBufferHash` returns the digest as a buffer and
  `ComputeStringHash` as a string, both raw bytes, not hex text:
  `HashAlgorithm`'s Blake2b (BLAKE2b-256) and Blake3 are 32 bytes, Md5 16,
  Sha1 20 and Sha256 32.
  A string is hashed byte for byte, since Luau
  strings hold arbitrary bytes; a number casts like `tostring`
  (Inference).
  The digest comes from the RustCrypto crates, never from
  Rook's own crypto.
- The `HashAlgorithm` argument must be given.
  Inference, unmeasured in
  Studio: its errors are the `CompressionAlgorithm` ones, from the same
  reflection cast: `Argument 2 missing or nil`, `Unable to cast string to
  HashAlgorithm`, `Unable to cast double to HashAlgorithm`, and another
  enum's item `Unable to cast CompressionAlgorithm to HashAlgorithm`.
- `CompressBuffer` writes a zstd frame that records its size, so
  `GetDecompressedBufferSize` reads it back (250 bytes of text packed to 21
  in Studio). Levels from -7 to 22 compress, a fraction too (Inference:
  it's truncated); -8, 23, NaN and infinity raise `CompressBuffer:
  unsupported compression level for Zstd`. The default level is 1, as the
  API dump gives it.
- `DecompressBuffer` given something that isn't a zstd frame, or an empty
  buffer, raises `DecompressBuffer: decompression failed - Unspecified
  error code`; `GetDecompressedBufferSize` returns nil for both. Rook also
  refuses a frame that would decompress past Luau's largest buffer, 1 GiB.
- The `CompressionAlgorithm` argument must be given: without it a call is
  `Argument 2 missing or nil`, and a string that names no item is `Unable
  to cast string to CompressionAlgorithm`.
- A string in place of the buffer is `Argument 1 missing or nil`, like a
  missing one.

## 2026-12-19 review

Rook-side checks, not new Studio observations:

- Base64 is covered by the RFC 4648 vectors, binary zeros, every byte
  value, empty input and malformed input: bad length, missing or wrong
  padding, whitespace, the URL-safe alphabet and trailing data.
- `CompressBuffer` of an empty buffer writes a frame whose size is 0, and
  `DecompressBuffer` returns an empty buffer for it.
  4096 zero bytes
  round-trip.
  A truncated frame keeps its header size (500 in the test)
  while `DecompressBuffer` still fails.
- `GetDecompressedBufferSize` returns nil when the frame header records
  more than 1 GiB, and `DecompressBuffer` refuses such a frame before
  decoding it.
  The decoder's window is capped at 1 GiB too.
- `ComputeBufferHash` and `ComputeStringHash` were still unimplemented here:
  they raised `EncodingService:ComputeBufferHash is not implemented in Rook
  yet`.
  The hashing review below covers them.

## 2026-12-19 hashing review

Rook-side checks, not new Studio observations:

- Reproduced first: both methods raised `EncodingService:<name> is not
  implemented in Rook yet`, and all five `HashAlgorithm` items already
  resolved from the API database: Blake2b, Blake3, Md5, Sha1, Sha256.
- Access (Creator Hub): `EncodingService` is a `NotCreatable` service, and
  both methods have `Security: None` and `Thread Safety: Safe`, so ordinary
  scripts reach them through `game:GetService` on any thread.
- Implemented in `rook-lua`'s `api/methods/encoding.rs` with the RustCrypto
  crates: `blake2` 0.11 (`Blake2b256`, the 256-bit digest the enum
  documents), the existing `blake3` 1, the existing `md5` 0.8, `sha1` 0.11
  and `sha2` 0.11.
  No hash is hand-written.
  The workspace and `rook-lua`
  manifests declare them, and `engine/rook/Cargo.lock` and
  `web/host/Cargo.lock` carry only the resulting entries.
- Both methods return raw digest bytes, never hex text: a buffer from
  `ComputeBufferHash`, a string from `ComputeStringHash`.
  Lengths are 32,
  32, 16, 20 and 32 for Blake2b, Blake3, Md5, Sha1 and Sha256.
- `tests/scripting/encoding.rs` checks published known-answer vectors for
  "abc": RFC 1321 (MD5), RFC 3174 (SHA-1), RFC 6234 (SHA-256), the BLAKE2
  reference (BLAKE2b-256) and the BLAKE3 reference.
  It also checks empty
  input lengths, four binary zero bytes for SHA-256 and MD5, and that a
  non-UTF-8 string hashes exactly like the same bytes in a buffer.
- Invalid input: a missing buffer or string is `Argument 1 missing or nil`,
  a string for `ComputeBufferHash` is the same, a missing or unknown
  algorithm is `Argument 2 missing or nil`, `Unable to cast string to
  HashAlgorithm`, `Unable to cast double to HashAlgorithm` or `Unable to
  cast CompressionAlgorithm to HashAlgorithm`, and `ComputeStringHash`
  hashes [the text of any other kind](argument-casts.md#conversions), a buffer included (Inference).
- Checks in the shared checkout: `cargo test -p rook-lua encoding --lib`
  passed 8 tests (the six earlier Base64/Zstd ones and the two hash ones),
  the full `cargo test -p rook-lua --lib` passed 476, `rustfmt --check`
  passed on both files, `cargo check -p rook-lua --lib` passed, and
  `node scripts/quality/run.mjs check --scope=engine` passed the
  architecture and data boundary checks, including the `--locked
  --offline` metadata for `web/host`, though the command exited 1 on
  another session's `rook-scene` test compile errors.
  Clippy reports
  nothing in the encoding files; three errors remain in `procedural_models.rs`,
  `reflection.rs` and `teleport.rs`, outside this ticket.
- Unverified: wasm32 compilation.
  A standalone `cargo check -p rook-lua
  --target wasm32-unknown-unknown` stops in `getrandom` 0.2, whose `js`
  feature only `web/host` enables; `web/host` on that target stops in
  `mlua-sys`' Luau C++ build, and `wasm32-unknown-emscripten` needs `emcc`
  and `em++`, which this machine lacks.
  The added hash crates are pure Rust
  and were not the failing step.
- Unverified in Studio: the exact wording for the hash argument errors, the
  number-to-string cast, and Roblox's BLAKE2b digest size beyond what
  creator-docs states.
  Studio comparison stays open.
