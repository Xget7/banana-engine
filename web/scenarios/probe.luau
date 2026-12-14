local gui = game.Players.LocalPlayer:WaitForChild("PlayerGui")
for _, d in gui:GetDescendants() do
  if d:IsA("TextLabel") or d:IsA("TextButton") then
    local c, s = d.TextColor3, d.TextStrokeColor3
    local line = string.format(
      "PROBE text %q color %d,%d,%d transp %.2f stroke %d,%d,%d strokeT %.2f size %d scaled %s font %s weight %s bg %.2f",
      d.Text:sub(1, 30),
      c.R * 255,
      c.G * 255,
      c.B * 255,
      d.TextTransparency,
      s.R * 255,
      s.G * 255,
      s.B * 255,
      d.TextStrokeTransparency,
      d.TextSize,
      tostring(d.TextScaled),
      d.FontFace.Family,
      tostring(d.FontFace.Weight),
      d.BackgroundTransparency
    )
    for _, k in d:GetChildren() do
      line ..= " +" .. k.ClassName
      if k:IsA("UIStroke") then
        line ..= string.format(
          "(%d,%d,%d t%.2f th%.1f %s)",
          k.Color.R * 255,
          k.Color.G * 255,
          k.Color.B * 255,
          k.Transparency,
          k.Thickness,
          tostring(k.ApplyStrokeMode)
        )
      end
    end
    print(line)
  end
end
