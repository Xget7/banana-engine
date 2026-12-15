# Maintain the task index

Give each guide one task or decision.
Keep shared instructions in one file and link to them from other workflows.
Use [AGENTS.md](../../AGENTS.md) for rules that apply across tasks and pointers that need to fire before editing.

1. Choose a subject directory under `docs/` and a descriptive lowercase filename with hyphens.
   Keep feature-specific guidance with the feature when it already has a README.
2. Link the guide from the [task index](../README.md) or a relevant guide that readers can reach from it.
   Use a task label and a relative Markdown link.
   Keep setup, operating instructions and historical measurements independently readable.
3. When moving material, update incoming links, including heading fragments.
   Keep a pointer at public entry points used by handoff logs.
4. Run `npm run check:docs` from the repository root.
   It checks local Markdown links, images and heading fragments, and reports tracked guides unreachable from the task index.
   Include new links and their targets together.
   Use `npm run check:docs -- --staged` to reproduce the commit hook against the Git index.

The check stays offline.
External pages, raw HTML links and commands inside code blocks require separate verification.
