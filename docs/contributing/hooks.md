# Formatting and Git hooks

Use `npm run hooks` to activate the repository's Git hooks.
Run `git config --get core.hooksPath` to confirm that it prints `scripts/hooks`.
The [pre-commit hook](../../scripts/hooks/pre-commit) formats staged content and checks module imports and [documentation links](documentation.md).
The [commit rules](../../scripts/hooks/rules.mjs) check added lines for middle dots, em dashes, code comments and Markdown sentence breaks.
Write one sentence per line and omit commit trailers.
On the Ubuntu runner, a topic push checks the [handoff](batches.md#author), including format, Clippy and the browser type check for Rook changes.
Pull requests and batches repeat the quick checks even if local hooks were inactive.
The push hook reserves changes to `engine/rook` and `web` on GitHub main for the batch publisher.

Use `npm run fix` only when you own the full set of changes to format.
