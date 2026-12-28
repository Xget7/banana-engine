--! server
local function try(name, run)
	local results = table.pack(pcall(run))
	for i = 1, results.n do
		results[i] = tostring(results[i])
	end
	log("BE-650", name, table.concat(results, " | "))
end

try("plain wrap", function()
	return coroutine.wrap(function()
		return 1
	end)()
end)

try("wrap with a finalizer", function()
	local ran = false
	local passed, problem = pcall(coroutine.wrap(function()
		coroutine.finally(coroutine.running(), function()
			ran = true
		end)
		return 1
	end))
	return passed, problem, "callback ran", ran
end)

try("wrap that yields first", function()
	local step = coroutine.wrap(function()
		coroutine.finally(coroutine.running(), function() end)
		coroutine.yield("first")
		return "second"
	end)
	local first = step()
	return first, pcall(step)
end)

try("wrap that raises", function()
	return pcall(coroutine.wrap(function()
		coroutine.finally(coroutine.running(), function() end)
		error("own problem", 0)
	end))
end)

try("resumed thread", function()
	local ran = false
	local thread = coroutine.create(function()
		coroutine.finally(coroutine.running(), function()
			ran = true
		end)
		return 1
	end)
	local passed, value = coroutine.resume(thread)
	return passed, value, "callback ran", ran
end)
log("done")
