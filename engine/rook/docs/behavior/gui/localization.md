# LocalizationService

Not yet checked against Studio: written on 2026-12-19 from creator-docs
LocalizationService, LocalizationTable and GuiBase2d, and Rook's tests.

## Table entries

`LocalizationService:GetTableEntries(instance?)` returns an array of arrays,
each inner array holding the entries of one `LocalizationTable` in the same
dictionary format as `LocalizationTable:GetEntries()` (`Key`, `Source`,
`Context`, `Example`, `Values`), as fresh Lua tables.
The order is the
automatic-localization search order:

1. When an `Instance` argument is given, Rook walks up from that object
   (including itself) to the nearest `GuiBase2d` with a live
   `RootLocalizationTable` that is a `LocalizationTable`, then appends that
   table and each live `LocalizationTable` parent up the chain until a non-table
   parent.
   An argument that is not an `Instance` raises `Unable to cast value
   to Object`; `nil` or an omitted argument skips this step.
2. Next come the `LocalizationTable` hierarchies under
   `LocalizationService`, in direct-child order.
   For each direct child table,
   Rook appends its descendant tables depth-first from the lowest
   LocalizationTable descendants back up to the child itself (a child with
   grandchildren comes last in its subtree).
3. The cloud LocalizationTable is absent offline and is not appended.

Tables with no entries are still included as empty inner arrays.
Entries are
read through the same `Contents` parser and cache that `LocalizationTable`
methods use, so `SetEntries`/`SetContents` changes appear on the next call.
The method does not yield, and the optional `instance` does not require
`AutoLocalize` to be enabled.
Calling it on another class is
`GetTableEntries is not a valid member of Frame "Frame"` and a dotted call is
`Expected ':' not '.' calling member function GetTableEntries`.

## Country or region

`LocalizationService:GetCountryRegionForPlayerAsync(player)` validates one
`Instance` argument: a missing or nil argument is `Argument 1 missing or nil`,
another non-instance is `Unable to cast value to Object`, and an instance that
is not a live `Player` is `GetCountryRegionForPlayerAsync expects a Player`
(Inference).
Rook has no client IP geolocation, so every live player answers
`"XX"` (Unknown Country) on both server and client without yielding.
Calling
it on another class is `GetCountryRegionForPlayerAsync is not a valid member of
Frame "Frame"` and a dotted call is `Expected ':' not '.' calling member
function GetCountryRegionForPlayerAsync`.

Code: `rook-lua`'s `api/methods/localization.rs`.

Evidence, recorded 2026-12-19 for BE-206: before the change
`out/be206-before.log` showed
`LocalizationService:GetTableEntries is not implemented in Rook yet` and
`LocalizationService:GetCountryRegionForPlayerAsync is not implemented in Rook
yet`.
After the change:

- `cargo test --locked -p rook-lua --lib tests::gui::localization_service`
  passed 1 test: service-only and nil ordering with nested tables, nearest
  RootLocalizationTable chain with parent tables, screen-root fallback,
  clearing roots, entry updates reflected, invalid-argument/cast/wrong-class/
  dotted errors, country `"XX"`, and country argument validation.
- `cargo test --locked -p rook-engine tests::gui::localization_service` passed
  1 test on 320x600 and 1920x1080: the client read its root table chain
  (`root`, then parent `parent`), the server read its service table `svc`,
  country `"XX"` on client and server for each joined player, bounds unchanged
  by the calls, invalid calls leaving entries and bounds intact, visibility
  hiding, and TextBox focus preserved.
  The server-created service table was not
  replicated to the client DataModel in this fixture, so the client saw only
  its own root tables.
- `rustfmt --edition 2024 --check` passed on the changed files. `npm run check`
  passed on the final rerun (an earlier run failed transiently in unrelated
  concurrent `rook-scene` `editable_image_tests`); the targeted
  LocalizationService suites above passed in a private Cargo target directory
  after concurrent shared target builds intermittently failed on unrelated
  crates.
  Strict Clippy on the private target reported only unrelated findings
  in `encoding.rs`, `procedural_models.rs`, `reflection.rs` and `teleport.rs`;
  no findings in `localization.rs`.

Limits: behavior and error text come from creator-docs and Rook's tests, not
Studio measurements; nearest-ancestor RootLocalizationTable selection and the
depth-first subtree order of service tables are Inference; the cloud
LocalizationTable is not modeled; `GetCountryRegionForPlayerAsync` always
returns `"XX"` offline and ignores real IP geolocation; concurrent unrelated
edits in the shared checkout interrupted some full reruns.
Next tests: compare RootLocalizationTable nesting, service table hierarchy
order, cloud table presence, region codes for real players and exact error
text in Studio 0.749+.

## LocalizationTable entries

Not yet checked against Studio: written on 2026-12-19 from creator-docs [LocalizationTable](https://create.roblox.com/docs/en-us/reference/engine/classes/LocalizationTable) (snapshot 2026-12-18T21:25:37Z, file SHA-256 `745fe021...`) and Rook's tests.
`GetEntries`, `SetEntries`, `GetContents`, `SetContents` and `GetTranslator` were already handled; the entry methods below were added.

Entries are identified by the (`Key`, `Source`, `Context`) triple: a non-empty `Key` identifies an entry alone, otherwise `Source` and `Context` together do.
Locale ids are canonicalized for comparison and storage (lower case, `_` read as `-`), so `"FR-fr"` and `"fr-FR"` name the same translation.

| Method | Behavior |
| --- | --- |
| `SetEntryValue(key, source, context, localeId, text)` | Finds or creates the entry; creation with both `key` and `source` empty errors. A non-empty `text` is stored for the locale after checking it is a well-formed format string; an empty `text` removes the locale, like `RemoveEntryValue`, and creates nothing. |
| `SetEntry(key, targetLocaleId, text)` (deprecated) | Finds or creates the entry by key, sets the locale's text, and also sets `Source` when the locale is the table's `SourceLocaleId`. |
| `SetEntryKey`, `SetEntrySource`, `SetEntryContext` | Rename the field, creating the entry when the triple is absent and erroring when the result would duplicate another entry (a non-empty key must stay unique). Setting the same value is a no-op. |
| `SetEntryExample(key, source, context, example)` | Sets `Example`, creating the entry when absent. |
| `RemoveEntry`, `RemoveEntryValue`, `RemoveTargetLocale` | Remove a whole entry, one locale from one entry, or one locale from every entry; entries stay when they lose their last translation. |
| `RemoveKey(key)` (deprecated) | The same as `RemoveEntry(key, "", "")`. |
| `GetString(targetLocaleId, key)` (deprecated) | The entry's text for the locale, falling back to its language and then its source; `""` when no entry has the key. |

Every mutation writes the whole `Contents` JSON, so `GetEntries`, `GetContents`, `GetTableEntries` and translators see it on the next call.
The parsed-entries cache remembers the JSON it came from and re-parses when `Contents` changes, including a change replicated from the server.

Code: `rook-lua`'s `api/methods/localization.rs`.

Evidence, recorded 2026-12-19 for BE-207:

- `cargo test --locked -p rook-lua --lib tests::gui::localization_table` covers every method above, locale canonicalization and fallback, the documented no-ops and conflict errors, invalid format strings, missing and wrongly typed arguments, a wrong-class call, a dotted call, and two independent tables (a returned entry table is a fresh copy).
- `cargo test --locked -p rook-engine tests::gui::localization_table` runs two clients: a `LocalizationTable` under `ReplicatedStorage` has its `Contents` and later `SetEntryValue` changes reach both clients, and a server-created table under `LocalizationService` is absent from both clients' `GetTableEntries`, because the API dump marks that service NotReplicated.
- The wider `tests::gui` suites pass: 36 in `rook-lua` and 40 in `rook-engine`.

Limits: behavior and the format-string rule come from creator-docs; exact Studio error text, `GetString`'s missing-key result and the conflict checks are Inference.
`LocalizationService` being NotReplicated means server-made service tables never reach clients; Studio comparison of that propagation is pending.
The cloud LocalizationTable and real locale/region data are offline.
