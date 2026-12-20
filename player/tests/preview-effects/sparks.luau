local source = holder(-2.5, 0.24, 0.1, 0.2)
particles(source, "particles/sparkles_main.dds", {
  Rate = 160,
  Lifetime = range(0.5, 1.2),
  Speed = range(6, 16),
  SpreadAngle = Vector2.new(16, 54),
  Acceleration = vec(0, -19, 0),
  Orientation = Enum.ParticleOrientation.VelocityParallel,
  Squash = seq(1.6, 0.1),
  Size = seq(0.32, 0.04),
  Color = gradient(rgb(255, 225, 94), rgb(255, 55, 4)),
  Brightness = 9,
})
particles(source, "particles/sparkles_main.dds", {
  Rate = 46,
  Lifetime = range(0.7, 1.6),
  Speed = range(4, 10),
  SpreadAngle = Vector2.new(28, 74),
  Acceleration = vec(0, -10, 0),
  Size = seq(0.25, 0),
  Color = gradient(rgb(255, 157, 40), rgb(255, 24, 0)),
  Brightness = 6,
})
particles(source, "particles/sparkles_main.dds", {
  Rate = 21,
  Lifetime = range(0.24),
  Size = seq(0.35, 1.6),
  Transparency = seq(0.12, 1),
  Rotation = range(-25, 25),
  Color = gradient(rgb(255, 160, 34)),
  Brightness = 4,
})
