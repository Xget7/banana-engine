# NetworkServer

Not yet checked against Studio: written from the local Creator Hub
snapshot on 2026-12-19 (reflection 0.744.0.7441077); automated tests are
offline.

## EncryptStringForPlayerId

Creator-docs `NetworkServer:EncryptStringForPlayerId(toEncrypt, playerId)`
encrypts `toEncrypt` with the per-session key of the connected player
whose `Player.UserId` equals `playerId` and returns the ciphertext string
(or an empty string when no such player is connected).
The method is
Security None, so server game scripts can call it.

Rook's local sessions have no wire transport, so an in-process
Approximation stands in for the session cryptographic context:

- Each `ServerHost::join` generates a fresh 32-byte key from a session
  counter (`rook_lua::new_session_key`), stores it in the server world's
  `session_keys` by that Player, and hands the same key to that client's
  `ClientHost` (`Joined.session_key`, `World.session_key`).
  No other
  client receives it.
  Leaving or being kicked removes the server key and
  clears the disconnected client's key; a rejoin gets a new key.
- Encryption XORs the UTF-8 bytes with a BLAKE3 XOF keystream keyed by the
  player's session key under a fresh 12-byte nonce (a counter per call),
  appends a keyed BLAKE3 tag of the nonce and ciphertext, and base64
  encodes nonce + ciphertext + tag (`rook_lua::session_crypto`).
  Every
  call produces different ciphertext for the same plaintext.
  Decryption
  with another player's key or tampered data fails.
- `EncryptStringForPlayerId` looks up the connected Player by UserId,
  uses only that Player's key, and returns `""` for an unknown or
  departed UserId.
  It accepts an empty plaintext and returns a non-empty
  ciphertext for it.

Argument errors follow the usual method texts: missing text is
`Argument 1 missing or nil`, a non-string first argument is
`invalid argument #1 to 'EncryptStringForPlayerId' (string expected, got
table)`, missing `playerId` is `Argument 2 missing or nil`, a non-number
is `Unable to cast string to int64` / `Unable to cast Array to int64`,
and calling the method function with another class as `self` raises
`Expected ':' not '.' calling member function EncryptStringForPlayerId`.
Inherited `NetworkPeer:SetOutgoingKBPSLimit` and
`InitializeRemoteAllowList` keep their Plugin/RobloxScript access
restrictions for game scripts (`lacking capability Plugin` and
`lacking capability RobloxScript`).

Limits: the custom stream construction is an offline stand-in, not a
production AEAD or handshake; the client-side ContentProvider session-key
registration (`RegisterSessionEncryptedAsset`, `RegisterDefaultSessionKey`)
is still unimplemented, so the encrypted-assets workflow is only verified
through the server method and the in-process client key in Rust tests.
Studio comparison and a real transport remain open.

`rook-lua`'s `tests/scripting/network_server.rs` and `rook-engine`'s
`tests/replication/two_clients.rs` cover valid calls, fresh nonces,
per-player key isolation, missing/invalid arguments and wrong `self`, two
clients, a late join, disconnect and rejoin.
