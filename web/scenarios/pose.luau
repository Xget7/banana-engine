-- Roblox's rarer idle, the one Animate rolls once in ten, played for two and a half seconds with nobody touching a key.
-- On Roblox the arms move slowly through it. Its arm joints are keyed on one keyframe in three, the others holding
-- Weight 0 placeholder poses; read as keys, those snapped the arms to rest 40 times a second.
-- Prints `POSE client ok <true|false>` with the largest move of a limb in one step, relative to the root.
local RunService = game:GetService("RunService")
local Players = game:GetService("Players")
local character = Players.LocalPlayer.Character or Players.LocalPlayer.CharacterAdded:Wait()
local humanoid = character:WaitForChild("Humanoid")
local root = character:WaitForChild("HumanoidRootPart")
local idle = character:WaitForChild("Animate"):WaitForChild("idle")
-- Only the variant left: the next idle loop plays it, as the roll would.
idle:WaitForChild("Animation1"):Destroy()
local function variant()
  for _, track in humanoid:FindFirstChildOfClass("Animator"):GetPlayingAnimationTracks() do
    if track.Animation == idle:FindFirstChild("Animation2") then
      return track
    end
  end
end
-- At full weight and early in its 4.28 s, so the window doesn't cross its loop.
local track = variant()
while not (track and track.WeightCurrent > 0.99 and track.TimePosition < 1.5) do
  RunService.Heartbeat:Wait()
  track = variant()
end
local was, worst, limb, steps = {}, 0, "", 0
while steps < 150 do
  RunService.Heartbeat:Wait()
  steps += 1
  for _, part in character:GetChildren() do
    if part:IsA("BasePart") and part ~= root then
      local now = root.CFrame:PointToObjectSpace(part.Position)
      if was[part] and (now - was[part]).Magnitude > worst then
        worst, limb = (now - was[part]).Magnitude, part.Name
      end
      was[part] = now
    end
  end
end
print(
  "POSE client",
  "variant at",
  math.floor(track.TimePosition * 100) / 100,
  "worst step",
  math.floor(worst * 1000) / 1000,
  limb
)
-- Through the variant a limb moves at most about 0.11 studs a step, in its quickest gesture; the snaps were 0.3 to 1.
print("POSE client ok", worst < 0.2)
