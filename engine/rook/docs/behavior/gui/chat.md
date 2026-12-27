# Chat

Checked against Studio 0.744 on 2026-10-23.

[M8](../../roadmap/m8-gui.md) step 10: TextChatService, which Roblox's
chat window and bubbles and games' chat code run on.
Checked by running
Roblox's own chat CoreScripts ([Roblox's core scripts](core-scripts.md))
on Studio 0.744's install on 2026-10-23 with a place that sends a message
and a system message; looks from `rook-player --core-scripts --screenshot`.

Code: setting up in `rook-engine`'s `chat.rs`, messages in `rook-lua`'s
`api/luau/text_chat.luau` and `api/methods/gui/text_chat.rs`, and the
TextChatService and TextChannel members that read the world in
`api/methods/chat/text_chat.rs`.

## Setting up

- A server's TextChatService holds `ChatWindowConfiguration`,
  `ChatInputBarConfiguration`, `BubbleChatConfiguration` and
  `ChannelTabsConfiguration` (Inference: new places save them, and
  Roblox's chat window reads them in places saved before they existed).
- On a client, writing `Enum.KeyCode.Unknown` to
  `ChatInputBarConfiguration.KeyboardKeyCode` keeps the key it had; a
  server's write takes (measured in Studio 0.751 Play, probes `chatkey` and
  `sweep_05`; Studio's client also fires the change signal twice, which Rook
  does not).
- `ChatVersion` stays what the place saves.
  Unset in a file it reads
  LegacyChatService (Studio 0.746), so every old place is on the
  [legacy chat](#the-legacy-chat). `Chat.IsAutoMigrated` reads false
  (Inference: Roblox's servers migrate a live experience, which nothing
  does to a local one; its value at the identities Studio's tools run at
  couldn't be read).
- With `CreateDefaultTextChannels` (Confirmed: creator-docs
  TextChatService) on a place that isn't on the legacy chat, a
  `TextChannels` folder holds `RBXGeneral` and
  `RBXSystem`, and each joining player gets a TextSource in both, named
  after them, with their `UserId` and `CanSend`.
  A player who leaves takes their TextSources with them (Inference).
- `SendAsync` and `DisplaySystemMessage` on a channel outside TextChatService raise `SendAsync error: TextChannel not a descendant of TextChatService` and its `DisplaySystemMessage` form, on either side (Studio, probe `chat_send`, harness `out/relay-coverage/studio-queue-3`, set `newer-members`).
- On a LegacyChatService place `DisplaySystemMessage` raises `TextChatService is not enabled. Check TextChatService.ChatVersion and make sure it is not set as ChatVersion.LegacyChatService.` (same set, probe `chat_timestamp`).
  A LegacyChatService place has no `TextChannels` folder on either side (same set, probe `chat_send`, Studio).
- Translating needs Roblox's servers, so each client's
  `ChatTranslationEnabled` is off and the chat window's translation tip
  counts as seen.
- `CanUserChatAsync` (on TextChatService and the legacy Chat) raises for every user: Rook has no permission data ([chat permission and policy lookups](../scripting/platform-services.md#chat-permission-and-policy-lookups)).
- Each client's own Player has `ChatAvailabilityStatus` `Enabled`: a
  local player is never region-locked, age-gated or kept from chat by
  settings.
  The property is hidden and not replicated, so the client sets
  it, and only on its own player.
  Roblox's chat window shows its input bar
  and no notice for `Enabled`; with `Ineligible` or the empty default it
  hides the bar and says "You can only view system messages here.",
  though `/` still focuses a box that sends (Rook, with Studio
  0.747's CoreScripts, 2026-11-13).
  Studio's play mode shows the bar and
  sends to RBXGeneral on a Baseplate (Studio 0.744); the property itself is
  RobloxScriptSecurity, which Studio's tools can't read, so `Enabled` is
  the value that gives the same window (Inference).
  With the CoreScripts, the failing permission lookup now disables the bar
  whatever the status reads ([CoreScripts](core-scripts.md)).

## The legacy chat

Roblox's legacy chat does not work in Rook: its scripts treat a failed [permission lookup](../scripting/platform-services.md#chat-permission-and-policy-lookups) as "may not chat", and Rook's lookups always fail.
The bar reads "To chat in game, turn on chat in your Privacy Settings.", a sent message is answered with "Your chat settings prevent you from sending messages." and is not delivered (headless run with `--core-scripts`).
By reading `ServerCoreScripts.rbxm`, delivery between players and whispers are refused too.
The rest of this section says what Roblox's scripts set up.

What a server does for a place on `ChatVersion` LegacyChatService with
`Chat.LoadDefaultChat` on, from Roblox's `ServerStarterScript`,
`ChatWindowInstaller` and `ChatServiceInstaller`, checked in Studio 0.746
on a legacy copy of a Baseplate.
Code: `rook-engine`'s `chat/legacy.rs`.

- It happens after the place's first scripts start: they find no
  `ChatServiceRunner` in ServerScriptService, and one that waits for it
  gets it.
- What the Chat service saves is kept, a fork of Roblox's chat among them.
  What's missing comes from Roblox's `models/ServerCoreScripts.rbxm`, the
  same way as the [CoreScripts](core-scripts.md): only builds with
  developer overrides, with `coreScripts` on, load it.
- `ChatServiceRunner` is copied to ServerScriptService, `ChatScript` and
  `BubbleChat` to StarterPlayerScripts, each unless one of that name is
  there.
  A script waits for those copies, so a place's saved forks are
  copied with no Roblox file at all.
- A place with no fork needs that file: without it nothing makes a runner,
  and a script waiting for one waits forever, until Rook has its own
  ([M18 step 4](../../roadmap/m18-offline-content.md)).
- What Roblox's file made isn't saved with the place (`Archivable` off),
  which doesn't stop a player getting StarterPlayerScripts' copies.
- Clients see what the Chat service holds, though the API dump marks the
  service NotReplicated: the window waits for `ClientChatModules` there.
- `Players.ClassicChat` is true and `Players.BubbleChat` false, as Studio
  reads them for a place.
  The window starts only if one is on.
- The window tells the server what's said with `Players:Chat`, which fires
  `Player.Chatted`.
  Its messages travel by the runner's own remotes.

`Chat:Chat` (bubbles a script makes) fires `Chat.Chatted`; see the
[Chat service API](chat-api.md).

## Messages

- `TextChannel:SendAsync(text, metadata)` on a client fires
  `TextChatService.SendingMessage` with a TextChatMessage whose `Status`
  is Sending and returns it; the message goes to the server only when the
  local player's TextSource in that channel `CanSend`.
  Before it returns,
  the message passes `OnIncomingMessage` as a delivered one does, so a
  game's styling (a colored name) is on it before the chat window shows
  it (Studio 0.747).
  The server's copy arrives later as a new
  TextChatMessage with the same `MessageId`; the returned one stays
  Sending.
- The server fires `Player.Chatted`, then delivers it to every client, or
  to those the channel's `ShouldDeliverCallback` doesn't refuse.
- On each client the message (Status Success, the server's `Timestamp`,
  `PrefixText` the speaker's display name and a colon) passes the
  service's `OnIncomingMessage`, then the channel's, whose returned
  TextChatMessageProperties replace its `PrefixText` and `Text` (the
  channel's sees what the service's returned, Studio 0.747), and fires
  `MessageReceived` on the channel and the service.
- `DisplaySystemMessage` makes a message on that client alone, without a
  TextSource.
- Messages aren't filtered: a local server has no one to filter for.
- The speaker's name reaches Roblox's chat window only through
  `PrefixText` (Inference: the window draws it before the text, colored).

- `TextChatMessage.Timestamp` is the UTC time the message was sent, a DateTime a script may read and write (Creator Hub).
  Writing it fires no `Changed` in Rook, and any other type raises `Unable to assign property Timestamp. DateTime expected, got <type>` (Inference).
  The harness probe `studio-queue-3/newer-members/chat_timestamp` asks Studio.

## Commands

Written from the Creator Hub page of `TextChatCommand`, without a Studio check.

- An enabled TextChatCommand anywhere under TextChatService is tried on each message sent with `SendAsync`.
  Under a TextChannel it answers only that channel.
- `MatchMode` says how the message must hold `PrimaryAlias` or `SecondaryAlias`, ignoring case.
  `StartsWith` needs the alias first, with a space or nothing after it.
  `Exact` needs the message to be the alias.
  `WholeWord` needs the alias as a word of its own, with a space or nothing before it and a space, punctuation or nothing after it.
  `Exact` and `WholeWord` ignore an alias shorter than two characters.
- `Triggered` fires on the sender's client and on the server.
- With `DeliverMessage` false, its default, `Triggered` gets the whole message, and no client receives it.
  With `DeliverMessage` true, it gets the alias that matched, and the message is delivered.
- When one message matches commands of both kinds, only those that keep the message fire.
- `SendAsync` of a kept message never returns (measured, `sweep-rules-chat` and `services-textchat`).

Inference:

- `SendingMessage` and `OnIncomingMessage` do not run for a kept message.
- The server fires `Player.Chatted` before it looks for commands, kept messages included.
- Each side looks for its own commands, so a message kept only by a command the client made still reaches the server and is delivered.
- A sender whose TextSource cannot send triggers nothing.

In the harness set `studio-queue-3/newer-members`, `chat_commands` reads the defaults and the modes, and `chat_send` sends eight messages past commands the client made.

## TextChatService methods

- `CanUsersDirectChatAsync(requesterUserId, userIds)` answers on both sides, and an empty list raises `At least one user ID must be provided` (measured).
  The requester must be a player in the server, or it raises; ids not in
  the server are ignored, and the result is the requested ids that are in
  it, in the order given.
  Locally every user in the server can direct chat
  with every other: there is no age-check or parental-control data, so
  Rook refuses no one it knows (Inference: Roblox's own answer comes from
  its servers).
- `DisplayBubble(partOrCharacter, message)` works on servers and clients (Studio).
  It takes a part, or a Model with a Humanoid, inside Workspace, and refuses other targets and an empty message (Studio; that a character needs a Humanoid is Inference).
  It makes a
  TextChatMessage with `Text`, Status Success, a `MessageId`, empty
  `PrefixText` and `Metadata`, no `TextSource` or `TextChannel`, and the
  current `Timestamp`.
  When `OnBubbleAdded` is bound, it gets the message
  and the part first; then `BubbleDisplayed` fires with the part and the
  message, before the call returns.
  Nothing draws the bubble yet.
- `GetChatGroupsAsync(players)` raises `TextChatService:GetChatGroupsAsync is disabled.` on both sides, as Studio does without the Chat & Voice Groups setting (measured).
  It invents no group ids.
- `CanUserChatAsync` and `CanUsersChatAsync` never answer ([chat permission and policy lookups](../scripting/platform-services.md#chat-permission-and-policy-lookups)); TextChannel delivery does not ask them.

## TextChannel lifecycle

- TextSources are a channel's participants. `AddUserAsync(userId)` on the
  server makes one named the player's `DisplayName` with their `UserId`
  and `CanSend` true, and returns it with true; an existing one comes back
  with false; a user who isn't in the server gives nil, false.
  `TextSource.Destroy` removes it, and the next call makes a new one.
- `AddPlayersOnJoin` (false unless set) makes a channel take every player
  who joins afterwards; a server sets it on a channel it made.
- `SetDirectChatRequester(player)` takes one request per channel; a second call is refused (Studio).
  Only a server may call it on a channel under TextChatService.
  `DirectChatRequester` still reads nil and no TextSource is added, as in an offline Studio.
  Rook keeps the request hidden, and such a channel delivers only to its TextSources that can direct chat with the requester (Inference).
- `SendAsync` and `DisplaySystemMessage` are client methods, and
  `MessageReceived` fires only on clients. `SendAsync` sends nothing when
  its metadata is longer than 200 characters and returns a message with
  empty `Text` and `Metadata` (Inference: Status Success).
  A sender with no
  TextSource, or one whose `CanSend` is false, gets Status
  InvalidTextChannelPermissions. `DisplaySystemMessage` makes a message on
  that client alone and fires the channel's then the service's
  `MessageReceived`.

## Details

- TextSource's `UserId` is NotReplicated in the API dump but reaches
  clients ([replication](../replication.md)): Roblox's chat window finds
  the local player's TextSource by it.
- `tostring` of a DateTime gives its Unix milliseconds (Inference: Roblox's
  bubble chat orders bubbles by `tonumber(tostring(timestamp):sub(-9))`).
