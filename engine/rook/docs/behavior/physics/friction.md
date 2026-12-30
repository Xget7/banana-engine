# Friction

Measured in Studio 0.751 with the sets `be611-axes`, `be611-static` and `be611-twist`.

- At rest, friction is limited along the world's X and Z axes separately, each to the mixed friction times the load.
  A block pushed along a diagonal holds 1.41 times more than one pushed along an axis, whichever way the block or its floor faces.
- Sliding at about 1 stud a second or more, friction acts only against the slip and gives no resistance to a sideways push.
  The change falls between 0.5 and 1 stud a second, and Rook takes 0.75.
- Each contact point has its own slip and its own friction.
  A 4 by 1 by 4 block spun at 10 rad/s while it slides at 10 studs/s keeps 4.92 rad/s and 8.50 studs/s after 0.1 s, and 4.1 and 8.6 in Rook.
  One friction force and one twist for the whole patch, Rapier's default, left 3.7 and 4.1.

Rapier holds the friction of all points in one circle, whatever the slip, so Rook carries a changed solver: see `web/vendor/rapier3d/VENDORED.md`.

## Sliding and spinning cylinders

A cylinder on its side turns about the upright axis much longer near the middle of the floor than near an edge.
In Studio 0.751 (`be611-patch`), a wheel 4 studs wide with radius 2 started at 2 rad/s on a 400-stud floor.
These are the velocities about 0.05 seconds later.
The offset is along the axle, and positive rolling speed is along world Z.

| Offset from the middle | Spin about Y in rad/s | Rolling speed in studs/s |
|---|---|---|
| -100 | 0.68 | 0.22 |
| -40 | 1.46 | 0.19 |
| -20 | 1.74 | 0.11 |
| 0 | 1.97 | 0.00 |
| 20 | 1.74 | -0.11 |
| 40 | 1.46 | -0.19 |

The speed and spin in `be611-patch` and `be611-spindle` suggest that the principal contact lies toward the center of the floor by the offset times the wheel width divided by the sum of the two widths.
The other support is at the opposite end of the cylinder.
At an offset of 20 this puts the first contact 0.198 studs from the center.
A solid cylinder rolling without slip there takes a third of the speed from the spin as translation and the rest as rotation about its axle.
This predicts 0.115 studs/s at 1.74 rad/s.
At offsets of -100, -40, -20, 0, 20 and 40 Rook now gives 0.66, 1.47, 1.74, 1.99, 1.74 and 1.47 rad/s at 0.05 s, with the rolling speeds in the table.
Two end contacts alone brought the spin almost to rest and gave no roll.
The effective contact varies, especially for thin wheels and near the end of a floor.

Rook moves one of two end contacts inward on a box when the cylinder turns about the contact normal at 0.01 rad/s or faster and both ends fit.
It keeps the original supports near a seam or when the wheel leans onto one edge.
The limit on the sine of the tilt is 0.001 for a powered wheel and 0.02 for a loose cylinder (Approximation).
For a loose cylinder the shift fades out between 2 and 4 rad/s of turn and between 8 and 14 studs/s of travel (Approximation).
In `be611-twist` a wheel 4 studs wide turned at 10 rad/s stops in 0.3 seconds in Studio.
Rook leaves it at 1 rad/s after 0.5 seconds, and at 5.4 rad/s with the whole shift.
For a freely rolling cylinder moving faster than 2 studs/s with less than 0.75 studs/s of slip, Rook places the rolling contact half a contact skin inside the rim.
This gives a wheel of radius 2 an effective rolling radius of 1.975, as in `be611-long`.

### A car sliding across its wheels

In `be611-slide` a car starts at 10 studs/s forward and 22 sideways, with yaw 2.7 rad/s, wheel spin 5 rad/s, full throttle and full steer.
After about 1.34 s the two Studio sessions have it going 21.55 to 23.81 studs/s forward at 0.88 to 1.02 rad/s of yaw.
The fastest wheel at that point turns at 42 rad/s in one session and 6 in the other.
Both cars recover.

Tracking a point fixed to the rim between solver substeps opens a false gap of radius times (1 − cos θ) when the wheel rotates by θ.
The faster wheel loses its normal load and therefore its friction, so the motor can turn it faster still.
On a car with four wheels and rigid axles the opposite corner also loses load.
In Rook one wheel lost nearly all support within 0.17 s and reached 222 rad/s.

When a loose cylinder on a box spins fast enough to move its rim at more than 2 studs/s, Rook checks for a skid.
It tracks separation at the axle while the rim slips and the turn scrubs the ends of the contact (Approximation).
The two speeds are the slip at the bottom of the wheel and the speed that turning the axle adds at either end of the contact.
For a level axle this second speed is the yaw rate times half the width.
For a tilted axle Rook takes the velocity of the end relative to the center, projected along the rolling direction, so spinning about the axle contributes nothing.
Both must reach the sliding threshold of 0.75 studs/s.
The initial depth, the contact velocity and the lever arms for friction and normal force still come from the rim.
This keeps the load on a skidding wheel without tying its rotation to another wheel or limiting the motor.
With this change the fastest wheel peaks at 66.3 rad/s, between the two Studio peaks of 66.0 and 66.7.
At 1.33 s the car goes 22.52 studs/s forward at 1.10 rad/s of yaw and the four wheels turn at 11.5 to 12.7 rad/s.
The [vendored solver](../../../../../web/vendor/rapier3d/VENDORED.md#rolling-contact-in-the-coulomb-solver) implements this distinction.

## Reading the vehicle sets

In `be611-axes` both Studio sessions agree on the two breakaway forces for a block on a floor turned 45 degrees, 0.3188 and 0.3375 times its weight.
Rook gives those values with a heading printed as -0 degrees.
The velocity sequences depend on when the script samples the change from sliding to sticking.
For example, starting at 1 stud/s with sideways force 0.2 times the weight, one Rook sample still has 0.11 studs/s sideways before sticking.
Both Studio recordings read zero there.

In `be611-static` a wheel at 10 rad/s leaves the 160-stud floor while the push is still increasing.
On a 380-stud floor (`be611-long`) the same wheel rolls at 19.75 studs/s and breaks away at a push of 0.325 times the weight along an axis or 0.45 along a diagonal in both sessions.
The 0.20 in the short run measures the end of the floor.

Locked wheels braking from 20 studs/s lose 0.981 studs/s in 1/60 s in both sessions of `be611-brake`.
One traveled 0.630 studs in the first 1/30 s and stopped in 3.326 studs.
The other traveled 0.618 and stopped in 3.234.
The first displacements agree with eight steps of 1/240 s and two of 1/60 s at the same deceleration, 0.3 times gravity.
See [timestepping](timestepping.md) for how often Studio advances an assembly.
The different step lengths also change which points of a sliding or hopping wheel touch the ground at the next step.

The sweep `be611-distance` repeated the slide at 23 starting speeds.
One session gave 0.768, 1.789 and 3.234 studs from 10, 15 and 20 studs/s, consistent with 60 Hz throughout.
The other gave 0.829, 1.880 and 3.326.
Up to 15 studs/s the latter distances agree with 240 Hz.
From 16 through 20 they agree within 0.002 studs if the car spends about a quarter of a second at 240 Hz before changing to 60 Hz.
Above 20 studs/s the wheels can leave the ground.

Rook approximates the second session for straight braking on wheels.
For a constant deceleration, stepping velocity before position shortens the stopping distance by half the step duration times the speed lost.
Rook subtracts only the difference between that amount and what Rapier's substeps already took.
It uses the short step while braking starts or the car is moving fast, and the longer step after a quarter second of steady braking under 20 studs/s in adaptive mode.
This changes distance, while the contact impulses still set the speed.
In `vehicle-friction103` all three slides from 20 studs/s now take 0.35 s and 3.33 studs.
From 10 studs/s all three go 0.83 studs, but the script first sees a speed below 0.5 after 0.18 s in Rook and 0.20 or 0.22 s in Studio.
From 40 studs/s Rook gives 13.48 studs in 0.70 s, within Studio's distance range of 13.43 to 13.58 but earlier than its 0.73 or 0.74 s.
The script samples speed once per `Heartbeat`, so the recorded time includes any delay to that sample.
