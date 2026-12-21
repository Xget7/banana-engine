-- Context snapshots contain only primitive keys and values, so shallow
-- copies keep callers, event handlers and history independent.
local std = ...
local levels = Enum.MessageType
local api = {}
-- Child references retain their ancestors. The path index owns no loggers.
local paths = std.setmetatable({}, { __mode = "v" })
local parents = std.setmetatable({}, { __mode = "k" })
local function fail(message)
	std.error(message, 0)
end

local function check(self)
	if parents[self] then return end
	if std.typeof(self) ~= "Instance" or not self:IsA("LogService") then
		fail("Expected LogService receiver")
	end
end

-- Local limits until the Studio thresholds have been measured.
local MAX_PATH_BYTES, MAX_LOGGERS = 1024, 1024
local function logger_name(name)
	if name == nil then fail("Argument 1 missing or nil") end
	if std.type(name) == "number" then
		name = std.tostring(name)
	elseif std.type(name) ~= "string" then
		fail("Invalid logger name")
	end
	if #name == 0 then fail("Logger name cannot be empty") end
	if std.string.find(name, "[.%c]") then fail("Invalid logger name") end
	return name
end

function api.GetLogger(self, name)
	check(self)
	name = logger_name(name)
	local path = if parents[self] then self.FullPath .. "." .. name else name
	if #path > MAX_PATH_BYTES then fail("Logger path too long") end
	if paths[path] then return paths[path] end
	local count = 0
	for _ in std.next, paths do count += 1 end
	if count >= MAX_LOGGERS then fail("Too many loggers") end
	local logger = std.new_logger(name, path)
	paths[path] = logger
	parents[logger] = self
	return logger
end

local function primitive(value)
	local kind = std.typeof(value)
	if kind == "number" or kind == "string" or kind == "boolean" then return value end
	if parents[value] then return value.FullPath end
	if kind == "Instance" then return value:GetFullName() end
	if kind == "function" then return "<function>" end
	return std.tostring(value)
end

local function snapshot(context)
	if context == nil then return nil end
	if std.type(context) ~= "table" then fail("Expected a log context table") end
	local values = {}
	for k, v in std.next, context do
		if std.type(k) == "string" then
			values[k] = primitive(v)
		elseif std.type(k) == "number" then
			local key = std.tostring(k)
			if values[key] == nil then values[key] = primitive(v) end
		end
	end
	return values
end

-- Scan once so braces inserted by a replacement are never interpreted.
local function render(template, context)
	local result = {}
	local i = 1
	while i <= #template do
		local start = std.string.find(template, "[{}]", i)
		if not start then std.table.insert(result, std.string.sub(template, i)) break end
		std.table.insert(result, std.string.sub(template, i, start - 1))
		local brace = std.string.sub(template, start, start)
		local nextChar = std.string.sub(template, start + 1, start + 1)
		if brace == nextChar then
			std.table.insert(result, brace)
			i = start + 2
		elseif brace == "{" then
			local stop = std.string.find(template, "}", start + 1, true)
			if not stop then std.table.insert(result, std.string.sub(template, start)) break end
			local key = std.string.sub(template, start + 1, stop - 1)
			local value = if context then context[key] else nil
			std.table.insert(result, if value == nil then std.string.sub(template, start, stop) else std.tostring(value))
			i = stop + 1
		else
			std.table.insert(result, brace)
			i = start + 1
		end
	end
	return std.table.concat(result)
end

local function cast_name(value)
	local kind = std.typeof(value)
	if kind == "number" then return "double" end
	if kind == "boolean" then return "bool" end
	if kind == "table" then
		if value[1] ~= nil or std.next(value) == nil then return "Array" end
		return "Dictionary"
	end
	if kind == "EnumItem" then return "EnumItem" end
	return kind
end

function api.Log(self, level, template, context)
	check(self)
	if level == nil then fail("Argument 1 missing or nil") end
	if level ~= levels.MessageOutput and level ~= levels.MessageWarning
		and level ~= levels.MessageError and level ~= levels.MessageInfo then
		fail("Unable to cast " .. cast_name(level) .. " to MessageType")
	end
	if template == nil then fail("Argument 2 missing or nil") end
	if std.type(template) == "number" then
		template = std.tostring(template)
	elseif std.type(template) ~= "string" then
		fail("Expected a message string")
	end
	local values = snapshot(context)
	local message = render(template, values)
	local from_logger = parents[self] ~= nil
	local origin = if from_logger then self.FullPath else nil
	local fields = { logger = origin, context = values and std.table.clone(values) }
	local record = not (level == levels.MessageError and not from_logger)
	std.emit_log(level.Name, message, fields, values and std.table.clone(values), record)
	local node = self
	while parents[node] do
		std.fire(node, "MessageOut", message, level, values and std.table.clone(values))
		node = parents[node]
	end
	if level == levels.MessageError and not from_logger then
		local failure = { message = message, template = template, context = values, stack = std.log_stack() }
		std.error(std.setmetatable(failure, { __tostring = function(e) return e.message end }), 0)
	end
end

for name, level in std.next, {
	Output = levels.MessageOutput, Info = levels.MessageInfo,
	Warn = levels.MessageWarning, Error = levels.MessageError,
} do
	api[name] = function(self, message, context) api.Log(self, level, message, context) end
end

function api.GetLogHistory(self)
	check(self)
	local entries = std.log_history()
	for _, entry in std.next, entries do
		if entry.context then entry.context = std.table.clone(entry.context) end
	end
	return entries
end

local function user_id(user)
	if std.typeof(user) == "Instance" and user:IsA("Player") then
		return user.UserId
	end
	if std.type(user) == "number" and user == user and user >= 0 and user % 1 == 0 then
		return user
	end
	return nil
end

function api.GetLogHistoryAsync(self, user)
	check(self)
	if user == nil then fail("Argument 1 missing or nil") end
	local id = user_id(user)
	if id == nil then fail("Expected User") end
	if not std.game:GetService("RunService"):IsClient() then
		fail("RemoteLogsUnavailable")
	end
	local player = std.game:GetService("Players").LocalPlayer
	if not player or player.UserId ~= id then
		fail("RemoteLogsUnavailable")
	end
	local entries = api.GetLogHistory(self)
	std.task.wait()
	return entries
end

function api.ClearOutput(self)
	check(self)
	std.clear_history()
end

return api
