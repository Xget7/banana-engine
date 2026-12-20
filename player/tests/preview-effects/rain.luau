local clouds = holder(5.5, 17, 0.1, 2)
particles(clouds, "particles/sparkles_main.dds", {
  Rate = 215,
  Lifetime = range(0.68),
  EmissionDirection = Enum.NormalId.Bottom,
  Speed = range(14),
  Acceleration = vec(-4, 0, 0),
  Orientation = Enum.ParticleOrientation.VelocityParallel,
  Squash = seq(2.2),
  Size = seq(0.26),
  Color = gradient(rgb(65, 118, 205), rgb(132, 225, 255)),
  Brightness = 4,
  Transparency = seq({ key(0, 0.3), key(0.88, 0), key(1, 1) }),
})
local pool = holder(-3.45, 15, 1.6, 1.5)
particles(pool, "particles/explosion01_shockwave_main.dds", {
  Rate = 48,
  Lifetime = range(0.5),
  Squash = seq(-1.2),
  Size = seq(0.08, 0.8),
  Color = gradient(rgb(132, 239, 255), rgb(40, 86, 165)),
  Transparency = seq(0, 1),
  Brightness = 4,
})
particles(pool, "particles/sparkles_main.dds", {
  Rate = 110,
  Lifetime = range(0.3, 0.5),
  SpreadAngle = Vector2.new(20, 75),
  Speed = range(1, 4),
  Acceleration = vec(0, -16, 0),
  Size = seq(0.18, 0.03),
  Color = gradient(rgb(133, 226, 255)),
  Brightness = 4,
})
