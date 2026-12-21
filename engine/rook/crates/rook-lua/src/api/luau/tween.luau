-- Tweens: TweenService:Create, Tween:Play/Pause/Cancel, TweenService:GetValue
-- and the legacy GuiObject:TweenPosition/TweenSize/TweenSizeAndPosition.
--
-- Behavior follows creator-docs (TweenService, TweenInfo, EasingStyle,
-- EasingDirection). Easing curves are the standard formulas; their exact
-- constants are Inference until checked against TweenService:GetValue in
-- Studio. Tweens advance on Heartbeat (Inference).
--
-- Every playing tween is stepped from one Heartbeat connection, the newest
-- first (the order a connection each ran them in), and a tween keeps its
-- TweenInfo's values as plain fields: a place plays hundreds at once (a
-- texture scrolling on every water part), and a connection each, read back
-- from the TweenInfo each step, cost more than the stepping.

local std = ...
local set_internal, fire, new_instance = std.set_internal, std.fire, std.new_instance
local error, typeof, type, pairs, next, setmetatable, math = std.error, std.typeof, std.type, std.pairs, std.next, std.setmetatable, std.math
local pcall = pcall
local heartbeat = std.heartbeat

local PI = math.pi
local sin, cos, sqrt = math.sin, math.cos, math.sqrt

-- Easing "In" curves by Enum.EasingStyle value.
local IN = {
	[0] = function(t) return t end, -- Linear
	[1] = function(t) return 1 - cos(t * PI / 2) end, -- Sine
	[2] = function(t) -- Back
		local s = 1.70158
		return t * t * ((s + 1) * t - s)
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
		return -(2 ^ (10 * (t - 1))) * sin((t - 1.075) * (2 * PI) / 0.3)
	end,
	[8] = function(t) -- Exponential
		if t == 0 then return 0 end
		return 2 ^ (10 * (t - 1))
	end,
	[9] = function(t) return 1 - sqrt(1 - t * t) end, -- Circular
	[10] = function(t) return t * t * t end, -- Cubic
}

local function ease(style, direction, t)
	local f = IN[style] or IN[0]
	if direction == 0 then
		return f(t)
	elseif direction == 1 then
		return 1 - f(1 - t)
	end
	if t < 0.5 then
		return f(t * 2) / 2
	end
	return 1 - f(2 - t * 2) / 2
end

local function lerp(a, b, t)
	local kind = typeof(a)
	if kind == "number" then
		return a + (b - a) * t
	elseif kind == "boolean" then
		return if t >= 1 then b else a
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
}

local states = setmetatable({}, { __mode = "k" })
-- target -> property -> state, so a newer tween on a property cancels the older one.
local owners = setmetatable({}, { __mode = "k" })

local PlaybackState = Enum.PlaybackState
local DELAYED = PlaybackState.Delayed

-- A tween's state: what it changes, and its TweenInfo's values (a
-- TweenInfo never changes once made).
local function newState(target, info, goals)
	return {
		target = target, goals = goals, state = PlaybackState.Begin,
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
-- The Heartbeat connection that steps them, held while any plays.
local stepper

local function stop(s)
	if s.slot then
		playing[s.slot] = false
		s.slot = nil
		gaps += 1
	end
	for name in s.goals do
		local byProp = owners[s.target]
		if byProp and byProp[name] == s then
			byProp[name] = nil
		end
	end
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

local function step(s, dt)
	s.elapsed += dt
	if s.delayed then
		if s.elapsed < s.delay then
			return
		end
		s.elapsed -= s.delay
		setState(s, PlaybackState.Playing)
	end
	local time = s.time
	local raw = if time > 0 then math.min(s.elapsed / time, 1) else 1
	local alpha = if s.reversing then 1 - raw else raw
	local eased = ease(s.style, s.direction, alpha)
	local target, starts = s.target, s.starts
	for name, goal in s.goals do
		target[name] = lerp(starts[name], goal, eased)
	end
	if raw < 1 then
		return
	end
	-- One pass finished: reverse, repeat, or complete.
	s.elapsed = 0
	if s.reverses and not s.reversing then
		s.reversing = true
		return
	end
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

-- Step every tween that was playing when the Heartbeat fired, the newest
-- first: one that starts during the step waits for the next, and one that
-- stops is passed over. A tween whose step fails (a property that refuses
-- the value) says so and keeps playing, without holding up the others.
local function stepAll(dt)
	for i = #playing, 1, -1 do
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
	if #playing == 0 and stepper then
		stepper:Disconnect()
		stepper = nil
	end
end

local function play(s)
	if s.state == PlaybackState.Playing or s.state == PlaybackState.Delayed then
		return
	end
	if s.state ~= PlaybackState.Paused then
		-- Start values are read when the tween starts playing.
		s.starts = {}
		for name in s.goals do
			s.starts[name] = s.target[name]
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
				finish(other, PlaybackState.Cancelled)
			end
			byProp[name] = s
		end
	end
	setState(s, if s.delay > 0 and s.elapsed == 0 and s.state ~= PlaybackState.Paused
		then PlaybackState.Delayed
		else PlaybackState.Playing)
	s.slot = #playing + 1
	playing[s.slot] = s
	if not stepper then
		stepper = heartbeat:Connect(stepAll)
	end
end

local tween = {}

-- `count` is how many arguments the script passed: a nil instance is the
-- null object, whose tween plays and finishes with nothing to change, and
-- only a missing one is an error (measured).
function tween.create(count, instance, info, goals)
	if count < 1 then
		error("Argument 1 missing or nil", 0)
	end
	if instance ~= nil and typeof(instance) ~= "Instance" then
		error("Unable to cast value to Object", 0)
	end
	if typeof(info) ~= "TweenInfo" then
		error("Argument 2 missing or nil", 0)
	end
	if type(goals) ~= "table" then
		error("Argument 3 missing or nil", 0)
	end
	if instance == nil and next(goals) ~= nil then
		error("TweenService:Create failed because Instance is null", 0)
	end
	local copy = {}
	for name, goal in pairs(goals) do
		local current = instance[name]
		if not TWEENABLE[typeof(goal)] or typeof(current) ~= typeof(goal) then
			error(("TweenService:Create property named '%s' cannot be tweened due to type mismatch (property is a '%s', but given type is '%s')"):format(
				tostring(name), typeof(current), typeof(goal)), 0)
		end
		copy[name] = goal
	end
	local t = new_instance("Tween")
	set_internal(t, "Instance", instance)
	set_internal(t, "TweenInfo", info)
	local s = newState(instance, info, copy)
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
		stop(s)
		setState(s, PlaybackState.Paused)
	end
end

function tween.cancel(t)
	local s = states[t]
	if s and s.state ~= PlaybackState.Completed and s.state ~= PlaybackState.Cancelled then
		finish(s, PlaybackState.Cancelled)
		s.elapsed = 0
	end
end

-- The eased share of the way by Enum values (UIPageLayout's turns).
tween.ease = ease

function tween.getValue(alpha, style, direction)
	-- Creator Hub: GetValue raises an error for EasingStyle.Bezier and
	-- EasingStyle.Spring. The exact Studio wording is not documented.
	if not IN[style.Value] then
		error("TweenService:GetValue does not support " .. style.Name, 0)
	end
	return ease(style.Value, direction.Value, math.clamp(alpha, 0, 1))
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

function tween.smoothDamp(current, target, velocity, duration, speed, dt)
	local kind = typeof(current)
	if (kind ~= "number" and kind ~= "Vector2" and kind ~= "Vector3" and kind ~= "CFrame")
		or typeof(target) ~= kind or typeof(velocity) ~= kind then
		error("SmoothDamp expects three matching numbers, vectors or CFrames", 2)
	end
	if dt == nil then dt = std.frame_delta() end
	if speed == nil then speed = math.huge end
	if type(dt) ~= "number" or not (math.abs(dt) < math.huge)
		or type(duration) ~= "number" or not (duration >= 0 and duration < math.huge)
		or type(speed) ~= "number" or not (speed >= 0) then
		error("Invalid SmoothDamp timing or speed", 2)
	end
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
	return current + change, rate
end

-- Legacy GUI tweens. Returns whether the tween started; callback gets
-- Enum.TweenStatus (creator-docs GuiObject:TweenPosition).
local guiTweens = setmetatable({}, { __mode = "k" })

function tween.gui(object, goals, direction, style, time, override, callback)
	local running = guiTweens[object]
	if running and running.state == PlaybackState.Playing then
		if not override then
			return false
		end
		finish(running, PlaybackState.Cancelled)
	end
	local info = TweenInfo.new(time or 1, style or Enum.EasingStyle.Quad, direction or Enum.EasingDirection.Out)
	local s = newState(object, info, goals)
	s.done = function(state)
		if guiTweens[object] == s then
			guiTweens[object] = nil
		end
		if callback then
			task.spawn(callback, if state == PlaybackState.Completed
				then Enum.TweenStatus.Completed
				else Enum.TweenStatus.Canceled)
		end
	end
	guiTweens[object] = s
	play(s)
	return true
end

return tween
