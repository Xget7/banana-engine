local field = holder(-0.45, 10, 6.5, 3)
particles(field, "glow.png", {
  Rate = 24,
  Lifetime = range(1.4, 2.6),
  Speed = range(0.4, 1.6),
  SpreadAngle = Vector2.new(60, 135),
  Acceleration = vec(0.2, 0.28, 0),
  Size = seq({ key(0, 0.1), key(0.3, 0.52, 0.24), key(1, 0.26) }),
  Transparency = seq({ key(0, 1), key(0.33, 0), key(0.53, 0.72), key(0.7, 0.06), key(1, 1) }),
  Color = gradient(rgb(255, 242, 56), rgb(70, 255, 80)),
  Brightness = 8,
})
particles(field, "glow.png", {
  Rate = 45,
  Lifetime = range(1.4, 2.4),
  Speed = range(0.3, 1.2),
  SpreadAngle = Vector2.new(25, 85),
  Size = seq(0.12, 0.21),
  Transparency = seq({ key(0, 1), key(0.4, 0.15), key(1, 1) }),
  Color = gradient(rgb(58, 231, 176)),
  Brightness = 3,
})
