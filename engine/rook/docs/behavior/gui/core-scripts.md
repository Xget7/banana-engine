# Roblox's core scripts

Checked against Studio 0.744 on 2026-10-23.

[M8](../../roadmap/m8-gui.md) step 9: the GUI Roblox draws itself (top
bar, player list, backpack, menus, prompts, chat) comes from Roblox's own
Luau CoreScripts, which Rook runs from Studio's packages (downloaded from
Roblox's CDN, see [client packages](../content/client-packages.md)) or the
user's Studio install, and never ships ([content policy](../../design/policies.md#content-and-assets)).
Read
from Studio 0.744's install on 2026-10-23 and run headless with
`cargo xtask run-headless --join --core-scripts` on an empty baseplate;
looks from `rook-player --core-scripts --screenshot`.

Code: loading in `rook-engine`'s `core_scripts.rs` (and the
`coreScripts` setting in `settings.rs`), the compiled scripts in
`rook-formats`' `compiled.rs`, running them in `rook-lua`'s
`api/scripts.rs`, their members in `api/methods/core/` (`flags.rs`,
`core_gui.rs`) and `api/methods/localization.rs`, styling in `styles.rs`.

## Where they are

- Studio's `ExtraContent/scripts/CoreScripts` (2,425 files) and
  `ExtraContent/LuaPackages` (5,461) are plain Luau, but leave out every
  package under `CorePackages.Workspace` (187 of them, the player list,
  top bar, chat and shared flags among them), which 908 of those files
  require. `StarterScript` needs one on its third line, so the plain
  copies can't run.
- `ExtraContent/models/DataModelPatch/DataModelPatch.rbxm` holds all of
  them: 42,990 ModuleScripts under `PatchRoot`, as `CoreScripts` (the
  scripts `ScriptContext:AddCoreScriptLocal` starts, named
  `CoreScripts/<Name>`, and `StarterScript`), `DataModelInstances`
  (`CoreGui.RobloxGui.Modules` and `CorePackages`, laid out as the game
  sees them) and `PlayerScripts` (the PlayerModule and
  `RbxCharacterSounds`).
  Their `Source` is Luau bytecode, version 9 with
  types version 3, saved as property type 0x1D, which `rbx_binary`
  skips.
  The opcodes aren't encoded: Rook's Luau (0.740) loads all 42,990
  as they are, and they run.
- The player's packages hold
  `ExtraContent/models/InExperience/InExperience.rbxm` in its place, which
  doesn't run in Rook yet: its `StarterScript` fails with "attempt to load
  a text chunk" (2026-10-24).
  Rook takes Studio's.
- `%LOCALAPPDATA%\Roblox\ClientSettings\StudioAppSettings.json` holds the
  fast flags Studio last downloaded (`FFlagX`, `DFIntY`, ... as strings),
  so the scripts take the paths they take in Studio.
  Engine-side flags
  aren't in it; Rook gives the few the scripts read as numbers a value
  (`InGameGlobalGuiInset` 58, Inference: the top bar's height).

## How a client runs them

- The patch's tree is built outside the DataModel; `RobloxGui` (a
  ScreenGui, a Folder in the patch) goes into CoreGui with its `Modules`,
  and `CorePackages`' children into the CorePackages service.
- A client's ReplicatedFirst LocalScripts start first, then the rest of
  the place's LocalScripts, then `StarterScript`, a CoreScript under
  CoreGui that starts the rest with `AddCoreScriptLocal`.
  Studio's bindings come in that order: a ReplicatedFirst script finds
  none, then its own, the PlayerModule's movement and the CoreScripts'
  navigation (measured in Studio 0.751.0.7511605 on 2026-12-27, probe
  `early_backslash`).
  When Studio itself starts `StarterScript` isn't measured.
- Code that came compiled runs as Roblox's own: it reaches Plugin,
  LocalUser and RobloxScript members, which game scripts are still denied
  (`The current thread cannot call ... (lacking capability RobloxScript)`).
  Which code is Roblox's is decided from the calling function's
  environment, and only when a member needs more than the game identity.
- Members Rook doesn't have do nothing for Roblox's code and read as nil,
  counted under "Not implemented in Rook yet" (game scripts still get an
  error): most of them talk to Roblox's website (analytics, experiments,
  voice, purchases, friends), and one missing member mustn't stop the
  whole GUI.
  Requests through `HttpService:RequestInternal` and
  HttpRbxApiService fail at once, as if offline, unless their web domain
  has an endpoint ([web endpoints](../../design/web-endpoints.md)).
- `GetEngineFeature` says no except for the features whose API Rook has
  and the scripts need to take their current path (`AvatarChatServiceEnabled`,
  without which the menu's voice settings find no service, and
  `TextChatServiceSettingsSaved`, without which the chat window shows its
  translation tip every time).
  Saying yes to every feature stops the top
  bar.
- The CoreScripts read members with a lowercase first letter
  ([member lookup](../scripting/member-lookup.md)):
  `RunService.renderStepped`, `Instance.name`,
  `RbxAnalyticsService:setRBXEventStream` (without it the settings menu
  stops halfway, its bottom buttons unsized).
  They also call `UDim2:lerp`.

## What runs

A server runs one of them, `ServerCoreScripts/ServerDialog`, for legacy
[dialogs](dialogs.md).

On an empty baseplate, 29 CoreScripts start and run without errors.
The top bar (Roblox's logo button, and the menu and chat buttons in their
pill), the player list and Roblox's notification toasts draw (Roblox's
own React code, laid out by Rook's GUI).
Clicking the logo button, or Escape (the menu's
`ContextActionService` core action), opens
the in-game menu (its People, Settings, Report and Help tabs, and Leave,
Respawn and Resume with their keys), dimming the screen and hiding the
player list. `RobloxGui` stacks its objects by sibling
(`ZIndexBehavior` Sibling; Observed: the menu's newer buttons, at ZIndex
1, show over its older panel).
The menu slides in with
`GuiObject:TweenPositionInternal`, the CoreScripts' own copy of
`TweenPosition`.
The settings menu, backpack,
emotes menu, purchase prompts, screenshots and the fullscreen title bar
load.
Clicking the menu's tabs shows the People, Report and Help pages
laid out as in Roblox.
The Report page is the legacy one: Studio
reads `SwitchOverToAbuseReportMenuV2` as true (Observed 2026-10-26,
`GetFastFlag` in a Studio client), but only through an experiment
(`FFlagSwitchOverToAbuseReportMenuV2_IXP`) Rook has no layers for, so
the script's default, false, applies.
In the legacy page an experience's
"Reason for Abuse?" is text by design (only Inappropriate Content), and
"Experience or Person?" switches only with other players to report.
The chat window shows messages sent and received
through [TextChatService](chat.md), with each speaker's name, and its
chat bar only when the local player's `ChatAvailabilityStatus` is
`Enabled` ([setting up](chat.md#setting-up)).
The CoreScripts also ask `CanUserChatAsync`.
The local Play host supplies
[session permissions](../scripting/platform-services.md#chat-permission-and-policy-lookups).
Without permissions, scripts cannot send through `SendAsync` either.

### Health bar and backpack

Run with a spawning character, two Tools in StarterPack and a server
script calling `TakeDamage` every half second:

- The health bar is the top bar's (`TopBarApp`), 125 by 20 pixels at
  the window's top right, 16 from its edge.
  It shows
  only while `Health` is below `MaxHealth` (Roblox's `HealthBar`), so it
  appears with the first damage and shortens, green to yellow to red, as
  `HealthChanged` arrives; the top bar's `HurtOverlay`, a red edge over
  the whole window, shows on hits (a still can't tell whether it fades as
  Roblox's does).
- The backpack is `RobloxGui.Backpack` (`Modules/BackpackScript`, plain
  Luau in the install too): the hotbar is centered at the bottom, a row
  of ten 60-pixel slots 5 apart in a 655-pixel frame 70 tall, showing
  only slots with a tool, each with the tool's name (or `TextureId`
  image) and its key's number at 15% of the slot.
  Clicking a slot, or
  pressing its number key, equips the tool, outlining the slot in blue
  (90, 142, 233); again, or another slot, unequips it.
  Backquote opens
  the inventory above the hotbar (655 by 320, with a search box) and
  shows all ten slots.
- The script equips by setting `tool.Parent = Character` on the client
  (its own comment says `Humanoid:EquipTool` was broken), and unequips
  with `Humanoid:UnequipTools()`.
  A client's moves of its own player's
  Tools between their Backpack and character reach the server, so a
  server Script in the tool hears `Equipped` (Inference: what classic
  gear relies on; Rook repeats only those moves, nothing else a client
  changes).
  Legacy server Scripts run in a player's Backpack, so gear
  connects `Equipped` before its first equip (Inference, as above).
- How an equipped tool is held, used, dropped and picked up, and the
  Mouse `Equipped` passes, are on [tools](../characters/tools.md).

The positions above are from `--dump` and Rook's screenshot; they follow
the script's constants, but haven't been compared with a Roblox
screenshot.

## StyleSheets

The new GUI (Foundation, the top bar) sizes, places and colors its
objects only through StyleSheets: a component sets tags (`size-full-full`,
`bg-surface-100`) and the sheet's StyleRules give the properties.
Rook
applies them each frame before GUI lays out:

- A StyleLink attaches its `StyleSheet` to its parent's tree; StyleDerive
  children of a sheet add another sheet's rules, at lower precedence.
  Only one sheet applies to a tree (Confirmed: creator-docs "UI styling");
  where links nest, the nearest one styles what's under it (Inference:
  CoreGui has a link of its own, and the chat's must still apply).
- Selectors: a class name, `#Name`, `.tag`s, `:Hover`, `:Press` or
  `:NonInteractable` (the object's `GuiState`) and `@Query` filters, chained
  by `>` (child) and `>>` (descendant), comma-separated; `::Class` makes a
  pseudo-instance of that class (a UICorner, a UIPadding) under what matches
  and styles it.
  Nested rules and `::StyleQuery` pseudo-instances aren't
  supported.
- Values starting with `$` are tokens: the sheet's attribute of that
  name, then its derived sheets'.
- Higher `Priority` wins, then the later rule.
  A rule sets a property only
  where the object hasn't set it itself (Inference, from Foundation
  setting some properties directly and leaving the rest to styles); a
  property no rule sets any more goes back to its default.
  A script's
  own write makes a property its own again, and `ResetPropertyToDefault`
  hands it back to the rules at once (React clears props that way: the
  player list's hover color).

### StyleSheet derives

Written on 2026-12-18 from creator-docs StyleSheet, StyleDerive and Rook's
tests.
Compared with Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/world-batches/ui-runtime-play`, probe `style_rules`).

`StyleSheet:GetDerives()` returns a table of the live `StyleSheet`
instances referenced by the sheet's child `StyleDerive` instances in
child order, ignoring unset or destroyed references. `StyleSheet:SetDerives(derives)`
replaces the sheet's derivations atomically: it validates every entry
is a live `StyleSheet` and not the sheet itself, destroys existing
`StyleDerive` children and spawns one `StyleDerive` per entry in array
order, setting its `StyleSheet` reference and descending `Priority`
(the first entry gets `count - 1`, the last gets 0, matching creator-docs'
"in the order they are listed" and base-sheet-least-priority advice).
An empty array clears all derives.
Creating a derive invalidates
styling immediately (`styles::restyle_now`), so linked trees restyle
before returning. `SetDerives` rejects a non-table with
`Expected table argument, got <type>`, a
non-`StyleSheet` entry with `Expected StyleSheet at index 0, got ScreenGui`,
counting from 0 and naming the entry's class (measured), and itself with `A StyleSheet cannot derive
from itself`, leaving existing derives untouched.
Calling either method
on another class is `<name> is not a valid member of Frame "Frame"`; a
dotted call is `Expected ':' not '.' calling member function <name>`.

The styles cascade sorts a sheet's child `StyleDerive` instances by
`Priority` descending (ties keep child order), then applies derived
sheets' rules at lower precedence than the sheet's own and resolves
`$Token` attributes from the sheet first, then its higher-priority
derived sheets. `GetDerives` returns `StyleRulesChanged`-independent
phone-book results; `SetDerives` itself does not fire `StyleRulesChanged`
(Inference: creator-docs list only rule changes as its triggers).

Code: `rook-lua`'s `api/methods/gui/styles.rs` (`GetDerives`,
`SetDerives`) and `styles/cascade.rs` (`sheet_chain` priority order).

Evidence, recorded 2026-12-18 for BE-264: before the change
`out/be264-before.log` showed `StyleSheet:GetDerives is not implemented
in Rook yet` and the same for `SetDerives`.
After the change:

- `cargo test -p rook-lua-interface --lib tests::gui::styles` passed 2 tests:
  empty/table results, SetDerives creating fielded StyleDerive children
  with references and priorities, invalid argument/non-sheet/self
  errors leaving derives intact, replace/clear, wrong-class/dotted
  errors; and derived rules and `$Tint` tokens winning in array-priority
  order, swapping when the array order swaps and restoring defaults on
  clear.
- `cargo test -p rook-engine tests::gui::styles` passed 1 test on two
  viewports (320x600 and 1920x1080): a themed `.panel` took its tokenized
  size from a derived sheet, laid out its panel bounds, fired
  AbsoluteSize Changed, reflowed when the base sheet's token attribute
  changed, kept visibility/TextBox focus, and reverted to size (0, 0)
  after clearing derives.
- rustfmt passed for the changed files; strict Clippy's only remaining
  errors are concurrent unrelated `rook-lua` files
  (`instances/custom_events.rs`, `physics/movers.rs`).

Limits: behavior is from creator-docs and Rook's tests, not Studio
measurements; `SetDerives` does not fire `StyleRulesChanged` (Inference);
exact spawned StyleDerive names, priorities and child order in Studio,
and token precedence between same-priority derives, are unverified.
Next tests: compare GetDerives ordering, spawned child properties and
StyleRulesChanged timing with Studio 0.749+.

### StyleBase rules

Written on 2026-12-19 from creator-docs StyleBase and Rook's tests.
Compared with Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/world-batches/ui-runtime-play`, probe `style_rules`).

`StyleBase:GetStyleRules()` returns the listed `StyleRule` children of a
`StyleSheet` or `StyleRule`, ignoring destroyed rules.
`StyleBase:InsertStyleRule(rule, priority)` validates a live `StyleRule` that
is neither the base itself nor one of its ancestors, moves it to the end of
the base's child order, and sets its `Priority` to the given integer, or to 0
when it is left out, whatever the other rules have (measured).
`StyleBase:SetStyleRules(rules)` unparents the direct `StyleRule` children it
does not name and attaches the new ones with their index as `Priority`.
Given rules that the base already holds stay its children but are no longer
listed and stop applying: setting two rules already inside lists none (measured, see `styles.md`).
Non-`StyleRule` children such as `StyleDerive` stay.
Both mutations invalidate styling, restyle linked trees immediately, and fire
`StyleRulesChanged` once; failed validation leaves existing rules untouched.
Errors are `Argument 1 missing or nil`,
`Unable to cast value to Object`,
`InsertStyleRule(): Expected StyleRule, got nil` for an Instance of another class (measured on 2026-12-22),
`Expected StyleRule at index 0, got ScreenGui` for a `SetStyleRules` entry of another class, counting from 0 (measured),
`SetStyleRules expects an array of unique StyleRule instances`,
`Unable to cast <kind> to int`,
`A StyleRule cannot contain itself`, and
`A StyleRule cannot be moved into its descendant`.
`StyleSheet:SetDerives()` still does not fire `StyleRulesChanged`
(Inference).
Nested `StyleRule` children are listed and curated by the base methods, but
the cascade still applies only direct child rules of linked sheets (see
"What Rook lacks").

Code: `rook-lua`'s `api/methods/gui/styles.rs` (`GetStyleRules`,
`InsertStyleRule`, `SetStyleRules`).

Evidence, recorded 2026-12-19 for BE-261: before the change
`out/be261-before.log` showed `StyleSheet:GetStyleRules is not implemented
in Rook yet` and `StyleSheet:SetStyleRules is not implemented in Rook yet`.
After the change:

- `cargo test -p rook-lua-interface --lib tests::gui::styles` passed 4 tests: existing
  derives tests plus StyleBase validation, priority ordering, unique/cycle
  rejections, `StyleRulesChanged` once per successful mutation, atomic
  failures, and immediate application of inserted/set rules by priority; and
  GetStyleRules/Set/Insert errors, replacement and clearing.
- `cargo test -p rook-engine tests::gui::styles` passed 2 tests; the new
  StyleBase case on 320x600 and 1920x1080 checks panel bounds, AbsoluteSize
  callback, visibility, TextBox focus and layout reflow after SetStyleRules,
  InsertStyleRule, token attribute change and clearing.
- `rustfmt --edition 2024 --check` passed on the changed source and test
  files.

Limits: `SetStyleRules` array priority order, detaching old
rules instead of destroying them, and `StyleRulesChanged` timing are
Inference; nested rules are not applied by the cascade yet.
Next tests: compare replacement ownership and `StyleRulesChanged` timing in
Studio.

### StyleQuery conditions and @ selectors

Written on 2026-12-19 from creator-docs StyleQuery, the UI styling overview
and CSS comparisons, and Rook's tests.
Compared with Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/world-batches/ui-runtime-play`, probe `style_query`).

`StyleQuery:SetCondition(name, value)` accepts the seven documented condition
names and their value types: `AspectRatioRange` (`NumberRange`), `MaxSize`
and `MinSize` (`Vector2`), `PreferredInput` (`PreferredInput` enum item),
`PreferredTextSize` (`PreferredTextSize` enum item), `ReducedMotionEnabled`
(boolean) and `ViewportDisplaySize` (`DisplaySize` enum item).
`SetCondition` with an unknown name or a value of another type raises nothing
(measured) and leaves any existing condition unchanged (Inference).
`SetConditions(dictionary)` replaces every condition with the dictionary's
entries, and keeps unknown names and values of another type as given
(measured).
Those entries don't count for `IsActive` (Inference).
To settle it, read `IsActive` after `SetConditions({ Bogus = "bad" })`.
A non-table argument raises `Unable to cast double to Dictionary` (measured).
`GetCondition(name)` returns the stored value, an unknown name's included
(measured), or `nil` when unset.
`GetConditions()` returns a fresh copy of
the dictionary; changing that copy does not change the query.
Conditions
live per DataModel in Rook's style state, are not serialized or cloned, and
are cleaned up when the query is collected.
Calling them on another class is
`<name> is not a valid member of Frame "Frame"` and a dotted call is
`Expected ':' not '.' calling member function <name>`.

`StyleQuery.IsActive` is read-only (`Unable to assign property IsActive.
Property is read only`) and true when all conditions set on the query hold
for its parent and the client environment; a query with no conditions is
active (Inference).
Size conditions read the parent's `AbsoluteSize`:
`AspectRatioRange` checks `Min <= width / height < Max`, `MaxSize` checks
both components are strictly less, and `MinSize` checks both components are
greater than or equal.
Environment conditions compare
`UserInputService.PreferredInput`, `GuiService.PreferredTextSize`,
`GuiService.ReducedMotionEnabled` and `GuiService.ViewportDisplaySize`.
Those three GuiService properties are derived: preferred text size and
reduced motion come from the player's `UserGameSettings` (defaults `Medium`
and false), and viewport display size classifies the camera's viewport width
as Small at 600 and below, Medium at 601 to 1200, and Large above 1200
(Inference from creator-docs' CSS comparison thresholds).
The derived
GuiService values do not fire property-changed signals when the viewport
resizes yet, and `IsActive` changes do not fire property-changed signals.

`@Name` in a `StyleRule.Selector` matches an instance with a live child
`StyleQuery` named `Name` whose `IsActive` is true, including as part of a
selector chain such as `@Wide Frame > TextButton` (an ancestor with the
active query).
Built-in selectors need no StyleQuery instance:
`@ReducedMotionEnabledTrue`, `@ReducedMotionEnabledFalse`,
`@PreferredInput<Item>`, `@PreferredTextSize<Item>` and
`@ViewportDisplaySize<Item>` compare the corresponding GuiService or
UserInputService value. `SetCondition` and `SetConditions` invalidate
styling and restyle linked trees before returning, so rules toggle
immediately.
A parent's `AbsoluteSize` change queues its subtree for the
next restyle; changes to camera `ViewportSize`, preferred input, text size,
reduced motion or viewport display size restyle every linked tree.
Query
property, name and parent changes also invalidate styling, and destroying
the query reverts its rules.

Code: `rook-lua`'s `api/methods/gui/styles.rs` (StyleQuery methods),
`styles/conditions.rs` (condition parsing, evaluation, environment and
built-in queries), `styles/selector.rs` (`@Query` compound filter) and
`styles/cascade.rs` (matching with active queries); GuiService derived
properties in `api/properties.rs`.

Evidence, recorded 2026-12-19 for BE-262: before the change
`out/be262-before.log` showed `StyleQuery:GetConditions is not implemented
in Rook yet`, `StyleQuery:GetCondition is not implemented in Rook yet`,
`StyleQuery:SetCondition is not implemented in Rook yet` and
`StyleQuery:SetConditions is not implemented in Rook yet`.
After the change:

- `cargo test --locked -p rook-lua-interface --lib tests::gui::styles` passed 6 tests:
  existing StyleBase and StyleSheet tests plus StyleQuery condition get/set,
  validity, copy, silent invalid name/type/enum cases, dictionary mixing,
  read-only IsActive, environment active/inactive and error paths; and
  `@Theme` selector toggling and reverting immediately, including after the
  query is destroyed.
- `cargo test --locked -p rook-engine tests::gui::styles` passed 3 tests; the
  new StyleQuery case on 320x600 and 1920x1080 checks active/inactive
  MaxSize/MinSize/AspectRatioRange queries, built-in
  `@ViewportDisplaySizeSmall`/`Large` rules, token-free bounds reflow,
  AbsoluteSize callback, visibility, TextBox focus, invalid condition calls
  leaving state intact, condition toggling and large query deactivation.
- `cargo test --locked -p rook-lua-interface --lib styles::selector` passed its parser
  tests including `@Query` chains; `rustfmt --edition 2024 --check` on the
  changed files passed; `npm run check` passed.
  Strict Clippy is blocked by
  unrelated concurrent edits (`rook-dom/src/opaque.rs` large enum variant and
  `rook-lua-space/src/api/methods/procedural_models.rs` single match); no Clippy
  findings remain in the changed style files.

Limits: condition thresholds and behavior are from creator-docs and Rook's
tests, not Studio measurements; `MaxSize`/`MinSize` component-wise
comparisons, empty conditions being active, viewport width thresholds,
threshold boundaries, and condition storage not serializing or replicating
are Inference; `::StyleQuery` pseudo-instances and nested query rules are not
implemented; GuiService derived properties and `IsActive` do not fire
property-changed signals; Studio comparison is pending.
Next tests: measure each condition's boundary values, empty-condition
IsActive, ViewportDisplaySize breakpoints, GuiService change signals and
serialization/clone behavior in Studio 0.749+.

### StyleRule property transitions

Written on 2026-12-19 from creator-docs StyleRule and Rook's tests.
Compared with Studio 0.751.0.7511598 Play on 2026-12-22 (harness `out/relay-coverage/world-batches/ui-runtime-play`, probe `style_rules`).

`StyleRule:SetPropertyTransition(property, transitionParams)` accepts a
`TweenInfo`, a `$Token` string, or `nil` to remove the property's
transition; an empty property is `Property name cannot be empty`, a
non-token string is `Transition token must start with $`, an empty token is
`Transition token cannot be empty`, and another value type is
`SetPropertyTransition expects a TweenInfo, $token string, or nil`.
`SetDefaultPropertyTransition(transitionParams)` is the same entry under the
`"*"` default key.
A number raises nothing there (measured), and changes nothing (Inference).
`GetDefaultPropertyTransition()` returns that entry or `nil`.
`GetPropertyTransitions()` returns a copy of the rule's table (keys are
property names plus `"*"` when a default is set) holding the original
`TweenInfo` or token strings; editing the copy does not change the rule.
`SetPropertyTransitions(dictionary)` atomically replaces the whole table:
`nil` values exclude their keys and `{}` clears everything including the
default; a non-table or an array raises `Unable to cast <kind> to Dictionary`, a non-string or empty key raises
`SetPropertyTransitions expects property names to be strings` or
`Property name cannot be empty`, and an invalid value raises
`SetPropertyTransitions expects a TweenInfo, $token string, or nil` while
leaving the previous transitions intact.
Calling them on another class is
`<name> is not a valid member of Frame "Frame"` and a dotted call is
`Expected ':' not '.' calling member function <name>`.

Matching rules' transitions merge with the same precedence as their
properties (higher priority, then later rule, wins each key).
A property
uses its explicit transition if present, otherwise the `"*"` default of the
matching rules; this lets a base rule's transition animate a change made by
a hover, state or query rule.
Changes to a styled property with a
transition interpolate over `Time` after `DelayTime` using `EasingStyle`
and `EasingDirection`; `RepeatCount` and `Reverses` are ignored, as
creator-docs say.
Supported interpolated types are numbers, booleans
(holding the start until the end), `Color3`, `Vector2`, `Vector3` and
`Color3uint8`, `UDim`, `UDim2`, `CFrame`, `Rect` and `NumberRange`; other
types snap immediately.
A new target value mid-transition starts again from
the current interpolated value, `GetStyled` reads the interpolated value,
layout and property signals see each step, and the transition steps on
Rook's frame clock until it finishes without any other change.
A script
write or `ResetPropertyToDefault` cancels a running transition.
When no
matching rule sets the property any more it snaps to default rather than
animating the removal (Inference).
Token strings are stored and returned,
but Rook's attribute store rejects `TweenInfo` attributes, so `$Token`
transitions currently resolve to no animation (known limitation).

Code: `rook-lua`'s `api/methods/gui/styles.rs` (StyleRule transition
methods), `styles/transition.rs` (specs, easing, interpolation, running
state) and `styles/cascade.rs` (transition merge and application).

Evidence, recorded 2026-12-19 for BE-263: before the change
`out/be263-before.log` showed `StyleRule:GetPropertyTransitions is not
implemented in Rook yet`, `StyleRule:SetPropertyTransition is not implemented
in Rook yet` and the same for the other transition methods.
After the change:

- `cargo test --locked -p rook-lua-interface --lib tests::gui::styles::style_rule_transitions`
  passed 2 tests: empty/copy/default/explicit/removal/replace/clear results
  and invalid input errors keeping previous transitions; and animated
  `BackgroundTransparency`, delayed `Rotation` (ignoring Reverses and
  RepeatCount), default transitions, and immediate snap after clearing
  transitions.
- `cargo test --locked -p rook-engine tests::gui::styles::style_rule_transitions`
  passed 1 test on 320x600 and 1920x1080: a Size transition's mid-animation
  bounds and final bounds, AbsoluteSize callback, default BackgroundTransparency
  transition, invalid input leaving transitions intact, visibility and
  TextBox focus.
- `rustfmt --edition 2024 --check` and `npm run check` passed on the changed
  files.
  Strict Clippy with the unrelated `rook-dom` large-enum-variant lint
  allowed reports only the concurrent `procedural_models.rs` single-match
  finding; no Clippy findings remain in the changed style files.

Limits: behavior and error text come from creator-docs and Rook's tests,
not Studio measurements; easing formulas are the same standard curves as
Rook's TweenService implementation, and transition ordering, snapping on
removal, unsupported-type snap and token limitations are Inference/unmeasured;
property names in transition methods are only checked non-empty, not that a
GUI class has that property; Studio comparison is pending.
Next tests: compare interpolation values, delay/easing timing, mid-flight
retargeting, removal behavior, property-name validation and TweenInfo token
attributes in Studio 0.749+.

## What Rook lacks

The members the CoreScripts call that Rook doesn't have, from the run
above, by calls:

| Calls | Members |
|---|---|
| Analytics and telemetry | `RbxAnalyticsService` (`SetRBXEventStream` 43, `GetPlaySessionId`, `GetSessionId`, `ReportCounter`), `EventIngestService:SendEventDeferred` |
| Roblox's app and website | `MessageBusService` (`Call`, `Publish`, `Subscribe`), `LinkingService:RegisterLuaUrl`, `SessionService:SessionExists`, `ThirdPartyUserService:IsSingleSignOnSupported`, `AchievementService:IsAvailable`, `CaptureService:RetrieveCaptures`, `InsertService:LoadLocalAsset` |
| Stored settings | `LocalStorageService` (`GetItem`, `WhenLoaded`) |
| Experiments | `IXPService` (`InitializeUserLayers`, `RegisterUserLayers`, `GetUserLayerLoadingStatus`) |
| Gamepad and keyboard navigation | `GuiService` (`AddKey` 22, `AddSpecialKey`, `SelectedCoreObject`) |
| The top bar's space | `GuiService:SetGlobalGuiInset`, `GuiService:SetTopbarInset`, `GuiService.CoreGuiFolder`, `CoreEffectFolder`, `SendCoreUiNotification` |
| Chat and voice | `TextChatService.ChatTranslationToggleEnabled`, `VoiceChatService:IsVoiceEnabledForUserIdAsync`, `AudioFocusService:GetFocusedContextId`, `FaceAnimatorService` |
| Other | `GuiService:GetNotificationTypeList`, `LocalizationService:GetCountryRegionForPlayerAsync`, `ScreenGui.OnTopOfCoreBlur`, `StarterPlayer.PlayerModuleStatus` |

Behavior the health bar and backpack still miss, from characters
([M9](../../roadmap/m9-characters.md)): `Humanoid.Died` and death (the
bar's dead state, the backpack clearing on respawn), regeneration,
`Player:RequestTool` (behind a flag and engine feature Studio has off),
and gamepad
and touch selection (`GuiService.SelectedCoreObject` is read on every
input and answers nil).

Game scripts need some of these too, and lacked them before this step;
these now work for both: `StarterGui:SetCore`, `GetCore` and
`SetCoreGuiEnabled`, `RunService:BindToRenderStep`, `TextService:GetTextSize`,
CollectionService's tag methods, `Teams:GetTeams`,
`PolicyService:GetPolicyInfoForPlayerAsync` (it now raises, see [chat permission and policy lookups](../scripting/platform-services.md#chat-permission-and-policy-lookups)), `Workspace:GetServerTimeNow`,
LocalizationTables and Translators, `DateTime`, `settings()` and
`UserSettings()`, and PlayerScripts' movement modes.

A game script's `GetTagged` leaves out what CoreGui holds, while `GetAllTags` still names its tags (measured in Studio 0.751, set `fix-runtime-rows`).

## GuiService state, notifications and selection groups

Written on 2026-12-18 from the local Creator Hub snapshot
(2026-12-18T01:11:29Z) and Rook's tests; only the parts that say so are
compared with Studio.

`GuiService`'s native client UI state lives per client DataModel in
`rook-lua`'s `api/methods/gui/service.rs` (`World.gui_service`).
A
server DataModel validates arguments, reports Studio's documented
defaults from getters and has no native UI, so its setters, inspect calls
and selection-group calls do nothing.
Each client has its own state; one
client's calls or callbacks never reach the server or another client.

### Settings and inspect menu

`GetEmotesMenuOpen` starts false, and `GetGameplayPausedNotificationEnabled`
and `GetInspectMenuEnabled` start true (creator-docs).
The three setters
take a required boolean; missing or nil is `Argument 1 missing or nil`,
and another type is `Unable to cast <type> to bool`.
A server keeps the emotes menu and pause notice it is given (Studio) and fires no event for them.
`GetInspectMenuEnabled` used to be hardcoded false in `core/flags.rs`,
contradicting creator-docs; it now reads the client state.

On a client, a setter that changes a value fires the RobloxScriptSecurity
event Roblox's own CoreScripts can connect to:
`EmotesMenuOpenChanged(isOpen)`, `NetworkPausedEnabledChanged(enabled)`
and `InspectMenuEnabledChangedSignal(enabled)`.
Setting the same value
again fires nothing.
A game script reads each of these events as a signal, and `Connect`, `Once`
and `Wait` raise `The current thread cannot connect '<name>' (lacking
capability RobloxScript)`, with `wait` for `Wait` (measured,
`restricted-events`).
The notification and pause behaviour those flags control
is not drawn.

With no CoreScript registering them, `SetCore("ResetButtonCallback")` is
taken and `GetCore("PointsNotificationsActive")` is true, as in a Studio client
(measured, BE-405).
Before the CoreScripts register their names, LocalScripts in ReplicatedFirst
and StarterPlayerScripts get `GetCore: <name> has not been registered by the
CoreScripts`, or the same with `SetCore`, for `ChatActive`,
`PointsNotificationsActive`, `AvatarContextMenuEnabled`, `TopbarEnabled` and
`ChatMakeSystemMessage`; five seconds later every one of them works (measured
in two plays of Studio 0.751.0.7511605 on 2026-12-27, BE-116).
`ResetButtonCallback` failing at that moment too is an Inference.

Either inspect call also sets `MenuIsOpen` and fires `MenuOpened` once, until
`CloseInspectMenu` clears it and fires `MenuClosed`, whether or not the inspect
menu is enabled (measured, BE-190).

`SetMenuIsOpen(open, menuName)` is `RobloxScriptSecurity` (API dump), so a game
script is refused; Roblox's menu calls it as it opens and closes. `MenuIsOpen`
is true while any named menu is open, and `MenuOpened` and `MenuClosed` fire
when that changes (inference: no probe can call it, so how Studio counts names
is unmeasured). The inspect menu counts as one of the names.
On a server the call returns nothing and changes nothing (inference: not
measured).

`InspectPlayerFromUserId(userId)` stores the numeric id and fires
`InspectPlayerFromUserIdWithCtxRequest(userId, "")` on a client.
`InspectPlayerFromHumanoidDescription(humanoidDescription, name)`
requires a live `HumanoidDescription` and a string name, stores it and
fires
`InspectPlayerFromHumanoidDescriptionRequest(humanoidDescription, name)`.
A wrong instance class or a destroyed description is rejected as `GuiService:InspectPlayerFromHumanoidDescription - Expected a HumanoidDescription object.` (Studio for the class).
Disabling the default
inspect menu does not block these explicit calls, as the Avatar Inspect
Menu guide tells places to disable the profile menu and then call
`InspectPlayerFromHumanoidDescription`. `CloseInspectMenu` drops the
stored target and fires `CloseInspectMenuRequest`.
The menu itself is
not drawn yet.

### Notifications

Compared with Studio on 2026-12-22 (probe `notifications`, client and
server). `GuiService:SendNotification` and
`GuiService:DismissNotification` check their argument types and then raise
`GuiService:SendNotification is not yet enabled!` or
`GuiService:DismissNotification is not yet enabled!`, and so does Rook.
Nothing is queued and no callback in the table runs.

### Selection groups

`AddSelectionParent(name, parent)` records the parent under `name` and
`AddSelectionTuple(name, ...)` records one or more vararg instances,
both only on clients.
A later call with the same name replaces the
group. `RemoveSelectionGroup(name)` removes a group and does nothing for
an absent name.
Names are required strings, every instance must be live
(`selectionParent has been destroyed` otherwise), and non-instances are
`Unable to cast value to Object` for `AddSelectionParent`.
`AddSelectionTuple` skips values that aren't instances, and needs only the
name (measured in Studio 0.751.0.7511598 Play on 2026-12-22, harness
`out/relay-coverage/world-batches/ui-runtime-play`, probe `guiselection`).
That it still records the instances among them is Inference.
The runtime keeps live unparented
tuple members alive until the group is removed; after a destroyed parent
or member is collected and the journal trimmed, `World::forget` drops
it.
Creator-docs state that gamepad navigation only considers members of
a selection group; Rook has no gamepad directional navigation yet (M19
step 3), so groups are validated and retained for that step but do not
steer movement or `GuiService:Select` today.

### StarterGui switches and core handlers

On 2026-12-20, two Studio 0.751.0.7511598 Play sessions rejected
reads and writes to `ClipsDescendantsSupportsRotation` and `RtlTextSupport`
as absent members.
Both server and client game scripts received
`PluginOrOpenCloud` denials for `VirtualCursorMode`.
The prior Rook
override allowed all three.
The paired evidence is in Banana Harness
under `out/relay-coverage/world-batches/levels-play`.
These probes do
not establish privileged access, rotated clipping, RTL layout or virtual
cursor rendering.

StarterGui's core methods already had native handlers in
`api/methods/core/core_gui.rs`; the regression tests now verify their
identity and access rules. `RegisterSetCore` and `RegisterGetCore` are
RobloxScriptSecurity, so game scripts get `The current thread cannot call
'<name>' (lacking capability RobloxScript)`, while compiled CoreScripts
register handlers that `SetCore`/`GetCore` call.
An unregistered name
raises `SetCore: <name> has not been registered by the CoreScripts` or
`GetCore: <name> has not been registered by the CoreScripts`.
A name that does not cast, such as `newproxy()`, reads as `nil` on a
client; on a server `SetCore` returns and `GetCore` never does (measured,
BE-405).
`GetCoreGuiEnabled` starts true for each `Enum.CoreGuiType`;
`SetCoreGuiEnabled` disables or enables one kind, or all kinds for `All`,
and fires the RobloxScriptSecurity `CoreGuiChangedSignal(coreGuiType,
enabled)` for Roblox's code (game scripts cannot access that event).
Passing a value that is not a `CoreGuiType` raises `invalid argument #1
to '<method>' (CoreGuiType expected, got string)`.
The test client's
StarterGui ScreenGui is copied into each player's PlayerGui; across
320x600 and 1920x1080 its scaled HUD kept the expected absolute bounds,
a resized panel laid its child out again, hiding the panel left the
child's own `Visible` true, and TextBox focus stayed on the box while
the switches changed and rejected bad input.

Code: `api/instance/lookup.rs` (scriptable StarterGui switches),
`api/methods/core/core_gui.rs` (core handlers and CoreGui enable state in
`World.core_gui_disabled`).

Evidence, recorded 2026-12-18 for BE-256: before the change,
`out/be256-before.log` showed reads and writes of all three switches
failing with `<name> is not a valid member of StarterGui "StarterGui"`.
After the change:

- `cargo test -p rook-lua-services -p rook-lua-interface --lib tests::gui::starter_gui` passed 3
  tests: switch identity/defaults/writes/Changed/reset and bad values;
  game-script validation and denied CoreScript-only calls; and a
  compiled CoreScript registering, calling and receiving
  `CoreGuiChangedSignal`.
- `cargo test -p rook-engine tests::gui::starter_gui` passed 1 test on
  two viewports (320x600 and 1920x1080): copied HUD identity, switch
  reads/writes, scaled bounds, resized layout invalidation, visibility
  and TextBox focus, and a rejected bad switch write.
- `node scripts/api-inventory.mjs` reports the three properties as
  `read-write` for game identity; strict Clippy for `rook-gui`,
  `rook-lua` and `rook-engine` libraries and rustfmt passed.

Limits: behavior and error text are from creator-docs and Rook's tests,
not Studio measurements; the three switches do not yet change clipping,
text direction or cursor rendering; service-property replication
between server and client and Studio's exact Changed/error timing are
unverified.
Next tests: compare default values, invalid-assignment
messages, Changed order and Enable/Disable effects in Studio 0.749+.

### Evidence and limits

Recorded 2026-12-18 while implementing BE-190.
Before the change, every
listed method except `GetInspectMenuEnabled` raised
`GuiService:<name> is not implemented in Rook yet` on both sides and
`GetInspectMenuEnabled` returned false on a client (probe log
`out/be190-before.log`).
After the change:

- `cargo test -p rook-engine tests::gui::gui_service` passed 6 tests,
  before the notification lifecycle and its 2 tests were removed:
  state defaults, validation and per-client/server isolation; inspect argument validation and denied
  RobloxScript events; selection-group argument validation; and two
  viewport sizes (320x600 and 1920x1080) where a ScreenGui under
  `PlayerGui` kept the same absolute bounds and TextBox focus while every
  GuiService call and callback ran.
- `cargo test -p rook-lua-interface tests::gui::service` passed 3 tests: client
  state and cleanup after destruction/collection, and a compiled CoreScript
  receiving the change and request events.
- `cargo test -p rook-lua tests::scripting::members` keeps the
  unimplemented-member accounting and the inert-member documentation
  check passing.

Limits: the behavior is grounded in creator-docs and `members.json`, not
measured in Studio; native inspect, emotes and paused
windows are not drawn; selection-group
navigation await a native UI/input path; Studio comparison is pending.
Next tests: compare these defaults, errors, event order and callback
timing against Studio 0.749+ on a client and server; measure native toast
and inspect-menu geometry before drawing them; connect selection groups
to M19's gamepad navigation.

## CoreGuiConfiguration

`CoreGuiConfiguration` is a service a place does not hold until `GetService` asks for it.
It then holds a `CapturesViewConfiguration`, a `PlayerListConfiguration` and a `SelfViewConfiguration`, each named after its class, which `Instance.new` refuses to make.
`PlayerListConfiguration.Open` starts true and the other two false.
The service's properties of those names read nil, and `GetService` of one of the three returns nil without an error (Studio 0.751, set `sweep-coreui`; the last is not done in Rook).
