-- TextChatService's messages (creator-docs "In-experience text chat").
-- A client's SendAsync announces the message (SendingMessage) and sends
-- it to the server through TextChatService; the server checks the
-- sender's TextSource may send, fires Player.Chatted, and delivers it to
-- every client (or those ShouldDeliverCallback lets through), where
-- OnIncomingMessage (the service's, then the channel's) may restyle it
-- and MessageReceived fires on the channel and the service. Messages
-- aren't filtered: a local server has no one to filter for.
local std = ...
local game, Enum, DateTime = std.game, std.Enum, std.DateTime
local pcall, ipairs = std.pcall, std.ipairs
local new_instance, set, fire, get_callback, send, requester_of =
	std.new_instance, std.set_internal, std.fire, std.get_callback, std.chat_send, std.chat_requester

local chat = game:GetService("TextChatService")
local players = game:GetService("Players")
local run = game:GetService("RunService")

local api = {}

local count = 0
local function newId()
	count += 1
	return string.format("%08x-%04x", math.random(0, 0x7fffffff), count)
end

local function sourceFor(channel, userId)
	for _, child in ipairs(channel:GetChildren()) do
		if child:IsA("TextSource") and child.UserId == userId then
			return child
		end
	end
	return nil
end

local function message(channel, source, text, metadata, id, status, millis)
	local m = new_instance("TextChatMessage")
	set(m, "Text", text)
	set(m, "TextChannel", channel)
	set(m, "TextSource", source)
	set(m, "MessageId", id)
	set(m, "Metadata", metadata or "")
	-- Inference: Roblox's chat window shows the speaker's name only
	-- through PrefixText, as "Name:".
	local player = source and players:GetPlayerByUserId(source.UserId)
	set(m, "PrefixText", player and player.DisplayName .. ":" or "")
	set(m, "Status", status)
	set(m, "Timestamp", DateTime.fromUnixTimestampMillis(millis or DateTime.now().UnixTimestampMillis))
	return m
end

-- The service's OnIncomingMessage, then the channel's, may give
-- TextChatMessageProperties whose PrefixText and Text replace the
-- message's (creator-docs TextChannel.OnIncomingMessage). Observed in
-- Studio 0.747: the channel's sees what the service's returned.
local function restyle(channel, m)
	for _, owner in ipairs({ chat, channel }) do
		local callback = get_callback(owner, "OnIncomingMessage")
		if callback then
			local ok, props = pcall(callback, m)
			if ok and typeof(props) == "Instance" then
				if props.PrefixText ~= "" then
					set(m, "PrefixText", props.PrefixText)
				end
				if props.Text ~= "" then
					set(m, "Text", props.Text)
				end
			end
		end
	end
end

local function receive(channel, m)
	restyle(channel, m)
	fire(channel, "MessageReceived", m)
	fire(chat, "MessageReceived", m)
end

local modes = Enum.TextChatCommandMatchMode

local function startsWith(text, alias)
	local after = string.sub(text, #alias + 1, #alias + 1)
	return string.sub(text, 1, #alias) == alias and (after == "" or after == " ")
end

local function hasWord(text, alias)
	local first, last = string.find(text, alias, 1, true)
	while first do
		local before = string.sub(text, first - 1, first - 1)
		local after = string.sub(text, last + 1, last + 1)
		if (first == 1 or string.find(before, "%s")) and (after == "" or string.find(after, "[%s%p]")) then
			return true
		end
		first, last = string.find(text, alias, first + 1, true)
	end
	return false
end

local function matches(mode, text, alias)
	if mode == modes.StartsWith then
		return alias ~= "" and startsWith(text, alias)
	end
	if #alias < 2 then
		return false
	end
	if mode == modes.Exact then
		return text == alias
	end
	return hasWord(text, alias)
end

local function matchedAlias(command, text)
	for _, alias in ipairs({ command.PrimaryAlias, command.SecondaryAlias }) do
		if matches(command.MatchMode, text, string.lower(alias)) then
			return alias
		end
	end
	return nil
end

local function runCommands(channel, source, text)
	local lowered = string.lower(text)
	local found, sinks = {}, false
	for _, command in ipairs(chat:GetDescendants()) do
		if command:IsA("TextChatCommand") and command.Enabled then
			local scope = command:FindFirstAncestorWhichIsA("TextChannel")
			local alias = (scope == nil or scope == channel) and matchedAlias(command, lowered)
			if alias then
				table.insert(found, { command = command, alias = alias, delivers = command.DeliverMessage })
				sinks = sinks or not command.DeliverMessage
			end
		end
	end
	for _, match in ipairs(found) do
		if not sinks then
			fire(match.command, "Triggered", source, match.alias)
		elseif not match.delivers then
			fire(match.command, "Triggered", source, text)
		end
	end
	return sinks
end

local function requireUnderChat(channel, member)
	if not channel:IsDescendantOf(chat) then
		error(member .. " error: TextChannel not a descendant of TextChatService", 0)
	end
end

function api.sendAsync(channel, text, metadata)
	requireUnderChat(channel, "SendAsync")
	if not run:IsClient() then
		error("TextChannel:SendAsync can only be called on the client", 0)
	end
	local player = players.LocalPlayer
	local source = player and sourceFor(channel, player.UserId)
	local id = newId()
	if typeof(metadata) == "string" and #metadata > 200 then
		return message(channel, source, "", "", id, Enum.TextChatMessageStatus.Success)
	end
	local m = message(channel, source, text, metadata, id, Enum.TextChatMessageStatus.Sending)
	local canSend = source and source.CanSend
	if canSend and runCommands(channel, source, text) then
		send("server", channel, text, metadata or "", id)
		coroutine.yield()
	end
	-- Observed in Studio 0.747: the sender's own copy is restyled before
	-- SendAsync returns, so the chat window never shows it unstyled (a
	-- game's colored name) while the server's copy is on its way.
	restyle(channel, m)
	fire(chat, "SendingMessage", m)
	if canSend then
		send("server", channel, text, metadata or "", id)
	else
		set(m, "Status", Enum.TextChatMessageStatus.InvalidTextChannelPermissions)
	end
	return m
end

function api.displaySystemMessage(channel, text, metadata)
	requireUnderChat(channel, "DisplaySystemMessage")
	if not run:IsClient() then
		error("TextChannel:DisplaySystemMessage can only be called on the client", 0)
	end
	if chat.ChatVersion == Enum.ChatVersion.LegacyChatService then
		error("TextChatService is not enabled. Check TextChatService.ChatVersion and make sure it is not set as ChatVersion.LegacyChatService.", 0)
	end
	local m = message(channel, nil, text, metadata, newId(), Enum.TextChatMessageStatus.Success)
	receive(channel, m)
	return m
end

function api.addUserAsync(channel, userId)
	if not run:IsServer() then
		error("TextChannel:AddUserAsync can only be called on the server", 0)
	end
	local found = sourceFor(channel, userId)
	if found then
		return found, false
	end
	local player = players:GetPlayerByUserId(userId)
	if not player then
		return nil, false
	end
	local source = new_instance("TextSource")
	source.Name = player.DisplayName
	set(source, "UserId", userId)
	set(source, "CanSend", true)
	source.Parent = channel
	return source, true
end

-- Client: `Players:Chat`, how the legacy window tells the server what the
-- local player said, for Player.Chatted; its own messages go by remotes.
function api.playersChat(text)
	send("server", "chatted", text)
end

local function canDirectChat(requester, target)
	if not requester then
		return true
	end
	if requester.UserId == target.UserId then
		return true
	end
	local ok, eligible = pcall(function()
		return chat:CanUsersDirectChatAsync(requester.UserId, { target.UserId })
	end)
	return ok and #eligible > 0
end

function api.onServer(player, channel, text, metadata, id)
	if channel == "chatted" then
		if typeof(text) == "string" then
			fire(player, "Chatted", text)
		end
		return
	end
	if typeof(channel) ~= "Instance" or not channel:IsA("TextChannel") or typeof(text) ~= "string" then
		return
	end
	local source = sourceFor(channel, player.UserId)
	if not source or not source.CanSend then
		return
	end
	fire(player, "Chatted", text)
	if runCommands(channel, source, text) then
		return
	end
	local millis = DateTime.now().UnixTimestampMillis
	local deliver = get_callback(channel, "ShouldDeliverCallback")
	local requester = requester_of(channel)
	if not deliver and not requester then
		send("all", channel, player.UserId, text, metadata, id, millis)
		return
	end
	local m = message(channel, source, text, metadata, id, Enum.TextChatMessageStatus.Success, millis)
	for _, target in ipairs(channel:GetChildren()) do
		if target:IsA("TextSource") then
			local recipient = players:GetPlayerByUserId(target.UserId)
			if recipient and canDirectChat(requester, target) then
				local yes = true
				if deliver then
					local ok, result = pcall(deliver, m, target)
					yes = ok and result ~= false
				end
				if yes then
					send(recipient, channel, player.UserId, text, metadata, id, millis)
				end
			end
		end
	end
end

-- Client: a message the server delivered.
function api.onClient(channel, userId, text, metadata, id, millis)
	if typeof(channel) ~= "Instance" then
		return
	end
	local source = sourceFor(channel, userId)
	receive(channel, message(channel, source, text, metadata, id, Enum.TextChatMessageStatus.Success, millis))
end

-- Server: everyone may chat in the default channels.
function api.playerAdded(player)
	for _, channel in ipairs(chat:GetDescendants()) do
		if channel:IsA("TextChannel") and channel.AddPlayersOnJoin then
			api.addUserAsync(channel, player.UserId)
		end
	end
	local folder = chat:FindFirstChild("TextChannels")
	if not folder then
		return
	end
	for _, name in ipairs({ "RBXGeneral", "RBXSystem" }) do
		local channel = folder:FindFirstChild(name)
		if channel then
			api.addUserAsync(channel, player.UserId)
		end
	end
end

return api
