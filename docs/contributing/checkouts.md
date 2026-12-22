# Agent checkouts

`scripts/checkout.mjs` gives an agent its own Git worktree and removes it when the work ends.

```sh
node scripts/checkout.mjs run -- COMMAND ARGUMENTS
node scripts/checkout.mjs create --owner PID
node scripts/checkout.mjs list
node scripts/checkout.mjs remove ID
node scripts/checkout.mjs prune
```

`run` creates a checkout, runs the command inside it and removes it when the command ends, fails or the tool receives `SIGINT`, `SIGTERM` or `SIGHUP`.
The command finds the path in `BANANA_CHECKOUT`.
`create` prints the path of a checkout that a background watcher removes once the owner process ends.
Name a process that lives as long as the work, such as the agent's own process.

## What a checkout holds

A clean source gives a checkout of its current commit.
A source with uncommitted files gives a checkout of a snapshot commit built with a temporary index.
The source's index and files are not changed.
Ignored files are not part of the snapshot.

Checkouts go to an `agent-checkouts` folder beside the main repository.
Set `BANANA_CHECKOUTS` or pass `--root` to choose another folder.
`--from` names a source other than the current directory.

The three Rook build folders are cloned from the source when the file system supports copy-on-write, as APFS, btrfs and XFS do.
On ext4 the checkout starts without them, and its first build compiles everything.
Nothing is hard-linked.
Cargo recompiles the workspace crates in a cloned folder because their paths changed.

## When a checkout is kept

Removal is refused, with the reason, in these cases:

- The checkout has modified, staged or untracked files.
- Its branch or `HEAD` has commits that are on no other local or remote branch.
- The folder at its path is no longer the worktree the tool created.

Commit the files and merge or push the commits to another branch, then run `prune`.
The tool only acts on checkouts it recorded, so other worktrees are never touched.
Ignored files, such as build output or private inputs placed inside a checkout, are deleted with it.

## Abandoned checkouts

A machine restart or a forced kill can leave a checkout behind.
`list` shows each one as in use or abandoned, and why an abandoned one is kept.
`prune` removes the abandoned checkouts that are safe to delete.
Processes that a command leaves running in the background are not stopped.

Run the tests with `node --test scripts/checkout.test.mjs`.
