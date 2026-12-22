# M12 Server hosting

Rook's self-hosting promise: anyone can host a place for friends.

1. `rook-server`: a headless server for one place, with a config file
   (port, player limit, admins).
   - *So far*: `rook-server` runs one place, and a close runs
     `BindToClose` and `PlayerRemoving` within 30 seconds
     ([closing a server](../behavior/hosting.md#closing-a-server)).
     Left: the config file, and a close on Ctrl-C and SIGTERM.
2. Finding servers on the local network, and joining over the internet
   (joining by address comes with M10).
3. ✅ DataStores saved to disk, so a server keeps its data between runs:
   `rook-server --data <folder>`
   ([saved data](../behavior/hosting.md#saved-data)).
4. Basic moderation: kicking, banning, server messages.
   - *So far*: `Player:Kick` works, and `Players:BanAsync` checks its
     arguments and raises.
