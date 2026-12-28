# Banana Engine task index

Start with the [editor](../README.md), [build setup](contributing/setup.md) or [headless probe](probe.md).

## Contributing

| Task | Read |
| --- | --- |
| Give an agent a checkout that cleans itself up | [Agent checkouts](contributing/checkouts.md) |
| Prepare a clone or worktree | [Setup](contributing/setup.md) and [private fixtures](contributing/testing.md#web-test-inputs) |
| Build and verify the headless runtime artifact | [Probe packaging](probe.md) |
| Place a module or change an import | [Architecture](architecture.md) |
| Reuse a helper or decode external data | [Quality rules](quality.md) |
| Reproduce a bug | [Regression workflow](agent-workflow.md) or [capture a browser failure](contributing/evidence.md) |
| Test and rebuild quickly while editing | [Fast iteration](contributing/fast-iteration.md) |
| Choose verification by module | [Verification by domain](contributing/testing.md) |
| Review runtime regressions | [Shared engine verification](tickets/BE-514.md) and [TweenService SmoothDamp](tickets/BE-516.md) |
| Troubleshoot automatic edits | [Git and agent hooks](contributing/hooks.md) |
| Check, publish and install an engine batch | [Engine batches](contributing/batches.md) |
| Review or merge a change | [Review workflow](contributing/review.md) |
| Interpret grades and choose a cleanup | [Daily audit](contributing/audit.md) |
| Add or move a guide | [Documentation conventions](contributing/documentation.md) |

## Editor and control

| Task | Read |
| --- | --- |
| Run BananaEngine or test its add-on | [Player setup](../player/README.md) |
| Use the editor or To-do board | [Editor controls](editor/clearview.md) |
| Change prompts, panels, feedback or tasks | [Design contracts](../DESIGN.md) |
| Import a Studio model | [Model compatibility](editor/studio-models.md) |
| Attach an external inference module | [Control adapter](../player/README.md#optional-ai-control-adapter) |

## Web and Rook

| Task | Read |
| --- | --- |
| Follow a key press through physics, rendering and the FPS meter | [BananaEngine map](web/bananaengine-map.md) |
| Edit web or Rook, publish or roll back | [Owners and live builds](../web/GRAPHICS.md) |
| See what differs from Roblox Studio | [Known differences](differences.md) |
| Fix an issue and prove the fix | [Contribution steps](../CONTRIBUTING.md) |
| Compare a change with recorded Studio results | [Parity examples](contributing/parity.md) |
| Build or serve a tab | [Web lab setup](web/setup.md) |
| Photograph pending work in a running copy of a place | [Work photos](web/photos.md) |
| Understand rendering, detail and frame timing | [Graphics behavior](web-graphics.md) |
| Prepare geometry and test visibility | [BananaEngine geometry](web/bananaengine-geometry.md) |
| Diagnose slow gameplay at spawn | [BananaEngine live measurements](web/bananaengine-gameplay.md) |
| Test transparent shading and check replay images | [BananaEngine transparency](web/bananaengine-transparency.md) |
| Collect a report on another GPU | [Gameplay benchmark](web/benchmark.md) |
| Measure synthetic world scaling and probe memory | [Performance fixture](web/performance.md) |
| Compare private renderer builds | [Replay procedure](web-render-loop.md) |
| Understand loading and caching | [Loading architecture](web/loading.md) and [world packs](web/world-packs.md) |

## Historical evidence

| Question | Record |
| --- | --- |
| Which crew and planning decisions shipped originally? | [Crew](tickets/CITY-001.md) and [AI planning](tickets/CITY-002.md) |
| Why did the loading experiment stay optional? | [Acceptance criteria](web/loading-criteria.md) and [recorded results](web-load-results.md) |
| Investigate an earlier measurement | [Diagnostics by experiment](web-render-diagnostics.md) |
| Check the simulation packet format | [Transport experiment](web-packet-lab.md) |
