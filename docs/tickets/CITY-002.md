# CITY-002 — Local crew inference and native review

The Clearview add-on runs on port 4173.
The default command parser works offline.
Switch AI on in the composer for Apple Foundation Models.
Alma (Pixel in the editor) turns a request into one or two orders.
Each available builder selects a recipe in a separate session.
A mismatched recipe rejects the batch.
Only four known recipe names can reach the simulation.
Changes remain local to this game session.

The expandable activity panel reports actual orders, choices, latency and failures.
It does not display private reasoning.
Generated orders live in proxy memory for one turn.
Convex stores call metadata and ledger totals.
The local proxy subscribes via WebSocket and relays updates to the page by EventSource.
All local tabs share clearview-local.
Changing killed to true on that session prevents new reservations.
Apple inference costs zero provider dollars and token counts are unavailable.
Paid providers, remote deployments and snapshot persistence are outside this version.

## Reproduce

On a Mac with Apple Intelligence available and Node 26, run sh setup.sh from control on first setup.
On subsequent launches use CONVEX_AGENT_MODE=anonymous npx convex dev --typecheck disable from control.
The local secret stays in the ignored environment file.
Start the installed Clearview player with sh start-city.sh.
The proxy is resolved relative to the player.
Use the [integrated player](../../player) and run tests/ai.mjs from there.

## Verification

In control run npm run check and npm test.
In the installed player run node tests/ai.mjs and node tests/crew.mjs.
The latter prints CARD followed by JSON.
Pass that JSON as one quoted argument after the path to crew-hover.png to node validate.mjs in control.
The validator samples five registered color regions, compares the Accept button bounds with the uploaded reference and checks projected dimensions.
It does not claim full pixel equality.
The native card has four recipe steps, smaller unboxed numerals, a schematic thumbnail and live builder state.
Test it checks part names, sizes and positions against the recipe.
It does not run gameplay or physics tests.
