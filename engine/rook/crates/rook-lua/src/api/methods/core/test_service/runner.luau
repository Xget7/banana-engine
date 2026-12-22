-- TestService:RunTestsAsync's run loop. It is Luau because a test callback
-- may yield (task.wait, events); Rust starts the run and builds the result
-- objects, while this loop runs each callback on its own thread so a
-- timeout can cancel it.
--
-- h is the helper table from test_service.rs: case_count, case_info,
-- begin_case, finish_case, timeout_case and finish.

local h = ...

local count = h.case_count()
for i = 1, count do
	local info = h.case_info(i)
	local context = h.begin_case(i)
	local done = false
	local thread = task.spawn(function()
		local ok, err = pcall(info.callback, info.instance, context)
		h.finish_case(i, ok, err)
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
