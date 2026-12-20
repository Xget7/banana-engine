use crate::tests::*;

#[test]
fn encoding_service_round_trips() {
    expect(
        r#"
        local es = game:GetService("EncodingService")
        local zstd = Enum.CompressionAlgorithm.Zstd
        local text = buffer.fromstring(string.rep("rook ", 50))
        local packed = es:CompressBuffer(text, zstd)
        print(buffer.len(packed) < buffer.len(text), es:GetDecompressedBufferSize(packed, zstd))
        print(buffer.tostring(es:DecompressBuffer(packed, zstd)) == buffer.tostring(text))
        local b64 = es:Base64Encode(buffer.fromstring("hello"))
        print(buffer.tostring(b64), buffer.tostring(es:Base64Decode(b64)))
        print(buffer.len(es:CompressBuffer(text, zstd, 22)) > 0, buffer.len(es:CompressBuffer(text, zstd, -7)) > 0)
        "#,
        0,
        &["true 250", "true", "aGVsbG8= hello", "true true"],
    );
}

/// Errors and edge cases as Studio 0.748 gives them.
#[test]
fn encoding_service_refuses_what_studio_does() {
    expect(
        r#"
        local es = game:GetService("EncodingService")
        local zstd = Enum.CompressionAlgorithm.Zstd
        local nope = buffer.fromstring("nope")
        print(pcall(es.Base64Decode, es, buffer.fromstring("aGVsbG8")))
        print(pcall(es.Base64Decode, es, buffer.fromstring(" aGVsbG8=\n")))
        print(buffer.len(es:Base64Decode(buffer.fromstring(""))))
        print(pcall(es.DecompressBuffer, es, nope, zstd))
        print(es:GetDecompressedBufferSize(nope, zstd))
        print(pcall(es.CompressBuffer, es, "x", zstd))
        print(pcall(es.CompressBuffer, es, nope, zstd, 23))
        print(pcall(es.CompressBuffer, es, nope, zstd, -8))
        print(pcall(es.CompressBuffer, es, nope, zstd, 0 / 0))
        print(pcall(es.CompressBuffer, es, nope))
        print(pcall(es.CompressBuffer, es, nope, "bad"))
        print(pcall(es.DecompressBuffer, es, buffer.create(0), zstd))
        print(es:GetDecompressedBufferSize(buffer.create(0), zstd))
        "#,
        0,
        &[
            "false Base64Decode: input is not a base64 string",
            "false Base64Decode: input is not a base64 string",
            "0",
            "false DecompressBuffer: decompression failed - Unspecified error code",
            "nil",
            "false Argument 1 missing or nil",
            "false CompressBuffer: unsupported compression level for Zstd",
            "false CompressBuffer: unsupported compression level for Zstd",
            "false CompressBuffer: unsupported compression level for Zstd",
            "false Argument 2 missing or nil",
            "false Unable to cast string to CompressionAlgorithm",
            "false DecompressBuffer: decompression failed - Unspecified error code",
            "nil",
        ],
    );
}

/// RFC 4648 section 10's vectors, binary zeros and every byte value.
#[test]
fn encoding_service_base64_vectors() {
    expect(
        r#"
        local es = game:GetService("EncodingService")
        local function enc(s) return buffer.tostring(es:Base64Encode(buffer.fromstring(s))) end
        local function dec(s) return buffer.tostring(es:Base64Decode(buffer.fromstring(s))) end
        print(#enc(""), #dec(""))
        print(enc("f"), enc("fo"), enc("foo"), enc("foob"), enc("fooba"), enc("foobar"))
        print(dec("Zg=="), dec("Zm8="), dec("Zm9v"), dec("Zm9vYg=="), dec("Zm9vYmE="), dec("Zm9vYmFy"))
        print(enc(string.rep("\0", 3)))
        local zeros = es:Base64Decode(es:Base64Encode(buffer.create(3)))
        print(buffer.len(zeros), buffer.readu8(zeros, 0), buffer.readu8(zeros, 2))
        local all = buffer.create(256)
        for i = 0, 255 do buffer.writeu8(all, i, i) end
        local back = es:Base64Decode(es:Base64Encode(all))
        local same = buffer.len(back) == 256
        for i = 0, 255 do same = same and buffer.readu8(back, i) == i end
        print(same)
        "#,
        0,
        &[
            "0 0",
            "Zg== Zm8= Zm9v Zm9vYg== Zm9vYmE= Zm9vYmFy",
            "f fo foo foob fooba foobar",
            "AAAA",
            "3 0 0",
            "true",
        ],
    );
}

/// Malformed Base64: bad length, bad padding, no padding, whitespace and the
/// URL-safe alphabet.
#[test]
fn encoding_service_base64_refuses_malformed() {
    expect(
        r#"
        local es = game:GetService("EncodingService")
        for _, s in { "a", "====", "aGVsbG8", " aGVsbG8=", "aGVsbG8=\n", "-_8=", "aGVsbG8=xx" } do
            print(pcall(es.Base64Decode, es, buffer.fromstring(s)))
        end
        "#,
        0,
        &[
            "false Base64Decode: input is not a base64 string",
            "false Base64Decode: input is not a base64 string",
            "false Base64Decode: input is not a base64 string",
            "false Base64Decode: input is not a base64 string",
            "false Base64Decode: input is not a base64 string",
            "false Base64Decode: input is not a base64 string",
            "false Base64Decode: input is not a base64 string",
        ],
    );
}

/// Empty and all-zero buffers, a bad frame, truncated frames and the level
/// range.
#[test]
fn encoding_service_zstd_edges() {
    expect(
        r#"
        local es = game:GetService("EncodingService")
        local zstd = Enum.CompressionAlgorithm.Zstd
        local packed = es:CompressBuffer(buffer.create(0), zstd)
        print(buffer.len(packed) > 0, es:GetDecompressedBufferSize(packed, zstd), buffer.len(es:DecompressBuffer(packed, zstd)))
        local zeros = buffer.create(4096)
        local packedZeros = es:CompressBuffer(zeros, zstd)
        print(buffer.len(packedZeros) < 4096, es:GetDecompressedBufferSize(packedZeros, zstd))
        local back = es:DecompressBuffer(packedZeros, zstd)
        local same = buffer.len(back) == 4096
        for i = 0, 4095 do same = same and buffer.readu8(back, i) == 0 end
        print(same)
        local bad = buffer.fromstring("not zstd")
        print(pcall(es.DecompressBuffer, es, bad, zstd))
        print(es:GetDecompressedBufferSize(bad, zstd))
        print(buffer.len(es:CompressBuffer(buffer.fromstring("x"), zstd, 0)) > 0, buffer.len(es:CompressBuffer(buffer.fromstring("x"), zstd, 1.5)) > 0)
        local full = es:CompressBuffer(buffer.fromstring(string.rep("rook ", 100)), zstd)
        local cut = buffer.create(buffer.len(full) // 2)
        buffer.copy(cut, 0, full, 0, buffer.len(cut))
        print(pcall(es.DecompressBuffer, es, cut, zstd))
        print(es:GetDecompressedBufferSize(cut, zstd))
        "#,
        0,
        &[
            "true 0 0",
            "true 4096",
            "true",
            "false DecompressBuffer: decompression failed - Unspecified error code",
            "nil",
            "true true",
            "false DecompressBuffer: decompression failed - Unspecified error code",
            "500",
        ],
    );
}

#[test]
fn encoding_service_hash_vectors() {
    expect(
        r#"
        local es = game:GetService("EncodingService")
        local algs = {
            Enum.HashAlgorithm.Blake2b,
            Enum.HashAlgorithm.Blake3,
            Enum.HashAlgorithm.Md5,
            Enum.HashAlgorithm.Sha1,
            Enum.HashAlgorithm.Sha256,
        }
        local function hex(h)
            local out = {}
            for i = 0, buffer.len(h) - 1 do out[#out + 1] = string.format("%02x", buffer.readu8(h, i)) end
            return table.concat(out)
        end
        for _, alg in algs do print(hex(es:ComputeBufferHash(buffer.fromstring("abc"), alg))) end
        for _, alg in algs do print(buffer.len(es:ComputeBufferHash(buffer.create(0), alg))) end
        local zeros = buffer.create(4)
        print(hex(es:ComputeBufferHash(zeros, Enum.HashAlgorithm.Sha256)))
        print(hex(es:ComputeBufferHash(zeros, Enum.HashAlgorithm.Md5)))
        -- "\255\0A\128" is not UTF-8: the string form must hash the same bytes.
        local raw = "\255\0A\128"
        for _, alg in algs do
            print(buffer.tostring(es:ComputeBufferHash(buffer.fromstring(raw), alg)) == es:ComputeStringHash(raw, alg))
        end
        local sha = es:ComputeStringHash("abc", Enum.HashAlgorithm.Sha256)
        print(type(sha), #sha, type(es:ComputeBufferHash(buffer.fromstring("abc"), Enum.HashAlgorithm.Sha256)))
        -- Inference: a string parameter casts a number like tostring.
        print(es:ComputeStringHash(42, Enum.HashAlgorithm.Sha256) == es:ComputeStringHash("42", Enum.HashAlgorithm.Sha256))
        "#,
        0,
        &[
            "bddd813c634239723171ef3fee98579b94964e3bb1cb3e427262c8c068d52319",
            "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85",
            "900150983cd24fb0d6963f7d28e17f72",
            "a9993e364706816aba3e25717850c26c9cd0d89d",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            "32",
            "32",
            "16",
            "20",
            "32",
            "df3f619804a92fdb4057192dc43dd748ea778adc52bc498ce80524c014b81119",
            "f1d3ff8443297732862df21dc4e57262",
            "true",
            "true",
            "true",
            "true",
            "true",
            "string 32 buffer",
            "true",
        ],
    );
}

#[test]
fn encoding_service_hash_refuses_invalid() {
    expect(
        r#"
        local es = game:GetService("EncodingService")
        local b = buffer.fromstring("abc")
        local sha = Enum.HashAlgorithm.Sha256
        print(pcall(es.ComputeBufferHash, es))
        print(pcall(es.ComputeBufferHash, es, "abc", sha))
        print(pcall(es.ComputeBufferHash, es, b))
        print(pcall(es.ComputeBufferHash, es, b, "nope"))
        print(pcall(es.ComputeBufferHash, es, b, Enum.CompressionAlgorithm.Zstd))
        print(pcall(es.ComputeStringHash, es))
        print(pcall(es.ComputeStringHash, es, b, sha))
        print(pcall(es.ComputeStringHash, es, "abc"))
        print(pcall(es.ComputeStringHash, es, "abc", 99))
        "#,
        0,
        &[
            "false Argument 1 missing or nil",
            "false Argument 1 missing or nil",
            "false Argument 2 missing or nil",
            "false Unable to cast string to HashAlgorithm",
            "false Unable to cast CompressionAlgorithm to HashAlgorithm",
            "false Argument 1 missing or nil",
            "false invalid argument #1 to 'ComputeStringHash' (string expected, got buffer)",
            "false Argument 2 missing or nil",
            "false Unable to cast double to HashAlgorithm",
        ],
    );
}

/// A frame header that claims 2 GiB: past Luau's 1 GiB buffer limit, so both
/// methods refuse it without decoding the (absent) blocks.
#[test]
fn encoding_service_refuses_oversized_frames() {
    expect(
        r#"
        local es = game:GetService("EncodingService")
        local zstd = Enum.CompressionAlgorithm.Zstd
        local header = buffer.create(9)
        for i, b in ipairs({ 0x28, 0xB5, 0x2F, 0xFD, 0xA0, 0x00, 0x00, 0x00, 0x80 }) do
            buffer.writeu8(header, i - 1, b)
        end
        print(es:GetDecompressedBufferSize(header, zstd))
        print(pcall(es.DecompressBuffer, es, header, zstd))
        "#,
        0,
        &[
            "nil",
            "false DecompressBuffer: decompression failed - Unspecified error code",
        ],
    );
}
