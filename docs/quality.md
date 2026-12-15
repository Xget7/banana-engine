# Code quality rules

- Keep a single owner for each invariant.
  Before writing a helper, look for a validated implementation in a layer the caller may import.
  If two helpers only look alike or sharing would couple unrelated domains, keep them separate.
- Treat external data as unknown until a decoder checks its shape or a typed SDK supplies the contract.
  Test malformed inputs and the recovery path.
  A cast or a fallback value cannot establish the shape of a payload.
- Keep dependencies explicit in [the layer policy](../scripts/quality/layers.mjs).
  When a new rule would have caught a regression, add a failing example and a valid neighbor to `scripts/quality/*.test.mjs`.

Use the [dependency rules](architecture.md) when choosing the owning layer.
For grades, findings and cleanup order, use the [daily audit](contributing/audit.md).
