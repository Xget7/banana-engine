-- Hides Roblox's own interface (top bar, chat, player list, health), as a game may through StarterGui: the editor
-- this lab copies shows a place with none of it. The hotbar stays, as on Roblox, so a player holds a world's tools;
-- it shows only while the player carries one. The camera, the controls, the character's sounds and the prompts stay,
-- which are Roblox's scripts too.
local StarterGui = game:GetService("StarterGui")
StarterGui:SetCoreGuiEnabled(Enum.CoreGuiType.All, false)
StarterGui:SetCoreGuiEnabled(Enum.CoreGuiType.Backpack, true)
-- The top bar is hidden through its own ScreenGui, with its logo button, which stays whatever a game asks: asking
-- for TopbarEnabled false would hide the hotbar too. The editor shows none of it. Roblox would refuse a game's script
-- here; Rook lets this one reach it.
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
