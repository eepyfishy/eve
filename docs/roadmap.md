# Roadmap

This is a directional roadmap for the **public eve experience**, not a promise of dates or a replacement for the eef release roadmap.

## Phase 1 — Credible proof of concept

- Publicly explain the eve/eef/eefn relationship.
- Build a minimal eve request interface.
- Show at least one real end-to-end action on another device.
- Demonstrate a denied operation and owner approval where supported.
- Record limitations and exactly which software revision was used.

## Phase 2 — Reliable assistant foundation

- Make request and result handling predictable.
- Improve task lifecycle, error reporting, approval UX, and recovery.
- Support useful model/tool integrations without tying identity to one model.
- Document setup and configuration once there is a repeatable public build.

## Phase 3 — Better connectivity and extensibility

- Adopt stable eef capability APIs.
- Improve discovery and pairing as eef networking matures.
- Add optional interfaces and modules without hard-coding them into eve.
- Support narrowly scoped shared resources with reliable owner controls.

## Adaptive intelligence exploration

The [adaptive distributed intelligence direction](architecture.md#adaptive-distributed-intelligence)
extends the foundation and extensibility phases; it is not an additional fixed
release milestone. Explore:

- A continuous, low-latency interaction baseline with reasoning and optional
  processing adjusted to available resources.
- Cooperating smaller specialist models, replicas and flexible placement,
  compared with a single suitable model or hybrid setup.
- Durable identity, memory, context and persistent task state that survive
  model replacement or unloading where feasible.
- Graceful reduced modes when resources are reclaimed, only one node is online,
  all eligible nodes are busy, or inference is unavailable.
- Replaceable models/backends and room for future dedicated eve models or
  learning mechanisms, without selecting a training approach now.

Use eef's [v0.5+ resource-management plans](https://github.com/eepyfishy/eef/blob/main/docs/V0.5-CONSIDERATIONS.md#adaptive-resource-management-v05)
for resource policy, scheduling and model-asset lifecycle. eve should adapt its
assistant behavior to those services rather than duplicate their controls or
require that framework work to serve eve exclusively. This assigns no eef release
date or guarantee of a particular model or hardware configuration.

Candidate evaluation scenarios include a contributor reclaiming GPU capacity
for a game, switching between one and several available nodes, saturation of all
eligible executors, and a model unloading during an ongoing task. Measure
end-to-end latency, useful response quality, resource/coordination overhead,
state continuity and privacy boundaries. Include denied or revoked access and
uncertain tool outcomes; smaller models must preserve authorization checks.
These are proposed checks, not verified demonstrations or performance claims.

## Longer-term ideas

- Richer vision, audio, and automation workflows.
- Continuity across applications and devices.
- Multiple concurrent task sessions under one assistant experience.
- More flexible multi-owner resource cooperation.

Features in this section are proposals, not committed public-release milestones.

## Dependency on eef

Track framework implementation and release status in the [eef repository](https://github.com/eepyfishy/eef). eve's readiness depends on the exact eef capabilities it uses. A future eve demo or release must identify its compatible eef revision and verified workflow; this roadmap assigns no eef version numbers or release dates.
