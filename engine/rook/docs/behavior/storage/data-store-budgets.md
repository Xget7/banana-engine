# DataStore request budgets

Measured in Studio 0.751.0.7511598 with one player and no request sent.
None of this is a result from a live Roblox server.

## Rule

Each request type starts with a stock of requests and refills without a
one-minute window, at the documented rate of `base + perPlayer * players`
requests per minute.
One sixtieth of that rate is added once a second, counted from the first time a
budget is used, not from the start of the server.
A new limit applies from the next of those seconds.
The stock is a single precision number and reads as its whole part.

| Types | Start |
| --- | --- |
| Get, set, update, remove, standard read, write and remove, ordered read | 580 |
| Sorted set, ordered write and remove | 110 |
| Sorted get, list, version read and removal | 34 |
| `OnUpdate`, which does not refill | 17 |

The `UpdateAsync` budget reads as the smaller of the `GetAsync` and `SetIncrementAsync` budgets, measured in a published place.
Each `OnUpdate` call takes one from the `OnUpdate` budget, measured in a published place.
A limit of zero empties the budget at the next of those seconds.

## Cap

No cap was seen.
`StandardRead` reached 911 after 201 seconds at 100 a minute, and 3913 after
20 seconds with the limit at 10000 a minute, the highest Studio accepts.
Rook therefore keeps no cap.

## Unmeasured

- How the start depends on the number of players, including none.
- What a first use long after the server start reads.
- A cap above the values reached.
- Budgets in a published place after real requests.
