# LocalizationService

Written on 2026-12-19 from creator-docs LocalizationService,
LocalizationTable and GuiBase2d, and Rook's tests; `GetString` lookup was
compared with Studio on 2026-12-20.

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
3. The cloud LocalizationTable, one last group, empty offline (measured, BE-206).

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
`SetContents` refuses text that is not JSON with `JSON parse error: Unspecific syntax error.`, and an entry without `values` with `Entry does not have "values"` (measured, BE-410).

`GetEntries`, `SetEntries`, `GetContents`, `SetContents` and `GetTranslator` were already handled; the entry methods below were added.
`LocalizationService:GetTranslatorForPlayer` without a player errors `Player cannot be nil`, its `Async` form `Argument 1 is invalid: expected 'Instance' instance type`, and `GetTranslatorForLocaleAsync` never returns for a locale that does not cast.
`FormatByKey` with a key no table has errors `Key <key> not found for locale <locale>` (all measured, BE-405 and BE-409).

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
| `GetString(targetLocaleId, key)` (deprecated) | Finds the entry whose `Key` is exactly `key` (case-sensitive) and returns its text for the locale that matches `targetLocaleId` exactly after canonicalization (lower case, `_` read as `-`); it never falls back to the language or the source. A missing key errors `LocalizationTable does not contain key "<key>"`; an entry without that locale errors `LocalizationTable entry with key "<key>" does not contain locale "<locale>"`. `Translator:FormatByKey` and `Translator:Translate` keep their own language-then-source fallback. |

Every mutation writes the whole `Contents` JSON, so `GetEntries`, `GetContents`, `GetTableEntries` and translators see it on the next call.
The parsed-entries cache remembers the JSON it came from and re-parses when `Contents` changes, including a change replicated from the server.

Code: `rook-lua`'s `api/methods/localization.rs`.

Evidence, recorded 2026-12-19 and 2026-12-20 for BE-207:

- `cargo test --locked --offline -j 3 -p rook-lua --lib tests::gui::localization_table` passes 2 tests: every method above, locale canonicalization, exact `GetString` lookup (case-insensitive locale with `_` as `-`, no language or source fallback, case-sensitive key, both error messages) with the Translator's fallback checked separately, the documented no-ops and conflict errors, invalid format strings, missing and wrongly typed arguments, a wrong-class call, a dotted call, and two independent tables (a returned entry table is a fresh copy).
- `cargo test --locked --offline -j 3 -p rook-engine --lib tests::gui::localization_table` runs two clients: a `LocalizationTable` under `ReplicatedStorage` has its `Contents` and later `SetEntryValue` changes reach both clients, and a server-created table under `LocalizationService` is absent from both clients' `GetTableEntries`, because the API dump marks that service NotReplicated.
- The wider `tests::gui` suites pass: 41 in `rook-lua` and 42 in `rook-engine`.
- A Studio comparison recorded 2026-12-20 on build `0.751.0.7511598` with Immediate signals ran the cycle-15 `locale` and `lookup` probes; the rerun in the Harness `out/relay-coverage/be207-cycle15-repair` reports 2 passed, 0 failed.
  Before the repair the same traces showed Rook returning `[]` or a language/source fallback where Studio errored, `[Hello]` for `FR-FR` where Studio returned `[Bonjour]`, and `[Item]` for `EN-US` and `pt_br` where Studio returned `[Thing]` and `[Teste]`.

`SetEntryValue` errors, from Studio 0.751.0.7511598 Play on server and client (harness `out/relay-coverage/locale-play`, probe `localization_table`):

- an empty `key` and `source` with no entry is `Cannot create entry with empty source text and no key.`
- `bad {` is `Incomplete parameter or unescaped '{' at end of string.`
- `bad }` is `Unescaped '}' at end of string, not part of a parameter token.`
- `bad {}` is `Empty parameter token at [5]`, the 1-based position of its `{`.

The same faults before the end of a longer text, and doubled braces, were not measured.

Limits: behavior and the format-string rule come from creator-docs; the conflict checks are Inference.
`GetString` locale matching was checked against Studio on 2026-12-20 (build `0.751.0.7511598`, Immediate signals): `fr-fr`, `FR-FR` and `fr_FR` find a `fr-fr` value while `fr` and `fr-ca` error, `pt_br` and `pt-BR` find `pt-br`, `EN-US` finds `en-us`, `pt` and `en` error, and keys are case-sensitive.
The Studio traces record only `error` or the returned value, so the exact error text is measured only for `de` and `missing`; the wording for other locales, whether the message echoes the argument or its canonical form, and lookup of an entry with an empty key are Inference.
The rerun in the Harness `out/relay-coverage/be207-cycle15-repair` passed both probes against those traces.
`LocalizationService` being NotReplicated means server-made service tables never reach clients; Studio comparison of that propagation is pending.
The cloud LocalizationTable and real locale/region data are offline.

## Locale removal, 2026-12-20

Two Studio 0.751.0.7511598 runs on server and client retained the stored
`de-de` translation after `RemoveTargetLocale("de-DE")`.
Removing `de-de`
deleted it.
In contrast, `GetString` accepted either case for this key.
A missing locale and a missing key produced distinct errors.
Native replays
agreed in Banana Harness under `out/relay-coverage/world-batches/levels-play/pass1`
in the `locale` and `locale_read` probes.
This comparison covers one table
and does not establish fallback behavior in a Translator.

## Translator

Measured in Studio 0.751 with the probe sets `translator-rules`,
`translator-more`, `translator-last` and `translator-locales`.

A translator's `LocaleId` reads lower case with `-`. For an entry it takes, in
order: the locale itself, the bare language (`es` for `es-mx`), the region named
after the language (`es-es`), the first other region of that language by name,
and the entry's source when the table's `SourceLocaleId` has that language. An
empty value counts as none. `FormatByKey` refuses a key with none of these.

`Translate` compares whole source texts with case, never keys or translations.
Among entries with the same source, a context wins by how many characters it
shares with the end of the object's full name, then the last context by byte
order. An exact source without a translation returns the text and stops the
pattern search. Among patterns, a literal character beats a parameter at the
first place they differ. A parameter takes as little as it can.

An untyped capture is translated too when another entry has it as its source.

`SetEntries` refuses a source with a badly formed parameter, an entry with no
source and no key, and a repeated key. `FormatByKey` refuses a badly formed
translation, and `Translate` returns the text for one. A parameter name holds
letters, digits and `_`; the formats are `translate`, `int`, `num`, `fixed`,
`datetime`, `shorttime`, `shortdate`, `shortdatetime` and `iso8601`, with case
(probe set `translator-specs`).

A source parameter matches by its format: `int` a plain integer, `num` a number
grouped in threes, `fixed` a number with a decimal part, `translate` any text,
which is translated in turn. The translation must use the same format.

`FormatByKey` writes a number without a format with two decimals, `int` rounded
half to even, and `num` grouped with the locale's separators: a point and a
comma for `es`, `es-es`, `de`, `de-ch`, `it` and `pt-br`, a no-break space and a
comma for `fr`, `pt-pt` and `ru`, and the English ones for the other locales
tried, `es-mx` included.

### Not matched

- With neither the locale nor its language, Studio picks `de-ch` for `de-at`
  over `de-de`, `en-gb` for `en-au` over `en-ca`, and `es-ar` for `es-419` over
  `es-es`. Rook takes the region named after the language, or the first by name.
- A bare `zh` takes no `zh-` region in Studio. Rook takes one.
- The date formats print in the machine's time zone and format in Studio. Rook
  writes the number.

## Date specifiers

`datetime`, `shorttime`, `shortdate`, `shortdatetime` and `iso8601` read a
number as seconds since 1970. Studio wrote `datetime` and `iso8601` of 5 in UTC
and the three short forms in the machine's time zone (measured with the probe
set `translator-specs`). Rook writes all five in UTC, so the short forms differ
from a Studio outside it.

## Regional fallback

Rook tries the locale, its language, the language as a region, then the first
locale of the same language. Studio differs in eight measured cases (probe set
`translator-locales`), and no one rule gives them all: `de-at` of `de-ch` and
`de-de` gives `de-ch`, `es-mx` of `es-ar` and `es-es` gives `es-es`, `en-au` of
`en-ca` and `en-gb` gives `en-gb`, `es-419` of `es-ar` and `es-es` gives
`es-ar`, `zh-hk` and `zh-hant` give `zh-tw`, `zh-tw` of `zh` and `zh-cn` gives
`zh-cn`, and `zh` of `zh-cn` and `zh-tw` finds nothing.
