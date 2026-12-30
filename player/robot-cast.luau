local sequences = game:GetService("KeyframeSequenceProvider")
local rgb, V, CF = Color3.fromRGB, Vector3.new, CFrame.new
local rad = math.rad
local block, ball, tube = Enum.PartType.Block, Enum.PartType.Ball, Enum.PartType.Cylinder
local ink, steel, white = rgb(48, 52, 66), rgb(92, 98, 114), rgb(244, 245, 250)
local cyan, gold = rgb(64, 224, 255), rgb(255, 200, 50)

local function turn(x, y, z)
  return CFrame.Angles(rad(x or 0), rad(y or 0), rad(z or 0))
end
local made
local function attach(limb, size, offset, color, glow, shape)
  local part = Instance.new("Part")
  part.Name = "Robot"
  part.Shape = shape or block
  part.Size = size
  part.Color = color
  part.Material = glow and Enum.Material.Neon or Enum.Material.SmoothPlastic
  part.CanCollide = false
  part.CanQuery = false
  part.CanTouch = false
  part.Massless = true
  part.CastShadow = not glow
  part.CFrame = limb.CFrame * offset
  local weld = Instance.new("Weld")
  weld.Part0 = limb
  weld.Part1 = part
  weld.C0 = offset
  weld.Parent = part
  part.Parent = limb
  if made then
    table.insert(made, part)
  end
  return part
end
local function ears(head, color, core)
  for _, side in { -1, 1 } do
    attach(head, V(0.3, 0.8, 0.8), CF(side * 0.98, 0, 0), color, false, tube)
    attach(head, V(0.08, 0.44, 0.44), CF(side * 1.16, 0, 0), core, true, tube)
  end
end

local eyes = {
  round = function(head, color)
    for _, side in { -1, 1 } do
      attach(head, V(0.22, 0.42, 0.05), CF(side * 0.36, 0.03, -0.83), color, true)
    end
  end,
  smile = function(head, color)
    for _, side in { -1, 1 } do
      for _, slope in { -1, 1 } do
        local place = CF(side * 0.36 + slope * 0.1, 0.05, -0.83) * turn(0, 0, slope * -42)
        attach(head, V(0.32, 0.11, 0.05), place, color, true)
      end
    end
  end,
  star = function(head, color)
    for _, side in { -1, 1 } do
      for _, angle in { 0, 90 } do
        local place = CF(side * 0.36, 0.03, -0.83) * turn(0, 0, angle)
        attach(head, V(0.46, 0.13, 0.05), place, color, true)
      end
      attach(head, V(0.22, 0.22, 0.06), CF(side * 0.36, 0.03, -0.83) * turn(0, 0, 45), color, true)
    end
  end,
  bars = function(head, color)
    for i, height in { 0.24, 0.5, 0.34, 0.6, 0.4, 0.2 } do
      attach(head, V(0.12, height, 0.05), CF((i - 3.5) * 0.19, 0.03, -0.83), color, true)
    end
  end,
  grid = function(head, color)
    for _, side in { -1, 1 } do
      for x = -1, 1, 2 do
        for y = -1, 1, 2 do
          local place = CF(side * 0.36 + x * 0.1, 0.03 + y * 0.1, -0.83)
          attach(head, V(0.15, 0.15, 0.05), place, color, true)
        end
      end
    end
  end,
}

local cast = {
  interviewer = {
    shell = white,
    trim = rgb(28, 104, 240),
    light = cyan,
    eyes = "smile",
    work = "talk",
    gear = function(head, look)
      attach(head, V(2.16, 0.2, 0.4), CF(0, 0.86, 0), look.trim)
      for _, side in { -1, 1 } do
        attach(head, V(0.2, 0.7, 0.4), CF(side * 1.04, 0.56, 0), look.trim)
      end
      attach(head, V(0.1, 0.1, 0.9), CF(1.02, -0.42, -0.5) * turn(-14), ink)
      attach(head, V(0.6, 0.12, 0.12), CF(0.76, -0.54, -0.92), ink)
      attach(head, V(0.28, 0.28, 0.28), CF(0.44, -0.54, -0.94), look.trim, false, ball)
    end,
    tool = function(hand)
      attach(hand, V(0.2, 0.2, 0.9), CF(0, -0.1, -0.3), ink)
      attach(hand, V(0.3, 0.3, 0.16), CF(0, -0.1, -0.78), rgb(28, 104, 240))
      attach(hand, V(0.46, 0.46, 0.46), CF(0, -0.1, -1), steel, false, ball)
    end,
    tools = {
      sketch = function(hand)
        attach(hand, V(0.14, 0.14, 1.1), CF(0, -0.1, -0.45), gold)
        attach(hand, V(0.12, 0.12, 0.16), CF(0, -0.1, -1.06), ink)
      end,
    },
  },
  designer = {
    shell = rgb(255, 122, 168),
    trim = rgb(122, 38, 92),
    light = rgb(255, 236, 130),
    eyes = "smile",
    work = "sketch",
    gear = function(head, look)
      attach(head, V(0.3, 1.9, 1.9), CF(0.14, 0.82, 0) * turn(0, 0, 80), look.trim, false, tube)
      attach(head, V(0.2, 0.2, 0.2), CF(0.12, 1.04, 0), look.trim, false, ball)
    end,
    tool = function(hand)
      attach(hand, V(1.3, 0.22, 0.22), CF(0, -0.1, -0.5) * turn(0, 90), gold, false, tube)
      attach(
        hand,
        V(0.2, 0.22, 0.22),
        CF(0, -0.1, 0.22) * turn(0, 90),
        rgb(255, 122, 168),
        false,
        tube
      )
      attach(hand, V(0.22, 0.13, 0.13), CF(0, -0.1, -1.24) * turn(0, 90), ink, false, tube)
    end,
  },
  planner = {
    shell = rgb(46, 92, 190),
    trim = white,
    light = rgb(150, 220, 255),
    eyes = "grid",
    work = "type",
    gear = function(head)
      attach(head, V(2.1, 0.14, 2.1), CF(0, 0.7, -0.08), white)
      attach(head, V(1.7, 0.42, 1.5), CF(0, 0.94, 0), white)
      attach(head, V(1.3, 0.22, 1.2), CF(0, 1.22, 0), white)
      attach(head, V(0.3, 0.24, 1.62), CF(0, 1.3, 0), rgb(92, 160, 255))
      attach(head, V(0.46, 0.34, 0.06), CF(0, 0.95, -0.77), rgb(46, 92, 190))
    end,
    tool = function(hand)
      attach(hand, V(0.14, 0.14, 1.1), CF(0, -0.1, -0.45), gold)
      attach(hand, V(0.12, 0.12, 0.16), CF(0, -0.1, -1.06), ink)
    end,
  },
  models = {
    shell = rgb(255, 128, 28),
    trim = gold,
    light = rgb(255, 214, 60),
    eyes = "round",
    work = "hammer",
    gear = function(head, look)
      attach(head, V(2.1, 0.14, 2.1), CF(0, 0.7, -0.08), look.trim)
      attach(head, V(1.7, 0.42, 1.5), CF(0, 0.94, 0), look.trim)
      attach(head, V(1.3, 0.22, 1.2), CF(0, 1.22, 0), look.trim)
      attach(head, V(0.3, 0.24, 1.62), CF(0, 1.3, 0), rgb(255, 224, 120))
      attach(head, V(0.46, 0.34, 0.06), CF(0, 0.95, -0.77), ink)
    end,
    tool = function(hand)
      attach(hand, V(0.18, 0.18, 1.5), CF(0, -0.1, -0.5), rgb(150, 92, 48))
      attach(hand, V(0.42, 0.92, 0.42), CF(0, -0.1, -1.2), steel)
      attach(hand, V(0.46, 0.14, 0.46), CF(0, -0.6, -1.2), gold)
    end,
    bare = { lift = true },
  },
  map = {
    shell = rgb(74, 172, 92),
    trim = rgb(196, 148, 88),
    light = rgb(210, 255, 130),
    eyes = "round",
    work = "survey",
    gear = function(head, look)
      attach(head, V(0.13, 2.6, 2.6), CF(0, 0.7, 0) * turn(0, 0, 90), look.trim, false, tube)
      attach(head, V(0.6, 1.5, 1.5), CF(0, 1, 0) * turn(0, 0, 90), look.trim, false, tube)
      attach(
        head,
        V(0.16, 1.55, 1.55),
        CF(0, 0.84, 0) * turn(0, 0, 90),
        rgb(96, 60, 34),
        false,
        tube
      )
    end,
    tool = function(hand)
      attach(hand, V(1.2, 0.05, 0.86), CF(0, -0.24, -0.34), rgb(244, 226, 178))
      attach(hand, V(0.5, 0.06, 0.3), CF(-0.2, -0.21, -0.44), rgb(74, 172, 92))
      attach(hand, V(0.14, 0.07, 0.14), CF(0.32, -0.21, -0.16), rgb(236, 60, 52))
    end,
  },
  gameplay = {
    shell = rgb(228, 36, 44),
    trim = white,
    light = rgb(96, 255, 80),
    eyes = "smile",
    work = "hammer",
    gear = function(head, look)
      attach(head, V(0.24, 0.6, 0.9), CF(0, 0.92, 0.2) * turn(24), look.shell)
      for _, side in { -1, 1 } do
        attach(head, V(0.12, 0.05, 1.42), CF(side * 0.34, 0.72, 0), white)
        attach(head, V(0.08, 0.56, 0.2), CF(side * 1.2, 0, 0), ink)
        attach(head, V(0.08, 0.2, 0.56), CF(side * 1.2, 0, 0), ink)
      end
    end,
    tool = function(hand)
      attach(hand, V(0.18, 0.2, 1.4), CF(0, -0.1, -0.45), steel)
      for _, side in { -1, 1 } do
        attach(hand, V(0.17, 0.24, 0.5), CF(side * 0.22, -0.1, -1.3), steel)
      end
      attach(hand, V(0.6, 0.24, 0.2), CF(0, -0.1, -1.08), steel)
    end,
    bare = { pull = true },
  },
  ui = {
    shell = rgb(120, 112, 255),
    trim = white,
    light = white,
    eyes = "round",
    work = "type",
    gear = function(head, look)
      attach(head, V(2.2, 0.36, 1.5), CF(0, 0.82, 0), look.trim)
      for i, color in { rgb(255, 92, 88), rgb(255, 196, 48), rgb(54, 208, 92) } do
        attach(head, V(0.18, 0.18, 0.06), CF(1.12 - i * 0.26, 0.82, -0.77), color, true)
      end
    end,
    tool = function(hand)
      attach(hand, V(0.12, 0.12, 1), CF(0, -0.1, -0.4), white)
      attach(hand, V(0.14, 0.14, 0.14), CF(0, -0.1, -0.96), cyan, true)
    end,
  },
  vfx = {
    shell = rgb(118, 44, 214),
    trim = rgb(208, 204, 226),
    light = cyan,
    eyes = "star",
    work = "conduct",
    gear = function(head, look)
      attach(head, V(1.76, 0.18, 1.5), CF(0, 0.72, 0), look.trim)
      for x = -1, 1 do
        local height = x == 0 and 0.62 or 0.42
        local place = CF(x * 0.6, 0.94 + height * 0.4, -0.2) * turn(0, 45, 0) * turn(45, 0, 35)
        attach(head, V(height, height, height), place, rgb(190, 84, 255))
      end
    end,
    tool = function(hand)
      attach(hand, V(0.13, 0.13, 1.3), CF(0, -0.1, -0.45), white)
      attach(hand, V(0.34, 0.34, 0.34), CF(0, -0.1, -1.2) * turn(45, 45), cyan, true)
    end,
  },
  sfx = {
    shell = rgb(20, 176, 176),
    trim = ink,
    light = rgb(120, 255, 214),
    eyes = "bars",
    work = "conduct",
    gear = function(head, look)
      for _, side in { -1, 1 } do
        attach(head, V(0.46, 1.5, 1.5), CF(side * 1.1, 0.04, 0), look.trim, false, tube)
        attach(head, V(0.06, 1.16, 1.16), CF(side * 1.35, 0.04, 0), steel, false, tube)
        attach(head, V(0.1, 0.5, 0.5), CF(side * 1.38, 0.04, 0), gold, false, tube)
      end
      attach(head, V(2, 0.16, 0.36), CF(0, 0.82, 0), look.trim)
    end,
  },
  animation = {
    shell = rgb(98, 106, 132),
    trim = white,
    light = rgb(255, 160, 60),
    eyes = "round",
    work = "conduct",
    gear = function(head, look)
      for row = 0, 1 do
        local bar = row == 0 and CF(0, 0.8, -0.2) or CF(0, 1.12, -0.2) * turn(0, 0, 13)
        attach(head, V(2, 0.26, 0.8), bar, look.trim)
        for i = -2, 2, 2 do
          local stripe = bar * CF(i * 0.36, 0, 0)
          attach(head, V(0.34, 0.27, 0.82), stripe, ink)
        end
      end
    end,
    tool = function(hand)
      for i = 1, 4 do
        local size = 0.16 + i * 0.16
        local place = CF(0, -0.05, -i * 0.26) * turn(0, 90)
        attach(hand, V(0.28, size, size), place, i == 4 and white or rgb(214, 48, 56), false, tube)
      end
    end,
  },
  testing = {
    shell = rgb(150, 214, 44),
    trim = rgb(30, 84, 60),
    light = rgb(232, 255, 150),
    eyes = "smile",
    work = "play",
    gear = function(head, look)
      attach(head, V(1.9, 0.34, 1.66), CF(0, 0.8, 0.02), look.trim)
      attach(head, V(0.4, 0.36, 1.7), CF(0, 0.82, 0.02), white)
      attach(head, V(0.08, 0.6, 0.08), CF(-0.6, 1.2, 0.3), steel)
      attach(head, V(0.24, 0.24, 0.24), CF(-0.6, 1.55, 0.3), gold, true, ball)
    end,
    tool = function(hand)
      attach(hand, V(1.2, 0.26, 0.6), CF(-0.6, -0.2, -0.24), ink)
      attach(hand, V(0.14, 0.08, 0.14), CF(-0.2, -0.04, -0.24), rgb(255, 92, 88), true)
      attach(hand, V(0.14, 0.08, 0.14), CF(-1, -0.04, -0.24), cyan, true)
    end,
    bare = { hop = true, listen = true },
  },
  supervisor = {
    shell = rgb(250, 246, 234),
    trim = gold,
    light = rgb(255, 226, 120),
    eyes = "star",
    work = "conduct",
    gear = function(head)
      local radius = 0.86
      for i = 0, 11 do
        local place = CF(0, 1.5, 0) * turn(0, i * 30, 0) * CF(0, 0, -radius)
        attach(head, V(0.48, 0.14, 0.16), place, gold, true)
      end
    end,
    tool = function(hand)
      attach(hand, V(0.16, 0.16, 2.2), CF(0, -0.1, -0.5), gold)
      attach(hand, V(0.46, 0.46, 0.46), CF(0, -0.1, -1.7), rgb(255, 236, 160), true, ball)
    end,
  },
}

local function limbsOf(model)
  local both = function(name)
    return { model:WaitForChild("Left" .. name), model:WaitForChild("Right" .. name) }
  end
  return {
    chest = model:WaitForChild("UpperTorso"),
    waist = model:WaitForChild("LowerTorso"),
    sleeves = both("UpperArm"),
    cuffs = both("LowerArm"),
    thighs = both("UpperLeg"),
    shins = both("LowerLeg"),
  }
end
local function paint(limbs, color)
  for _, limb in limbs do
    limb.Color = color
  end
end
local function plate(limb, x, y, width, height, color, layer, glow)
  local depth = limb.Size.Z / 2 + 0.03 + (layer or 0) * 0.05
  return attach(limb, V(width, height, 0.1), CF(x, y, -depth), color, glow)
end
local function back(limb, x, y, size, color, tilt)
  return attach(limb, size, CF(x, y, limb.Size.Z / 2 + size.Z / 2) * turn(tilt), color)
end
local function wrap(limb, y, height, color, grow)
  local size = limb.Size
  local extra = grow or 0.1
  return attach(limb, V(size.X + extra, height, size.Z + extra), CF(0, y, 0), color)
end
local function tie(chest, color)
  plate(chest, 0, 0.62, 0.28, 0.2, color, 2)
  plate(chest, 0, 0.12, 0.2, 0.86, color, 2)
end
local function belt(body, color, buckle)
  wrap(body.waist, 0.08, 0.26, color, 0.16)
  plate(body.waist, 0, 0.08, 0.34, 0.3, buckle, 1.6)
end
local navy, denim, leather, silver =
  rgb(30, 46, 98), rgb(44, 66, 116), rgb(110, 68, 38), rgb(222, 228, 236)

local suits = {
  interviewer = function(body)
    body.chest.Color = navy
    paint(body.sleeves, navy)
    paint(body.cuffs, navy)
    plate(body.chest, 0, 0.22, 0.8, 1.16, white)
    for _, side in { -1, 1 } do
      local lapel = plate(body.chest, side * 0.44, 0.34, 0.26, 0.96, rgb(44, 66, 136), 1)
      lapel.Weld.C0 *= turn(0, 0, side * -14)
      wrap(body.cuffs[side == 1 and 1 or 2], -0.4, 0.14, white)
    end
    tie(body.chest, rgb(28, 128, 255))
    plate(body.chest, -0.68, 0.02, 0.36, 0.46, white, 2)
    plate(body.chest, -0.68, 0.12, 0.28, 0.14, rgb(255, 69, 58), 3)
  end,
  designer = function(body)
    local cream = rgb(250, 238, 214)
    plate(body.chest, 0, -0.14, 1.36, 1.24, cream, 1)
    wrap(body.waist, -0.12, 0.56, cream, 0.16)
    for _, side in { -1, 1 } do
      plate(body.chest, side * 0.52, 0.66, 0.2, 0.5, cream, 1)
    end
    plate(body.chest, 0, -0.42, 0.8, 0.4, rgb(230, 212, 180), 2)
    for i, color in { rgb(64, 160, 255), rgb(255, 190, 40), rgb(80, 204, 110) } do
      plate(body.chest, i * 0.36 - 0.76, 0.16 - i % 2 * 0.2, 0.22, 0.2, color, 2)
    end
    paint(body.thighs, rgb(122, 38, 92))
  end,
  planner = function(body)
    local vest = rgb(56, 62, 80)
    paint({ body.chest }, vest)
    paint(body.sleeves, white)
    paint(body.cuffs, white)
    plate(body.chest, 0, 0.4, 0.64, 0.8, white)
    tie(body.chest, rgb(46, 92, 190))
    for _, side in { -1, 1 } do
      plate(body.chest, side * 0.6, -0.34, 0.42, 0.08, silver, 1)
    end
    for i, color in { gold, rgb(255, 92, 88) } do
      plate(body.chest, -0.5 - i * 0.12, 0.3, 0.07, 0.36, color, 1)
    end
    for i, color in { rgb(92, 160, 255), white } do
      local roll = CF(0, 0.2, body.chest.Size.Z / 2 + 0.2 + i * 0.1) * turn(0, 0, 52 + i * 14)
      attach(body.chest, V(2.6, 0.36, 0.36), roll, color, false, tube)
    end
    belt(body, ink, silver)
  end,
  models = function(body)
    local vest = rgb(214, 242, 40)
    wrap(body.chest, 0, body.chest.Size.Y * 0.98, vest, 0.08)
    plate(body.chest, 0, 0, 0.3, body.chest.Size.Y, body.sleeves[1].Color, 1)
    wrap(body.chest, -0.3, 0.2, silver, 0.2)
    for _, side in { -1, 1 } do
      plate(body.chest, side * 0.56, 0.32, 0.2, 0.98, silver, 1)
    end
    belt(body, leather, gold)
    for _, side in { -1, 1 } do
      attach(body.waist, V(0.3, 0.56, 0.6), CF(side * 1.1, -0.18, 0), rgb(136, 88, 50))
    end
    paint(body.thighs, denim)
    paint(body.shins, denim)
  end,
  map = function(body)
    local khaki = rgb(204, 180, 128)
    body.chest.Color = khaki
    paint(body.sleeves, khaki)
    for _, side in { -1, 1 } do
      plate(body.chest, side * 0.5, 0.06, 0.52, 0.5, rgb(184, 156, 104))
      plate(body.chest, side * 0.5, 0.26, 0.56, 0.14, rgb(164, 136, 88), 1)
    end
    wrap(body.chest, 0.76, 0.2, rgb(236, 92, 52), 0.14)
    plate(body.chest, 0, 0.56, 0.3, 0.3, rgb(236, 92, 52), 1).Weld.C0 *= turn(0, 0, 45)
    back(body.chest, 0, -0.04, V(1.5, 1.5, 0.7), rgb(56, 110, 66))
    local bedroll = CF(0, 0.92, body.chest.Size.Z / 2 + 0.36)
    attach(body.chest, V(1.8, 0.5, 0.5), bedroll, rgb(196, 92, 60), false, tube)
    belt(body, leather, gold)
    paint(body.thighs, rgb(126, 108, 70))
  end,
  gameplay = function(body)
    plate(body.chest, 0, -0.2, 1.3, 1.1, denim)
    plate(body.chest, 0, -0.1, 0.7, 0.44, rgb(60, 86, 146), 1)
    for _, side in { -1, 1 } do
      plate(body.chest, side * 0.52, 0.54, 0.24, 0.6, denim)
      plate(body.chest, side * 0.52, 0.3, 0.2, 0.2, gold, 1)
      attach(body.chest, V(0.24, 1.5, 0.1), CF(side * 0.52, 0, body.chest.Size.Z / 2 + 0.03), denim)
    end
    body.waist.Color = denim
    paint(body.thighs, denim)
    paint(body.shins, denim)
    attach(body.waist, V(0.12, 0.7, 0.5), CF(1.1, -0.3, 0.1) * turn(8), rgb(240, 232, 214))
  end,
  ui = function(body)
    local hood = rgb(84, 76, 210)
    wrap(body.chest, 0.74, 0.24, hood, 0.24)
    back(body.chest, 0, 0.56, V(1.5, 0.7, 0.4), hood, -16)
    plate(body.chest, 0, -0.42, 1.2, 0.5, hood)
    for _, side in { -1, 1 } do
      plate(body.chest, side * 0.22, 0.4, 0.07, 0.52, white, 1)
      wrap(body.cuffs[side == 1 and 1 or 2], -0.38, 0.2, hood)
    end
    plate(body.chest, 0, -0.02, 0.6, 0.32, white, 2)
    for i, color in { rgb(255, 92, 88), rgb(255, 196, 48), rgb(54, 208, 92) } do
      plate(body.chest, i * 0.17 - 0.34, -0.02, 0.13, 0.2, color, 3)
    end
    paint(body.thighs, denim)
  end,
  vfx = function(body)
    local robe, lining = rgb(66, 24, 132), rgb(150, 84, 255)
    body.chest.Color = robe
    paint(body.sleeves, robe)
    wrap(body.waist, -0.5, 1.2, robe, 0.36)
    plate(body.waist, 0, -0.5, 0.4, 1.2, lining, 4)
    plate(body.chest, 0, 0, 0.4, 1.5, lining)
    wrap(body.chest, 0.74, 0.24, gold, 0.2)
    plate(body.chest, 0, 0.62, 0.34, 0.34, cyan, 2, true).Weld.C0 *= turn(0, 0, 45)
    back(body.chest, 0, -0.9, V(2.2, 3.1, 0.12), lining, -8)
    for i = 1, 2 do
      attach(body.cuffs[i], V(1.3, 0.4, 1.3), CF(0, -0.3, 0), gold)
    end
    belt(body, gold, cyan)
  end,
  sfx = function(body)
    wrap(body.chest, 0, body.chest.Size.Y * 0.98, rgb(24, 30, 48), 0.08)
    plate(body.chest, 0, 0, 0.6, 1.5, white, 1)
    for _, side in { -1, 1 } do
      plate(body.chest, side * 0.34, 0, 0.08, 1.5, gold, 2)
      plate(body.chest, side * 0.2, 0.42, 0.09, 0.66, gold, 2).Weld.C0 *= turn(0, 0, side * -22)
      wrap(body.cuffs[side == 1 and 1 or 2], -0.38, 0.2, gold)
    end
    plate(body.chest, 0, 0.04, 0.3, 0.3, gold, 3)
    plate(body.chest, 0.12, 0.26, 0.08, 0.44, gold, 3)
    paint(body.thighs, rgb(24, 30, 48))
  end,
  animation = function(body)
    local vest, scarf = rgb(186, 164, 122), rgb(214, 48, 56)
    paint({ body.chest }, white)
    paint(body.sleeves, white)
    for _, side in { -1, 1 } do
      plate(body.chest, side * 0.64, 0, 0.72, 1.56, vest)
      plate(body.chest, side * 0.64, -0.36, 0.46, 0.44, rgb(158, 136, 96), 1)
      plate(body.chest, side * 0.64, 0.26, 0.4, 0.3, rgb(158, 136, 96), 1)
    end
    back(body.chest, 0, 0, V(1.96, 1.56, 0.1), vest)
    wrap(body.chest, 0.78, 0.26, scarf, 0.26)
    plate(body.chest, 0.3, 0.28, 0.3, 0.9, scarf, 2)
    belt(body, ink, silver)
  end,
  testing = function(body)
    local green = rgb(30, 84, 60)
    paint(body.sleeves, green)
    for _, side in { -1, 1 } do
      plate(body.chest, side * 0.8, 0, 0.2, 1.56, white)
      wrap(body.cuffs[side == 1 and 1 or 2], -0.34, 0.26, white)
    end
    wrap(body.chest, 0.76, 0.16, green, 0.12)
    plate(body.chest, 0.04, 0, 0.24, 0.84, white, 1)
    plate(body.chest, 0.2, 0.3, 0.24, 0.16, white, 1)
    plate(body.chest, 0.04, -0.42, 0.6, 0.18, white, 1)
    paint(body.thighs, green)
  end,
  supervisor = function(body)
    local robe = rgb(250, 246, 234)
    paint({ body.chest, body.waist }, robe)
    paint(body.sleeves, robe)
    paint(body.thighs, robe)
    wrap(body.chest, 0.76, 0.18, gold, 0.14)
    plate(body.chest, 0, -0.02, 0.26, 1.5, gold, 1)
    for _, side in { 1, 2 } do
      wrap(body.cuffs[side], -0.34, 0.26, gold)
    end
    belt(body, gold, white)
  end,
}

local parents = {
  LowerTorso = "HumanoidRootPart",
  UpperTorso = "LowerTorso",
  Head = "UpperTorso",
}
for _, side in { "Left", "Right" } do
  parents[side .. "UpperArm"] = "UpperTorso"
  parents[side .. "LowerArm"] = side .. "UpperArm"
  parents[side .. "Hand"] = side .. "LowerArm"
  parents[side .. "UpperLeg"] = "LowerTorso"
  parents[side .. "LowerLeg"] = side .. "UpperLeg"
  parents[side .. "Foot"] = side .. "LowerLeg"
end
local function sequence(frames)
  local result = Instance.new("KeyframeSequence")
  result.Loop = true
  result.Priority = Enum.AnimationPriority.Action
  for _, frame in frames do
    local key = Instance.new("Keyframe")
    key.Time = frame.at
    local poses = {}
    local function pose(name)
      if poses[name] then
        return poses[name]
      end
      local item = Instance.new("Pose")
      item.Name = name
      item.Weight = frame[name] and 1 or 0
      item.CFrame = frame[name] or CFrame.identity
      item.EasingStyle = Enum.PoseEasingStyle.Cubic
      item.EasingDirection = Enum.PoseEasingDirection.InOut
      poses[name] = item
      if parents[name] then
        pose(parents[name]):AddSubPose(item)
      else
        key:AddPose(item)
      end
      return item
    end
    for name in frame do
      if name ~= "at" then
        pose(name)
      end
    end
    result:AddKeyframe(key)
  end
  return sequences:RegisterKeyframeSequence(result)
end
local function loop(length, a, b)
  a.at = 0
  b.at = length / 2
  local last = table.clone(a)
  last.at = length
  return sequence({ a, b, last })
end
local function gaming(length, legs)
  local function hold(way)
    return {
      UpperTorso = turn(-3, 0, way * 2),
      Head = turn(-16, 0, way * 5),
      RightUpperArm = turn(24 + way * 2),
      RightLowerArm = turn(68 + way * 3, 0, -34),
      LeftUpperArm = turn(24 - way * 2),
      LeftLowerArm = turn(68 - way * 3, 0, 34),
    }
  end
  local a, b = hold(1), hold(-1)
  if legs then
    a.RightUpperLeg, a.RightLowerLeg = turn(28), turn(-10)
    a.LeftUpperLeg, a.LeftLowerLeg = turn(-24), turn(-26)
    b.RightUpperLeg, b.RightLowerLeg = turn(-24), turn(-26)
    b.LeftUpperLeg, b.LeftLowerLeg = turn(28), turn(-10)
  end
  return loop(length, a, b)
end
local moves = {
  rest = function()
    local stance = {
      RightUpperArm = turn(-5, 0, 4),
      RightLowerArm = turn(12),
      LeftUpperArm = turn(-5, 0, -4),
      LeftLowerArm = turn(12),
    }
    return loop(1, stance, table.clone(stance))
  end,
  observe = function()
    return loop(5, {
      UpperTorso = turn(-2),
      Head = turn(-5, 6),
    }, {
      UpperTorso = turn(-4),
      Head = turn(2, -6),
    })
  end,
  consider = function()
    return loop(4.8, {
      UpperTorso = turn(0, 8),
      Head = turn(-6, 16, 5),
      RightUpperArm = turn(18, 0, 18),
      RightLowerArm = turn(76, 0, -46),
    }, {
      UpperTorso = turn(-3, -8),
      Head = turn(3, -16, -3),
      RightUpperArm = turn(21, 0, 18),
      RightLowerArm = turn(78, 0, -46),
    })
  end,
  think = function()
    return loop(4, {
      UpperTorso = turn(-3, 5),
      Head = turn(-7, -5, -6),
      RightUpperArm = turn(46, 0, -16),
      RightLowerArm = turn(105, 12, -51),
      LeftUpperArm = turn(24, 0, 14),
      LeftLowerArm = turn(78, 0, 56),
    }, {
      UpperTorso = turn(-1, 5),
      Head = turn(1, 3, -3),
      RightUpperArm = turn(49, 0, -16),
      RightLowerArm = turn(103, 12, -51),
      LeftUpperArm = turn(26, 0, 14),
      LeftLowerArm = turn(78, 0, 56),
    })
  end,
  inspect = function()
    return loop(3.6, {
      UpperTorso = turn(-17, 8, 5),
      Head = turn(2, 10),
      RightUpperArm = turn(-12),
      LeftUpperArm = turn(-12),
    }, {
      UpperTorso = turn(-11, -8, -5),
      Head = turn(9, -10),
      RightUpperArm = turn(-8),
      LeftUpperArm = turn(-8),
    })
  end,
  repair = function()
    return loop(1.5, {
      UpperTorso = turn(-14, 5),
      Head = turn(-10, -4),
      RightUpperArm = turn(57, 0, -8),
      RightLowerArm = turn(50),
      LeftUpperArm = turn(64, 0, 9),
      LeftLowerArm = turn(24),
    }, {
      UpperTorso = turn(-18, 8),
      Head = turn(-7, -6),
      RightUpperArm = turn(72, 0, -8),
      RightLowerArm = turn(18),
      LeftUpperArm = turn(68, 0, 9),
      LeftLowerArm = turn(24),
    })
  end,
  playtest = function()
    return gaming(0.6)
  end,
  playwalk = function()
    return gaming(0.7, true)
  end,
  walk = function()
    return loop(0.7, {
      UpperTorso = turn(-5, 7),
      RightUpperArm = turn(-34),
      RightLowerArm = turn(22),
      LeftUpperArm = turn(34),
      LeftLowerArm = turn(30),
      RightUpperLeg = turn(32),
      RightLowerLeg = turn(-10),
      LeftUpperLeg = turn(-28),
      LeftLowerLeg = turn(-26),
    }, {
      UpperTorso = turn(-5, -7),
      RightUpperArm = turn(34),
      RightLowerArm = turn(30),
      LeftUpperArm = turn(-34),
      LeftLowerArm = turn(22),
      RightUpperLeg = turn(-28),
      RightLowerLeg = turn(-26),
      LeftUpperLeg = turn(32),
      LeftLowerLeg = turn(-10),
    })
  end,
  carry = function()
    return loop(0.7, {
      UpperTorso = turn(4, 4),
      RightUpperArm = turn(52, 0, -6),
      RightLowerArm = turn(44),
      LeftUpperArm = turn(52, 0, 6),
      LeftLowerArm = turn(44),
      RightUpperLeg = turn(30),
      RightLowerLeg = turn(-10),
      LeftUpperLeg = turn(-26),
      LeftLowerLeg = turn(-26),
    }, {
      UpperTorso = turn(4, -4),
      RightUpperArm = turn(50, 0, -6),
      RightLowerArm = turn(46),
      LeftUpperArm = turn(50, 0, 6),
      LeftLowerArm = turn(46),
      RightUpperLeg = turn(-26),
      RightLowerLeg = turn(-26),
      LeftUpperLeg = turn(30),
      LeftLowerLeg = turn(-10),
    })
  end,
  read = function()
    local function seated(way)
      return {
        LowerTorso = CF(0, -1.05, 0.1) * turn(6),
        Head = turn(-16, way * 7),
        RightUpperArm = turn(38, 0, -12),
        RightLowerArm = turn(52, 0, -10),
        LeftUpperArm = turn(38, 0, 12),
        LeftLowerArm = turn(52, 0, 10),
        RightUpperLeg = turn(82),
        RightLowerLeg = turn(-86),
        LeftUpperLeg = turn(82),
        LeftLowerLeg = turn(-86 + (way + 1) * 7),
      }
    end
    return loop(5, seated(1), seated(-1))
  end,
  nap = function()
    local function seated(breath)
      return {
        LowerTorso = CF(0, -1.05, 0.1) * turn(16),
        UpperTorso = turn(breath * 3),
        Head = turn(-28 + breath * 5, 0, 14),
        RightUpperArm = turn(24, 0, -8),
        RightLowerArm = turn(48, 0, -26),
        LeftUpperArm = turn(24, 0, 8),
        LeftLowerArm = turn(48, 0, 26),
        RightUpperLeg = turn(70),
        RightLowerLeg = turn(-64),
        LeftUpperLeg = turn(70),
        LeftLowerLeg = turn(-64),
      }
    end
    return loop(4, seated(0), seated(1))
  end,
  sunbathe = function()
    local function lying(way)
      return {
        LowerTorso = CF(0, -1.05, 0.4) * turn(58),
        Head = turn(-10, way * 8),
        RightUpperArm = turn(168, 0, -24),
        RightLowerArm = turn(96),
        LeftUpperArm = turn(168, 0, 24),
        LeftLowerArm = turn(96),
        RightUpperLeg = turn(34),
        RightLowerLeg = turn(-2),
        LeftUpperLeg = turn(62 + way * 3),
        LeftLowerLeg = turn(-58 - way * 3),
      }
    end
    return loop(5.6, lying(1), lying(-1))
  end,
  offer = function()
    local stance = {
      UpperTorso = turn(4),
      RightUpperArm = turn(52, 0, -6),
      RightLowerArm = turn(44),
      LeftUpperArm = turn(52, 0, 6),
      LeftLowerArm = turn(44),
    }
    return loop(1, stance, table.clone(stance))
  end,
  lift = function()
    return loop(1.3, {
      UpperTorso = turn(-48),
      Head = turn(10),
      RightUpperArm = turn(56, 0, -6),
      LeftUpperArm = turn(56, 0, 6),
      RightLowerArm = turn(10),
      LeftLowerArm = turn(10),
    }, {
      UpperTorso = turn(4),
      Head = turn(-6),
      RightUpperArm = turn(52, 0, -6),
      LeftUpperArm = turn(52, 0, 6),
      RightLowerArm = turn(44),
      LeftLowerArm = turn(44),
    })
  end,
  listen = function()
    return loop(1.8, {
      UpperTorso = turn(0, 6),
      Head = turn(4, 14, 8),
      RightUpperArm = turn(48, 0, -18),
      RightLowerArm = turn(104),
      LeftUpperArm = turn(28, 0, 22),
      LeftLowerArm = turn(84),
    }, {
      UpperTorso = turn(0, -6),
      Head = turn(-6, -14, -8),
      RightUpperArm = turn(52, 0, -18),
      RightLowerArm = turn(100),
      LeftUpperArm = turn(28, 0, 22),
      LeftLowerArm = turn(84),
    })
  end,
  point = function()
    return loop(1.2, {
      UpperTorso = turn(-3, 10),
      Head = turn(2, -6),
      RightUpperArm = turn(88, 0, -4),
      RightLowerArm = turn(6),
      LeftUpperArm = turn(8, 0, -30),
      LeftLowerArm = turn(82),
    }, {
      UpperTorso = turn(-6, 14),
      Head = turn(6, -10),
      RightUpperArm = turn(98, 0, -4),
      RightLowerArm = turn(2),
      LeftUpperArm = turn(8, 0, -30),
      LeftLowerArm = turn(82),
    })
  end,
  swipe = function()
    return loop(1.1, {
      UpperTorso = turn(0, 16),
      Head = turn(4, 10),
      RightUpperArm = turn(96, 0, 40),
      RightLowerArm = turn(12),
      LeftUpperArm = turn(16, 0, -8),
      LeftLowerArm = turn(40),
    }, {
      UpperTorso = turn(0, -16),
      Head = turn(4, -10),
      RightUpperArm = turn(96, 0, -34),
      RightLowerArm = turn(24),
      LeftUpperArm = turn(16, 0, -8),
      LeftLowerArm = turn(40),
    })
  end,
  pull = function()
    return loop(0.9, {
      UpperTorso = turn(-12, -8),
      RightUpperArm = turn(104, 0, 4),
      RightLowerArm = turn(8),
      LeftUpperArm = turn(10, 0, -12),
      LeftLowerArm = turn(30),
    }, {
      UpperTorso = turn(8, 10),
      RightUpperArm = turn(34, 0, 4),
      RightLowerArm = turn(72),
      LeftUpperArm = turn(10, 0, -12),
      LeftLowerArm = turn(30),
    })
  end,
  burst = function()
    return loop(1, {
      UpperTorso = turn(-16),
      Head = turn(-12),
      RightUpperArm = turn(48, 0, -20),
      RightLowerArm = turn(84),
      LeftUpperArm = turn(48, 0, 20),
      LeftLowerArm = turn(84),
    }, {
      UpperTorso = turn(14),
      Head = turn(16),
      RightUpperArm = turn(148, 0, 42),
      RightLowerArm = turn(8),
      LeftUpperArm = turn(148, 0, -42),
      LeftLowerArm = turn(8),
    })
  end,
  hop = function()
    return loop(0.55, {
      LowerTorso = CF(0, -0.35, 0),
      RightUpperLeg = turn(40),
      RightLowerLeg = turn(-70),
      LeftUpperLeg = turn(40),
      LeftLowerLeg = turn(-70),
      RightUpperArm = turn(-24),
      LeftUpperArm = turn(-24),
    }, {
      LowerTorso = CF(0, 1.5, 0),
      RightUpperLeg = turn(12),
      RightLowerLeg = turn(-20),
      LeftUpperLeg = turn(12),
      LeftLowerLeg = turn(-20),
      RightUpperArm = turn(150, 0, 16),
      LeftUpperArm = turn(150, 0, -16),
    })
  end,
  slump = function()
    return loop(2.4, {
      UpperTorso = turn(-22),
      Head = turn(-26, 14),
      RightUpperArm = turn(24, 0, 2),
      LeftUpperArm = turn(24, 0, -2),
    }, {
      UpperTorso = turn(-26),
      Head = turn(-26, -14),
      RightUpperArm = turn(28, 0, 2),
      LeftUpperArm = turn(28, 0, -2),
    })
  end,
}
local clips: { [string]: any } = {
  idle = "rbxassetid://507766388",
  wave = "rbxassetid://507770239",
  dance = "rbxassetid://507771019",
  run = "rbxassetid://507767714",
  hammer = function()
    return sequence({
      {
        at = 0,
        UpperTorso = turn(4, -14),
        Head = turn(-14),
        RightUpperArm = turn(150, 0, 10),
        RightLowerArm = turn(52),
        LeftUpperArm = turn(38, 0, -8),
        LeftLowerArm = turn(54),
      },
      {
        at = 0.34,
        UpperTorso = turn(-18, 12),
        Head = turn(-10),
        RightUpperArm = turn(46, 0, -4),
        RightLowerArm = turn(20),
        LeftUpperArm = turn(48, 0, -8),
        LeftLowerArm = turn(48),
      },
      {
        at = 0.46,
        UpperTorso = turn(-14, 10),
        Head = turn(-10),
        RightUpperArm = turn(58, 0, -4),
        RightLowerArm = turn(26),
        LeftUpperArm = turn(46, 0, -8),
        LeftLowerArm = turn(48),
      },
      {
        at = 1,
        UpperTorso = turn(4, -14),
        Head = turn(-14),
        RightUpperArm = turn(150, 0, 10),
        RightLowerArm = turn(52),
        LeftUpperArm = turn(38, 0, -8),
        LeftLowerArm = turn(54),
      },
    })
  end,
  type = function()
    return loop(0.5, {
      UpperTorso = turn(-7),
      Head = turn(-12, 8),
      RightUpperArm = turn(42, 0, -6),
      RightLowerArm = turn(62),
      LeftUpperArm = turn(34, 0, 6),
      LeftLowerArm = turn(52),
    }, {
      UpperTorso = turn(-7),
      Head = turn(-12, -8),
      RightUpperArm = turn(34, 0, -6),
      RightLowerArm = turn(52),
      LeftUpperArm = turn(42, 0, 6),
      LeftLowerArm = turn(62),
    })
  end,
  sketch = function()
    return loop(1.2, {
      UpperTorso = turn(-6, 8),
      Head = turn(-8, 12),
      RightUpperArm = turn(74, 0, 22),
      RightLowerArm = turn(44),
      LeftUpperArm = turn(16, 0, -26),
      LeftLowerArm = turn(84),
    }, {
      UpperTorso = turn(-6, -8),
      Head = turn(-4, -12),
      RightUpperArm = turn(96, 0, -20),
      RightLowerArm = turn(24),
      LeftUpperArm = turn(16, 0, -26),
      LeftLowerArm = turn(84),
    })
  end,
  conduct = function()
    return loop(1.4, {
      UpperTorso = turn(4, 14),
      Head = turn(8, 10),
      RightUpperArm = turn(128, 0, 34),
      RightLowerArm = turn(24),
      LeftUpperArm = turn(48, 0, -30),
      LeftLowerArm = turn(48),
    }, {
      UpperTorso = turn(4, -14),
      Head = turn(8, -10),
      RightUpperArm = turn(48, 0, 30),
      RightLowerArm = turn(48),
      LeftUpperArm = turn(128, 0, -34),
      LeftLowerArm = turn(24),
    })
  end,
  survey = function()
    return loop(2.6, {
      UpperTorso = turn(0, 20),
      Head = turn(4, 34),
      RightUpperArm = turn(40, 0, -4),
      RightLowerArm = turn(56),
      LeftUpperArm = turn(20, 0, -42),
      LeftLowerArm = turn(88),
    }, {
      UpperTorso = turn(0, -20),
      Head = turn(4, -34),
      RightUpperArm = turn(40, 0, -4),
      RightLowerArm = turn(56),
      LeftUpperArm = turn(20, 0, -42),
      LeftLowerArm = turn(88),
    })
  end,
  talk = function()
    return loop(1.6, {
      UpperTorso = turn(0, 6),
      Head = turn(6, -8, 8),
      RightUpperArm = turn(36, 0, 24),
      RightLowerArm = turn(72),
      LeftUpperArm = turn(8, 0, -10),
      LeftLowerArm = turn(24),
    }, {
      UpperTorso = turn(0, -6),
      Head = turn(-6, 8, -8),
      RightUpperArm = turn(54, 0, 44),
      RightLowerArm = turn(44),
      LeftUpperArm = turn(24, 0, -26),
      LeftLowerArm = turn(56),
    })
  end,
  play = function()
    return loop(0.7, {
      UpperTorso = turn(-8, 0, 7),
      Head = turn(-14, 0, 9),
      RightUpperArm = turn(40, 0, -14),
      RightLowerArm = turn(56),
      LeftUpperArm = turn(40, 0, 14),
      LeftLowerArm = turn(56),
    }, {
      UpperTorso = turn(-8, 0, -7),
      Head = turn(-14, 0, -9),
      RightUpperArm = turn(46, 0, -14),
      RightLowerArm = turn(60),
      LeftUpperArm = turn(46, 0, 14),
      LeftLowerArm = turn(60),
    })
  end,
  sleep = function()
    return loop(3.2, {
      UpperTorso = turn(-13),
      Head = turn(-30, 0, 9),
      RightUpperArm = turn(12, 0, 2),
      LeftUpperArm = turn(12, 0, -2),
    }, {
      UpperTorso = turn(-9),
      Head = turn(-25, 0, 9),
      RightUpperArm = turn(8, 0, 4),
      LeftUpperArm = turn(8, 0, -4),
    })
  end,
}

local function console(chest)
  local body = CF(0, -0.18, -1.32) * turn(4)
  local function add(size, x, y, z, color, glow, shape, spin)
    local offset = body * CF(x, y, z)
    attach(chest, size, spin and offset * spin or offset, color, glow, shape).Name = "Console"
  end
  local upright = turn(0, 0, 90)
  add(V(1.7, 0.24, 0.84), 0, 0, 0, rgb(58, 64, 84))
  for _, side in { -1, 1 } do
    add(V(0.24, 0.84, 0.84), side * 0.85, 0, 0, rgb(58, 64, 84), false, tube, upright)
  end
  add(V(0.86, 0.04, 0.66), 0, 0.13, 0, rgb(8, 10, 16))
  add(V(0.74, 0.04, 0.54), 0, 0.15, 0, cyan, true)
  add(V(0.16, 0.04, 0.16), -0.16, 0.18, 0.08, white, true)
  add(V(0.24, 0.04, 0.1), 0.16, 0.18, -0.1, gold, true)
  add(V(0.34, 0.08, 0.11), -0.74, 0.15, 0, white)
  add(V(0.11, 0.08, 0.34), -0.74, 0.15, 0, white)
  local buttons = {
    { 0, -0.14, rgb(255, 196, 48) },
    { 0.14, 0, rgb(255, 92, 88) },
    { 0, 0.14, rgb(54, 208, 92) },
    { -0.14, 0, rgb(64, 160, 255) },
  }
  for _, button in buttons do
    local x, z, color = button[1], button[2], button[3]
    add(V(0.08, 0.13, 0.13), 0.74 + x, 0.15, z, color, true, tube, upright)
  end
end

local wood, canvas = rgb(176, 118, 66), rgb(236, 240, 248)
local function chair(root, tilt)
  local frame = CF(0, -2.1, 0.25)
  attach(root, V(2.5, 0.26, 2), frame, wood)
  attach(root, V(2.5, 2.6, 0.26), frame * turn(tilt) * CF(0, 1.3, 1.05), wood)
  for _, side in { -1, 1 } do
    for _, depth in { -0.8, 0.8 } do
      attach(root, V(0.24, 0.8, 0.24), frame * CF(side * 1.08, -0.5, depth), ink)
    end
  end
end
local leisure = {
  read = function(root)
    chair(root, 8)
    for _, side in { -1, 1 } do
      local page = CF(side * 0.44, -0.15, -1.75) * turn(-34, side * 14)
      attach(root, V(0.92, 1.2, 0.1), page, rgb(214, 62, 66))
      attach(root, V(0.82, 1.08, 0.1), page * CF(0, 0, 0.05), canvas)
    end
  end,
  nap = function(root)
    chair(root, 18)
  end,
  sunbathe = function(root)
    local bed = CF(0, -2.25, -0.9)
    attach(root, V(2.5, 0.24, 3.6), bed, canvas)
    attach(root, V(2.5, 0.26, 0.7), bed * CF(0, 0.01, -1), gold)
    attach(root, V(2.5, 2.9, 0.24), CF(0, -2.2, 0.9) * turn(56) * CF(0, 1.35, 0), canvas)
    for _, side in { -1, 1 } do
      for _, depth in { -1.5, 1.5 } do
        attach(root, V(0.2, 0.7, 0.2), bed * CF(side * 1.1, -0.4, depth), wood)
      end
    end
    local head = root.Parent.Head
    for _, side in { -1, 1 } do
      attach(head, V(0.66, 0.4, 0.12), CF(side * 0.36, 0.1, -0.86), ink)
    end
    attach(head, V(1.5, 0.1, 0.12), CF(0, 0.26, -0.86), ink)
  end,
}

local robots = {}
local function dress(model, look)
  local head = model:WaitForChild("Head")
  for _, item in model:GetDescendants() do
    if item:IsA("Accessory") or item:IsA("Clothing") or item:IsA("Decal") then
      item:Destroy()
    end
  end
  for _, limb in model:GetChildren() do
    if limb:IsA("BasePart") then
      local name = limb.Name
      limb.Material = Enum.Material.SmoothPlastic
      if name:find("Hand") or name:find("Foot") then
        limb.Color = look.trim == ink and gold or look.trim
      elseif name:find("Lower") then
        limb.Color = ink
      else
        limb.Color = look.shell
      end
    end
  end
  head.Transparency = 1
  attach(head, V(1.76, 1.36, 1.4), CF(), look.shell)
  attach(head, V(1.5, 1, 0.1), CF(0, 0.02, -0.72), look.trim == ink and steel or look.trim)
  attach(head, V(1.34, 0.84, 0.1), CF(0, 0.02, -0.76), rgb(8, 10, 16))
  ears(head, look.trim == ink and steel or look.trim, look.light)
  look.gear(head, look)
  local lights = {}
  local before = #head:GetChildren()
  eyes[look.eyes](head, look.light)
  for i, part in head:GetChildren() do
    if i > before then
      table.insert(lights, part)
    end
  end
  suits[model:GetAttribute("Role")](limbsOf(model))
  return lights
end
for name, make in moves do
  clips[name] = make
end
local function source(name)
  if type(clips[name]) == "function" then
    clips[name] = clips[name]()
  end
  return clips[name]
end
local states = { ready = "idle", waiting = "wave", done = "dance", stub = "sleep" }
local unarmed = {
  rest = true,
  observe = true,
  consider = true,
  think = true,
  inspect = true,
  walk = true,
  point = true,
  carry = true,
  offer = true,
}
local function equip(robot, name)
  local look, held = robot.look, robot.held
  local tool = look.tools and look.tools[name] or look.tool
  local step = robot.model:GetAttribute("Step")
  if leisure[name] then
    tool = leisure[name]
  elseif step == "playtesting" then
    tool = console
  elseif step and step ~= "work" or unarmed[name] or look.bare and look.bare[name] then
    tool = nil
  end
  if tool == held.tool then
    return
  end
  for _, part in held.parts do
    part:Destroy()
  end
  held.tool, held.parts = tool, {}
  if tool then
    local limb = leisure[name] and "HumanoidRootPart"
      or tool == console and "UpperTorso"
      or "RightHand"
    limb = robot.model:WaitForChild(limb)
    made = held.parts
    tool(limb)
    made = nil
  end
end
local function act(robot)
  local model = robot.model
  local state = model:GetAttribute("State")
  local step = model:GetAttribute("Step")
  local name = model:GetAttribute("Pose") or state == "working" and robot.look.work or states[state]
  local asleep = state == "stub" or name == "nap"
  local mood = step == "stuck" and "stuck" or asleep and "stub" or "awake"
  if mood ~= robot.mood then
    robot.mood = mood
    for _, light in robot.lights do
      light.Material = mood == "stub" and Enum.Material.SmoothPlastic or Enum.Material.Neon
      light.Color = mood == "stub" and steel
        or mood == "stuck" and rgb(255, 69, 58)
        or robot.look.light
    end
  end
  if not name then
    return
  end
  equip(robot, name)
  if name == robot.name then
    return
  end
  robot.name = name
  if robot.track then
    robot.track:Stop(0.25)
  end
  local track = robot.tracks[name]
  if not track then
    local clip = Instance.new("Animation")
    clip.AnimationId = source(name)
    track = robot.animator:LoadAnimation(clip)
    track.Looped = true
    robot.tracks[name] = track
  end
  track:Play(0.25)
  robot.track = track
end
local function join(model)
  local look = cast[model:GetAttribute("Role")]
  if not look or robots[model] then
    return
  end
  local animator = model:WaitForChild("Humanoid"):WaitForChild("Animator")
  local robot = {
    model = model,
    look = look,
    animator = animator,
    lights = dress(model, look),
    tracks = {},
    held = { parts = {} },
  }
  robots[model] = robot
  local function update()
    act(robot)
  end
  for _, name in { "State", "Step", "Pose" } do
    model:GetAttributeChangedSignal(name):Connect(update)
  end
  model.Destroying:Connect(function()
    robots[model] = nil
  end)
  update()
end
local crew = workspace:WaitForChild("CityRobots")
crew.ChildAdded:Connect(join)
for _, model in crew:GetChildren() do
  task.spawn(join, model)
end
