# Running scripts

Checked against Studio 0.747 on 2026-11-11 and 0.751.0.7511598 on 2026-12-22.

A Script or LocalScript runs while it's enabled and somewhere it runs
(`rook_lua::api::scripts::runs_here`).

- It starts inside the assignment that puts it there or enables it, see [When a script starts](#when-a-script-starts).
- It stops the moment it, or an ancestor, is destroyed, parented to nil or moved somewhere scripts don't run, such as ServerStorage, and the moment it's disabled.
  What it had pending ends there: sleeping threads, delayed calls, connections, handlers already queued for it by deferred signals, and ones later in the same firing.
- Code running right now carries on, also after it yields, see [Code that stops its own script](#code-that-stops-its-own-script).
- Moving between two places it runs, such as ServerScriptService to
  Workspace, keeps it running as it was.
- Put back where it runs, even in the same frame, it starts afresh, like a
  script disabled and enabled again.

Loading screens rely on this: their spinners connect to `RenderStepped`
and index `script.Parent`, then the screen destroys itself, sometimes from
inside its own `RenderStepped` handler.

Measured with Scripts on the server, each counting a BindableEvent,
`Heartbeat` and a loop, and a LocalScript in a ScreenGui in `PlayerGui`
counting `RenderStepped`; every count stopped at the removal, and an event
fired just before it was never heard.

## Code that stops its own script

Two Play sessions on Studio 0.751.0.7511605 (2026-12-28, Join13) gave the same rows.
They are in `close91/life99` with its `fire`, `between` and `yield` folders, and `close91/live99` of the Studio evidence.

- A thread that sets `script.Parent = nil`, calls `script:Destroy()` or sets `script.Disabled = true` keeps running through ten later `task.wait` calls, and through a `require` that yields.
- So does a thread that fires an event whose handler, in another script, removes the first script.
- An event handler that removes its script keeps running, and the script's sleeping main thread ends.
- The threads, delayed calls and connections made before the removal end.
- Those the surviving thread makes work, before its first wait or after it, and so do `spawn` and `delay`.
- Destroying the removed script later does not end the surviving thread.
- Putting the script back starts a second run beside the first.
- A thread asleep when another script removes its script never resumes.

Rook ends what is pending at the removal and keeps what running code registers afterwards.

### Callbacks and render steps

Two Play sessions on the same Studio gave the same 34 rows, in `close91/callbacks100` of the Studio evidence.
They cover `OnInvoke`, `OnServerInvoke`, `OnClientInvoke` and `BindToRenderStep`.

- Those the surviving thread sets work, at once or after a wait, and may yield.
- A render step bound before the removal no longer runs.
- Invoking a callback set before the removal fails with `Script that implemented this callback has been destroyed while calling async callback`.
  The message is the same for a destroyed script, one moved out and one that another script removes.
- When the script stops while its callback waits, the caller is never answered.

Rook gives the same 34 rows.
`BindableFunction:Invoke` runs the callback on the caller's thread there, and that thread stops when the script that set the callback does.

Not measured: other callbacks, such as `OnIncomingMessage`.

## When a script starts

Two Play sessions per side on Studio 0.751.0.7511598 (2026-12-22, Join13, immediate signals) gave the same order on server and client.
The harness holds them in `out/relay-coverage/script-start`.

- The script runs up to its first yield before the assignment returns, whichever frame signal, `task` thread or deferred call makes the assignment.
- A move fires `DescendantAdded` from the nearest ancestor up, then `ChildAdded`, then each `AncestryChanged` from the deepest instance up.
  A script starts right after its own `AncestryChanged`, and `Changed` for `Parent` follows.
- Enabling a script starts it before `Changed` fires.
  `Changed` fires twice for the one assignment.
- A script the move chose starts once, even if a `ChildAdded` handler moves or destroys it first.
- Work a stopped script deferred never runs, even when the function belongs to another script.

Inferences without a capture:

- The two `Changed` are for `Enabled` and then `Disabled`.
- With deferred signals the start waits its turn in the deferred queue.
- Scripts start at most 10 deep inside one another.
  A deeper one starts with the frame's `task` threads, so a script that clones itself without end takes frames instead of the stack.
- A Tool's script that runs in the Backpack stops when `EquipTool` moves the Tool into a character that is not in `Workspace` yet, as in a `CharacterAdded` handler, and starts afresh when the character enters.
  It hears no `Equipped` for that move.

The engine tests `scripts_start_among_the_signals` and `a_new_script_reads_its_first_message_when_studio_does` replay the probes.

## A module that fails to load

Its body does not run again.
A later `require` raises `Requested module experienced an error while loading`, or `Module code did not return exactly one value` for a body that returned none or several (measured in Studio 0.751 Play, probe `runtime-deferred`).
