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

local function live_loggers()
	local count = 0
	for _ in std.next, paths do count += 1 end
	return count
end

function api.GetLogger(self, name)
	check(self)
	name = logger_name(name)
	local path = if parents[self] then self.FullPath .. "." .. name else name
	if #path > MAX_PATH_BYTES then fail("Logger path too long") end
	if paths[path] then return paths[path] end
	local count = live_loggers()
	while count >= MAX_LOGGERS do
		std.collect_loggers()
		local remaining = live_loggers()
		if remaining == count then fail("Too many loggers") end
		count = remaining
	end
	local logger = std.new_logger(name, path)
	paths[path] = logger
	parents[logger] = self
	return logger
end

local kept = { number = true, string = true, boolean = true, Vector3 = true, EnumItem = true }

local function copy(value, seen)
	if std.type(value) ~= "table" then return value end
	seen = seen or {}
	if seen[value] then return seen[value] end
	local result = {}
	seen[value] = result
	for k, v in std.next, value do result[k] = copy(v, seen) end
	return result
end

local function stored(value, seen)
	local kind = std.typeof(value)
	if kept[kind] then return value end
	if kind == "table" then
		if seen[value] then return seen[value] end
		local result = {}
		seen[value] = result
		for k, v in std.next, value do result[stored(k, seen)] = stored(v, seen) end
		return result
	end
	if parents[value] then return std.tostring(value) end
	if kind == "Instance" then return value:GetFullName() end
	if kind == "function" then return "<function>" end
	return std.tostring(value)
end

local function snapshot(context)
	if std.type(context) ~= "table" then return nil end
	local values, seen = {}, {}
	for k, v in std.next, context do
		if std.type(k) == "string" then
			values[k] = stored(v, seen)
		elseif std.type(k) == "number" then
			local whole = std.math.modf(k)
			local key = std.tostring(whole + 0)
			if context[key] == nil then values[key] = stored(v, seen) end
		end
	end
	return values
end

-- Scan once so braces inserted by a replacement are never interpreted.
local function render(template, context)
	if std.type(context) ~= "table" then return template end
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
			local value = context[key]
			std.table.insert(result, if value == nil then std.string.sub(template, start, stop) else std.tostring(value))
			i = stop + 1
		else
			std.table.insert(result, brace)
			i = start + 1
		end
	end
	return std.table.concat(result)
end

local function script_stack()
	local frames = { "Stack Begin" }
	for frame in std.string.gmatch(std.log_stack(), "[^\n]+") do
		local chunk, line, rest = std.string.match(frame, "^([^%[].*):(%d+)(.*)$")
		if chunk then
			local name = std.string.match(rest, "^ function (.+)$")
			std.table.insert(frames, `Script '{chunk}', Line {line}{if name then " - function " .. name else ""}`)
		end
	end
	std.table.insert(frames, "Stack End")
	return std.table.concat(frames, "\n")
end

local function message_type(level)
	for _, item in levels:GetEnumItems() do
		if level == item or level == item.Name or level == item.Value then return item end
	end
	return nil
end

local function cast_name(value)
	local kind = std.typeof(value)
	if kind == "number" then return "double" end
	if kind == "boolean" then return "bool" end
	if kind == "table" then
		if value[1] ~= nil or std.next(value) == nil then return "Array" end
		return "Dictionary"
	end
	if kind == "EnumItem" then return std.tostring(value.EnumType) end
	return kind
end

function api.Log(self, level, template, context)
	check(self)
	if level == nil or template == nil then fail("Argument 2 missing or nil") end
	local item = message_type(level)
	if not item then fail("Unable to cast " .. cast_name(level) .. " to MessageType") end
	level = item
	template = std.tostring(template)
	local values = snapshot(context)
	local message = render(template, context)
	if level == levels.MessageError and not parents[self] then
		local failure = { message = message, template = template, context = values, stack = script_stack() }
		std.raised_logs[std.coroutine.running()] = {
			message = message,
			fields = { context = copy(values), event = copy(values) },
		}
		std.error(std.setmetatable(failure, { __tostring = function(e) return e.message end }), 0)
	end
	local origin = if parents[self] then self.FullPath else nil
	local fields = { logger = origin, context = copy(values) }
	std.emit_log(level.Name, message, fields, copy(values))
	local node = self
	while parents[node] do
		std.fire(node, "MessageOut", message, level, copy(values))
		node = parents[node]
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
		if entry.context then entry.context = copy(entry.context) end
	end
	return entries
end

function api.GetLogHistoryAsync(self, user)
	if not parents[self] and (std.typeof(self) ~= "Instance" or not self:IsA("LogService")) then
		fail("Expected ':' not '.' calling member function GetLogHistoryAsync")
	end
	if user == nil then fail("Argument 1 missing or nil") end
	local kind = std.typeof(user)
	if kind ~= "number" and kind ~= "boolean" and kind ~= "User" then
		fail("Unable to cast " .. kind .. " to User")
	end
	fail("RemoteLogsUnavailable")
end

function api.ClearOutput(self)
	check(self)
	std.clear_history()
end

return api
