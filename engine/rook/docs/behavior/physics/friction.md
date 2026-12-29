# Friction

Measured in Studio 0.751 with the sets `be611-axes`, `be611-static` and `be611-twist`.

- At rest, friction is limited along the world's X and Z axes separately, each to the mixed friction times the load.
  A block pushed along a diagonal holds 1.41 times more than one pushed along an axis, whichever way the block or its floor faces.
- Sliding at about 1 stud a second or more, friction acts only against the slip and gives no resistance to a sideways push.
  The change falls between 0.5 and 1 stud a second, and Rook takes 0.75.
- Each contact point has its own slip and its own friction.
  A 4 by 1 by 4 block spun at 10 rad/s while it slides at 10 studs/s keeps 4.92 rad/s and 8.50 studs/s after 0.1 s, and 4.1 and 8.6 in Rook.
  One friction force and one twist for the whole patch, Rapier's default, left 3.7 and 4.1.

A cylinder lying on its side stops spinning in place sooner in Rook: at 2 rad/s a 4-stud wide one still turns at 1.20 after 0.05 s in Studio.
Rapier holds the friction of all points in one circle, whatever the slip, so Rook carries a changed solver: see `web/vendor/rapier3d/VENDORED.md`.
