-- Plays one of Roblox's own sounds for the player and reports when it loads, plays and ends.
local sound = Instance.new("Sound")
sound.SoundId = "rbxasset://sounds/impact_explosion_03.mp3"
sound.Volume = 1
sound.Parent = game:GetService("SoundService")
sound.Ended:Connect(function()
  print("SOUND ended", sound.TimePosition)
end)
if not sound.IsLoaded then
  sound.Loaded:Wait()
end
print("SOUND loaded", sound.TimeLength)
sound:Play()
print("SOUND playing", sound.IsPlaying)
