# Atmosphere

Not yet checked against Studio: written on 2026-12-22 from Creator Hub.

Rook keeps an Atmosphere's properties and draws none of them.

`StartDistance` is how many studs from the camera the haze starts.
It is newer than the pinned 0.744 dump, so `rook_reflection::supplement` declares it, with the documented default of 0.
A negative number becomes 0.
Creator Hub says values above 100000 look like 100000.
Rook keeps the larger number as written (Inference).

The harness probe `studio-queue-3/newer-members/atmosphere` asks what Studio reads back after each of these writes.
