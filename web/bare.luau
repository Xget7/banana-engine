-- Hides Roblox's own interface (top bar, chat, player list, backpack, health), as a game may through
-- StarterGui: the editor this lab copies shows a place with none of it. The camera, the controls, the
-- character's sounds and the prompts stay, which are Roblox's scripts too.
local StarterGui = game:GetService("StarterGui")
StarterGui:SetCoreGuiEnabled(Enum.CoreGuiType.All, false)
-- The top bar takes the request once its own script has started.
task.spawn(function()
	for _ = 1, 100 do
		if pcall(StarterGui.SetCore, StarterGui, "TopbarEnabled", false) then
			print("BARE top bar off")
			return
		end
		task.wait(0.1)
	end
	print("BARE top bar never took the request")
end)
-- Roblox's logo button is the top bar's too, and stays whatever a game asks. The editor shows none, so the
-- lab hides the top bar's own ScreenGui. Roblox would refuse a game's script here; Rook lets this one reach it.
task.spawn(function()
	local folder = game:GetService("CoreGui"):WaitForChild("TopBarApp", 30)
	local gui = folder and folder:WaitForChild("TopBarApp", 30)
	if gui then
		gui.Enabled = false
		print("BARE logo off")
	else
		print("BARE no top bar to hide")
	end
end)
