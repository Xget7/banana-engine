-- TestService:RunTestsAsync's run loop. It is Luau because a test callback
-- may yield (task.wait, events); Rust starts the run and builds the result
-- objects, while this loop runs each callback on its own thread so a
-- timeout can cancel it.
--
-- h is the helper table from test_service.rs: case_count, case_info,
-- begin_case, finish_case, timeout_case and finish.

local h = ...

local SKIP = {}

local function error_text(err)
	local kind = type(err)
	if kind == "string" then
		if err ~= "" then
			return err
		end
	elseif kind == "number" then
		return tostring(err)
	end
	return "An error occurred while running the test"
end

local function context()
	local ctx = { skip = false, reason = "" }
	function ctx:Skip(reason)
		if reason ~= nil and type(reason) ~= "string" then
			error("invalid argument #1 to 'Skip' (string expected, got " .. type(reason) .. ")", 2)
		end
		self.skip = true
		self.reason = reason or ""
		error(SKIP, 0)
	end
	return ctx
end

local count = h.case_count()
for i = 1, count do
	local info = h.case_info(i)
	h.begin_case(i)
	local ctx = context()
	local done = false
	local thread = task.spawn(function()
		local ok, err = pcall(info.callback, info.instance, ctx)
		local skipped
		local text = ""
		if ok then
			skipped = ctx.skip
		else
			skipped = err == SKIP
			text = error_text(err)
		end
		h.finish_case(i, ok, text, if skipped then ctx.reason else nil)
		done = true
	end)
	if info.timeout > 0 then
		task.delay(info.timeout, function()
			if not done then
				done = true
				h.timeout_case(i)
				task.cancel(thread)
			end
		end)
	end
	while not done do
		task.wait()
	end
end
return h.finish()
