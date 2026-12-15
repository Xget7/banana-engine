# CITY-002 · Local crew inference and native review

Historical implementation record.
Use the [control setup](../../player/README.md#optional-ai-control-adapter) for the current service.

The BananaEngine add-on runs on port 4173.
The default command parser works offline.
Switch AI on in the composer for Apple Foundation Models.
Alma (Pixel in the editor) turns a request into one or two orders.
Each assigned builder classifies one order in a separate inference session.
A classification that conflicts with the object named in the order rejects the batch.
The simulation accepts four build types from the planner, `bench`, `tree`, `lights` and `path`.
Changes remain local to this game session.

See the [control API input and output specification](https://github.com/Xget7/banana-harness/blob/d619fccdae17eea7aa22c708dce49c99b46c7387/docs/banana-harness.md#2-implemented-control-api) for field types, validation rules and HTTP responses.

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
Start the installed BananaEngine player with sh start-city.sh.
The proxy is resolved relative to the player.
Use the [integrated player](../../player) and run tests/ai.mjs from there.

## Verification

In control run npm run check and npm test.
In the installed player run node tests/ai.mjs and node tests/crew.mjs.
The latter prints CARD followed by JSON.
Pass that JSON as one quoted argument after the path to crew-hover.png to node validate.mjs in control.
The validator samples five registered color regions, compares the Accept button bounds with the uploaded reference and checks projected dimensions.
It does not claim full pixel equality.
The native card shows four construction steps, smaller unboxed numerals, a schematic thumbnail and live builder state.
Test it compares part names, sizes and positions with the expected geometry for the selected build type.
It does not run gameplay or physics tests.
