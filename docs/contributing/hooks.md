# Formatting and Git hooks

Use `npm run hooks` to activate the repository's pre-commit and commit message checks locally.
Run `git config --get core.hooksPath` to confirm that it prints `scripts/hooks`.
The [pre-commit hook](../../scripts/hooks/pre-commit) formats staged content and checks module imports and [documentation links](documentation.md).
The [commit rules](../../scripts/hooks/rules.mjs) check added lines for em dashes and Markdown sentence breaks.
Keep each sentence on its own line.
Commit messages also omit em dashes and trailers.

Use `npm run fix` only when you own the full set of changes to format.
Push explicitly to the intended repository.
A local commit never pushes to a runner.
