-- Tweens: TweenService:Create, Tween:Play/Pause/Cancel, TweenService:GetValue
-- and the legacy GuiObject:TweenPosition/TweenSize/TweenSizeAndPosition.
--
-- Behavior follows creator-docs (TweenService, TweenInfo, EasingStyle,
-- EasingDirection). Easing curves match TweenService:GetValue in Studio.
-- A server's tweens advance after Heartbeat and the threads `task.wait`
-- resumes, a client's after PreRender (measured).
--
-- The engine steps every playing tween in one call a frame, the newest
-- first, and a tween keeps its TweenInfo's values as plain fields: a place
-- plays hundreds at once (a texture scrolling on every water part), and
-- reading them back from the TweenInfo each step cost more than the stepping.

local std = ...
local set_internal, fire, new_instance = std.set_internal, std.fire, std.new_instance
local error, typeof, type, pairs, next, setmetatable, math = std.error, std.typeof, std.type, std.pairs, std.next, std.setmetatable, std.math
local pcall = pcall
local describe_property = std.describe_property

local PI = math.pi
local sin, cos, sqrt = math.sin, math.cos, math.sqrt

local scratch = buffer.create(4)
local function single(value)
	buffer.writef32(scratch, 0, value)
	return buffer.readf32(scratch, 0)
end

-- Easing "In" curves by Enum.EasingStyle value.
local IN = {
	[0] = function(t) return t end, -- Linear
	[1] = function(t) return 1 - cos(t * PI / 2) end, -- Sine
	[2] = function(t) -- Back
		if t == 0 then return 0 end
		local s = single(1.70158)
		return single(t * t) * single(single(single(s + 1) * t) - s)
	end,
	[3] = function(t) return t * t end, -- Quad
	[4] = function(t) return t ^ 4 end, -- Quart
	[5] = function(t) return t ^ 5 end, -- Quint
	[6] = function(t) -- Bounce
		local u = 1 - t
		local v
		if u < 1 / 2.75 then
			v = 7.5625 * u * u
		elseif u < 2 / 2.75 then
			u -= 1.5 / 2.75
			v = 7.5625 * u * u + 0.75
		elseif u < 2.5 / 2.75 then
			u -= 2.25 / 2.75
			v = 7.5625 * u * u + 0.9375
		else
			u -= 2.625 / 2.75
			v = 7.5625 * u * u + 0.984375
		end
		return 1 - v
	end,
	[7] = function(t) -- Elastic
		if t == 0 or t == 1 then return t end
		return (2 ^ (10 * (t - 1))) * sin(6.5 * PI * t)
	end,
	[8] = function(t) -- Exponential
		if t == 0 then return 0 end
		return 2 ^ single(10 * (t - 1))
	end,
	[9] = function(t) return 1 - sqrt(1 - t * t) end, -- Circular
	[10] = function(t) return t * t * t end, -- Cubic
}

local function ease(style, direction, t)
	local f = IN[style] or IN[0]
	t = single(t)
	if direction == 0 then
		return single(f(t))
	elseif direction == 1 then
		return single(1 - single(f(single(1 - t))))
	end
	if t < 0.5 then
		return single(f(t * 2)) / 2
	end
	return single(1 - single(f(single(2 - t * 2))) / 2)
end

local function lerp(a, b, t)
	local kind = typeof(a)
	if kind == "number" then
		return a + (b - a) * t
	elseif kind == "UDim" then
		return UDim.new(a.Scale + (b.Scale - a.Scale) * t, math.round(a.Offset + (b.Offset - a.Offset) * t))
	elseif kind == "Rect" then
		return Rect.new(a.Min:Lerp(b.Min, t), a.Max:Lerp(b.Max, t))
	elseif kind == "NumberRange" then
		return NumberRange.new(a.Min + (b.Min - a.Min) * t, a.Max + (b.Max - a.Max) * t)
	end
	return a:Lerp(b, t)
end

local TWEENABLE = {
	number = true, boolean = true, Vector3 = true, Vector2 = true, CFrame = true,
	Color3 = true, UDim = true, UDim2 = true, Rect = true, NumberRange = true,
	EnumItem = true,
}

local function kindOf(value)
	local kind = typeof(value)
	return if kind == "EnumItem" then tostring(value.EnumType) else kind
end

local function castName(value)
	local kind = typeof(value)
	if kind == "number" then
		return "double"
	elseif kind == "boolean" then
		return "bool"
	elseif kind == "function" then
		return "Function"
	elseif kind == "thread" or kind == "userdata" then
		return "null"
	elseif kind == "CFrame" then
		return "CoordinateFrame"
	elseif kind == "table" then
		return if value[1] == nil and next(value) ~= nil then "Dictionary" else "Array"
	end
	return kindOf(value)
end

local function castError(position, value, target)
	if value == nil then
		error(("Argument %d missing or nil"):format(position), 0)
	end
	error(("Unable to cast %s to %s"):format(castName(value), target), 0)
end

local function castFloat(position, value)
	return tonumber(value) or castError(position, value, "float")
end

local function castEnum(position, value, enum)
	local kind = typeof(value)
	local item
	if kind == "EnumItem" then
		item = if value.EnumType == enum then value else nil
	elseif kind == "string" then
		item = enum:FromName(value)
	elseif kind == "number" and value >= 0 and value % 1 == 0 then
		item = enum:FromValue(value)
	end
	return item or castError(position, value, tostring(enum))
end

local function read(instance, name)
	return instance[name]
end

local states = setmetatable({}, { __mode = "k" })
-- target -> property -> state, so a newer tween on a property cancels the older one.
local owners = setmetatable({}, { __mode = "k" })

local PlaybackState = Enum.PlaybackState
local DELAYED = PlaybackState.Delayed

local superseded = {}

-- A tween's state: what it changes, and its TweenInfo's values (a
-- TweenInfo never changes once made).
local function newState(target, info, goals, whole)
	return {
		target = target, goals = goals, whole = whole, state = PlaybackState.Begin,
		time = info.Time, delay = info.DelayTime,
		style = info.EasingStyle.Value, direction = info.EasingDirection.Value,
		reverses = info.Reverses, repeatCount = info.RepeatCount,
	}
end

local function setState(s, state)
	s.state = state
	s.delayed = state == DELAYED
	if s.tween then
		set_internal(s.tween, "PlaybackState", state)
	end
end

-- The tweens playing, in the order they started; `false` where one stopped
-- since the last step closed the gaps. `s.slot` is where `s` is.
local playing = {}
local gaps = 0

local function leave(s)
	if s.slot then
		playing[s.slot] = false
		s.slot = nil
		gaps += 1
	end
end

local function release(s)
	if s.target == nil then return end
	local byProp = owners[s.target]
	if byProp then
		for name in s.goals do
			if byProp[name] == s then
				byProp[name] = nil
			end
		end
	end
end

local function stop(s)
	leave(s)
	release(s)
end

local function supersede(s)
	if s.pendingCancel then return end
	s.pendingCancel = true
	stop(s)
	superseded[#superseded + 1] = s
end

local function finish(s, state)
	stop(s)
	setState(s, state)
	if s.tween then
		fire(s.tween, "Completed", state)
	end
	if s.done then
		s.done(state)
	end
end

local function progress(elapsed, time)
	return if time > 0 then single(math.min(elapsed / time, 1)) else 1
end

local function readStarts(s)
	local starts = {}
	for name in s.goals do
		starts[name] = s.target[name]
	end
	s.starts = starts
end

local function step(s, dt)
	s.elapsed += dt
	if s.delayed then
		if s.elapsed >= s.delay then
			s.elapsed = 0
			if not s.starts then
				readStarts(s)
			end
			setState(s, PlaybackState.Playing)
		end
		return
	end
	local time = s.time
	local raw = progress(s.elapsed, time)
	if raw == 1 and s.reverses and not s.reversing then
		s.reversing = true
		s.elapsed = if time > 0 then math.max(s.elapsed - time, 0) else 0
		raw = progress(s.elapsed, time)
	end
	local alpha = if s.reversing then 1 - raw else raw
	local eased = ease(s.style, s.direction, alpha)
	local target, starts = s.target, s.starts
	local whole = s.whole
	for name, goal in s.goals do
		local start = starts[name]
		local kind = typeof(start)
		if kind == "boolean" or kind == "EnumItem" then
			target[name] = if alpha == 1 then goal else start
		else
			local value = lerp(start, goal, eased)
			target[name] = if whole and whole[name] then math.round(value) else value
		end
	end
	if raw < 1 then
		return
	end
	-- Every pass finished: repeat or complete.
	s.elapsed = 0
	s.reversing = false
	if s.repeatCount < 0 or s.repeats < s.repeatCount then
		s.repeats += 1
		if s.delay > 0 then
			setState(s, PlaybackState.Delayed)
		end
		return
	end
	finish(s, PlaybackState.Completed)
end

-- Step every tween that is playing once the frame's threads have run, the
-- newest first: one that starts during the step waits for the next, and one that
-- stops is passed over. A tween whose step fails (a property that refuses
-- the value) says so and keeps playing, without holding up the others.
local function stepAll()
	local dt = std.frame_delta()
	local count = #playing
	if #superseded > 0 then
		local cancels = superseded
		superseded = {}
		for _, s in cancels do
			if s.pendingCancel then
				s.pendingCancel = false
				finish(s, PlaybackState.Cancelled)
			end
		end
	end
	for i = count, 1, -1 do
		local s = playing[i]
		if s then
			local ok, problem = pcall(step, s, dt)
			if not ok then
				task.spawn(error, problem, 0)
			end
		end
	end
	if gaps > 0 then
		local kept = 0
		for i = 1, #playing do
			local s = playing[i]
			if s then
				kept += 1
				playing[kept] = s
				s.slot = kept
			end
		end
		for i = #playing, kept + 1, -1 do
			playing[i] = nil
		end
		gaps = 0
	end
end

local function play(s)
	if s.pendingCancel then return end
	if s.state == PlaybackState.Playing or s.state == PlaybackState.Delayed then
		return
	end
	if s.state ~= PlaybackState.Paused then
		s.starts = nil
		if not (s.delay > 0) then
			readStarts(s)
		end
		s.elapsed, s.repeats, s.reversing = 0, 0, false
	end
	-- A null tween has no target and no goals to own.
	if s.target ~= nil then
		local byProp = owners[s.target] or {}
		owners[s.target] = byProp
		for name in s.goals do
			local other = byProp[name]
			if other and other ~= s then
				supersede(other)
			end
			byProp[name] = s
		end
	end
	setState(s, if s.delay > 0 and s.elapsed == 0 and s.state ~= PlaybackState.Paused
		then PlaybackState.Delayed
		else PlaybackState.Playing)
	s.slot = #playing + 1
	playing[s.slot] = s
end

local tween = {}

function tween.step()
	local ok, problem = pcall(stepAll)
	if not ok then
		task.spawn(error, problem, 0)
	end
end

-- `count` is how many arguments the script passed: a nil instance is the
-- null object, whose tween plays and finishes with nothing to change, and
-- only a missing one is an error (measured).
function tween.create(count, instance, info, goals)
	if count < 1 then
		error("Argument 1 missing or nil", 0)
	end
	if count < 2 then
		error("Argument 2 missing or nil", 0)
	end
	if instance ~= nil and typeof(instance) ~= "Instance" then
		error("Unable to cast value to Object", 0)
	end
	if typeof(info) ~= "TweenInfo" then
		castError(2, info, "TweenInfo")
	end
	if type(goals) ~= "table" then
		castError(3, goals, "Dictionary")
	end
	if instance == nil and next(goals) ~= nil then
		error("TweenService:Create failed because Instance is null", 0)
	end
	if goals[1] ~= nil then
		error("Unable to cast Array to Dictionary", 0)
	end
	local copy, whole = {}, {}
	for name, goal in pairs(goals) do
		local found, current = pcall(read, instance, name)
		if not found and not string.find(tostring(current), "is not a valid member of", 1, true) then
			error(current, 0)
		end
		local class = instance.ClassName
		local kind, readOnly
		if found then
			kind, readOnly = describe_property(instance, name)
		end
		if not kind then
			error(("TweenService:Create no property named '%s' for object '%s'"):format(tostring(name), class), 0)
		end
		if readOnly then
			error(("TweenService:Create property named '%s' on object '%s' is read only"):format(name, class), 0)
		end
		if typeof(current) == "EnumItem" then
			local enum = current.EnumType
			if enum == Enum.Material or enum == Enum.PartType then
				local given = if typeof(goal) == "EnumItem" then "token" else castName(goal)
				error(("TweenService:Create property named '%s' cannot be tweened due to type mismatch (property is a 'int', but given type is '%s')"):format(name, given), 0)
			elseif enum == Enum.SizeConstraint or enum == Enum.TextXAlignment then
				error(("TweenService:Create property named '%s' on object '%s' is not a data type that can be tweened"):format(name, class), 0)
			end
		elseif not TWEENABLE[typeof(current)] then
			error(("TweenService:Create property named '%s' on object '%s' is not a data type that can be tweened"):format(name, class), 0)
		end
		if not TWEENABLE[typeof(goal)] or kindOf(current) ~= kindOf(goal) then
			error(("TweenService:Create property named '%s' cannot be tweened due to type mismatch (property is a '%s', but given type is '%s')"):format(
				name, if typeof(current) == "number" then kind else castName(current), castName(goal)), 0)
		end
		if typeof(current) == "number" then
			whole[name] = kind == "int" or kind == "int64" or nil
		end
		copy[name] = goal
	end
	local t = new_instance("Tween")
	set_internal(t, "Instance", instance)
	set_internal(t, "TweenInfo", info)
	local s = newState(instance, info, copy, whole)
	s.tween = t
	states[t] = s
	return t
end

function tween.play(t)
	local s = states[t]
	if s then play(s) end
end

-- Only a Playing tween pauses; a Delayed one carries on (Confirmed, Studio
-- recording 2026-10-17, and creator-docs TweenBase:Pause).
function tween.pause(t)
	local s = states[t]
	if s and s.state == PlaybackState.Playing then
		leave(s)
		setState(s, PlaybackState.Paused)
	end
end

function tween.cancel(t)
	local s = states[t]
	if not s then return end
	local state = s.state
	if state == PlaybackState.Begin or state == PlaybackState.Cancelled then
		return
	end
	s.pendingCancel = false
	finish(s, PlaybackState.Cancelled)
	s.elapsed = 0
end

-- The eased share of the way by Enum values (UIPageLayout's turns).
tween.ease = ease

function tween.getValue(alpha, style, direction)
	local amount = castFloat(1, alpha)
	style = castEnum(2, style, Enum.EasingStyle)
	direction = castEnum(3, direction, Enum.EasingDirection)
	if not IN[style.Value] then
		error("TweenService:GetValue does not support Enum.EasingStyle.Spring or Enum.EasingStyle.Bezier", 0)
	end
	return ease(style.Value, direction.Value, math.clamp(amount, 0, 1))
end

local function limit(value, bound)
	if bound == math.huge then return value end
	local length = if typeof(value) == "number" then math.abs(value) else value.Magnitude
	if length > bound then return value * (bound / length) end
	return value
end

local function spring(delta, velocity, duration, speed, dt)
	if duration == 0 then return delta, velocity * 0 end
	-- maxSpeed is a clamp on the target-seeking distance, not a stop: an
	-- initial velocity still moves the value when the cap is zero.
	local omega = 2 / duration
	local x = omega * dt
	local decay = 1 / (1 + x + 0.48 * x * x + 0.235 * x * x * x)
	local goal = limit(delta, speed * duration)
	local temp = (velocity - goal * omega) * dt
	local change = goal + (temp - goal) * decay
	return change, (velocity - temp * omega) * decay
end

local function rotationVector(rotation)
	local _, _, _, xx, xy, xz, yx, yy, yz, zx, zy, zz = rotation:GetComponents()
	local cosine = (xx + yy + zz - 1) * 0.5
	if cosine < -0.9999 then
		local axis, angle = rotation:ToAxisAngle()
		return axis * angle
	end
	local skew = Vector3.new(zy - yz, xz - zx, yx - xy)
	if cosine >= 1 then return skew * 0.5 end
	local angle = math.acos(cosine)
	return skew / (2 * math.sin(angle)) * angle
end

local function rotationFrame(v)
	local angle = v.Magnitude
	if angle == 0 then return CFrame.identity end
	return CFrame.fromAxisAngle(v / angle, angle)
end

local STILL = {
	number = 0, Vector2 = Vector2.zero, Vector3 = Vector3.zero,
	CFrame = CFrame.new(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0),
}

function tween.smoothDamp(current, target, velocity, duration, speed, dt)
	if current == nil then castError(1) end
	if target == nil then castError(2) end
	if velocity == nil then castError(3) end
	if duration == nil then castError(4) end
	local kind = typeof(current)
	local still = STILL[kind]
	if not still then
		error(("Unsupported type (%s) for argument #1 in TweenService.SmoothDamp. SmoothDamp supports number, Vector2, Vector3, and CFrame."):format(kind), 0)
	end
	if kind == "number" then
		target = castFloat(2, target)
	elseif typeof(target) ~= kind then
		castError(2, target, kind)
	end
	if typeof(velocity) ~= kind then velocity = still end
	duration = castFloat(4, duration)
	speed = if speed == nil then math.huge else castFloat(5, speed)
	dt = if dt == nil then std.frame_delta() else castFloat(6, dt)
	if duration < 0 then duration = 0 end
	if speed < 0 then speed = math.huge end
	if dt <= 0 and duration ~= 0 then return current, velocity end
	if kind == "CFrame" then
		local change, linear = spring(target.Position - current.Position, velocity.Position, duration, speed, dt)
		local offset = rotationVector(current.Rotation * target.Rotation:Inverse())
		local _, _, _, wx, wy, wz, v10, v11, v12, v20, v21, v22 = velocity:GetComponents()
		local turn, spin = spring(-offset, Vector3.new(wx, wy, wz), duration, speed, dt)
		local rotation = rotationFrame(offset + turn) * target.Rotation
		local rate = if duration == 0
			then CFrame.new(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)
			else CFrame.new(linear.X, linear.Y, linear.Z, spin.X, spin.Y, spin.Z, v10, v11, v12, v20, v21, v22)
		return rotation + (current.Position + change), rate
	end
	local change, rate = spring(target - current, velocity, duration, speed, dt)
	if kind == "number" then
		return single(current + change), single(rate)
	end
	return current + change, rate
end

-- Legacy GUI tweens. Returns whether the tween started; callback gets
-- Enum.TweenStatus (creator-docs GuiObject:TweenPosition).
function tween.udim2(position, value)
	if typeof(value) ~= "UDim2" then castError(position, value, "UDim2") end
	return value
end

function tween.gui(object, goals, direction, style, time, override, callback)
	if not object:IsDescendantOf(std.game) then
		error("Can only tween objects in the workspace", 0)
	end
	style = castEnum(3, style or Enum.EasingStyle.Quad, Enum.EasingStyle)
	direction = castEnum(2, direction or Enum.EasingDirection.Out, Enum.EasingDirection)
	if not IN[style.Value] then
		local method = if not goals.Size then "TweenPosition" elseif not goals.Position then "TweenSize" else "TweenSizeAndPosition"
		error(("GuiObject:%s does not support Enum.EasingStyle.Spring or Enum.EasingStyle.Bezier"):format(method), 0)
	end
	local byProp = owners[object]
	if byProp and not override then
		for name in goals do
			local running = byProp[name]
			if running and running.legacy and running.state == PlaybackState.Playing then
				return false
			end
		end
	end
	local s = newState(object, TweenInfo.new(time or 1, style, direction), goals)
	s.legacy = true
	s.done = function(state)
		if callback then
			task.spawn(callback, if state == PlaybackState.Completed
				then Enum.TweenStatus.Completed
				else Enum.TweenStatus.Canceled)
		end
	end
	play(s)
	return true
end

return tween
