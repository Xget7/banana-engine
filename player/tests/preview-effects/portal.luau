local source = holder(0, 0.05, 0.05, 0.05)
local fade = seq({ key(0, 1), key(0.28, 0), key(0.68, 0), key(1, 1) })
particles(source, "particles/forcefield_vortex_main.dds", {
  Rate = 3,
  Lifetime = range(1.5),
  Size = seq(3.3, 4.2),
  Rotation = range(0, 360),
  RotSpeed = range(95),
  Color = gradient(rgb(50, 255, 255), rgb(163, 50, 255)),
  Brightness = 6,
  Transparency = fade,
})
particles(source, "particles/explosion01_shockwave_main.dds", {
  Rate = 4,
  Lifetime = range(1.8),
  Size = seq(5.6, 3.8),
  Color = gradient(rgb(124, 21, 255), rgb(48, 104, 255)),
  Transparency = fade,
  Brightness = 0.65,
})
local rim = holder(0, 6.1, 6.1, 0.1)
particles(rim, "particles/sparkles_main.dds", {
  Shape = Enum.ParticleEmitterShape.Disc,
  ShapeStyle = Enum.ParticleEmitterShapeStyle.Surface,
  EmissionDirection = Enum.NormalId.Front,
  SpreadAngle = Vector2.new(90, 90),
  Speed = range(0.5, 2.7),
  Rate = 140,
  Lifetime = range(0.45, 1.25),
  Size = seq(0.26, 0.02),
  Color = gradient(rgb(93, 251, 255), rgb(201, 37, 255)),
  Brightness = 7,
  Transparency = seq(0, 1),
})
