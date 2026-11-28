# Architecture overview

This describes the intended separation of responsibilities, not an assertion that all interfaces or networking modes are implemented.

```text
User / application
       |
       v
+-------------------------+
| eve                     |
| interaction, planning,   |
| context, permission UX   |
+-------------------------+
       |
       | capability request
       v
+-------------------------+
| eef coordinator         |
| discovery, policy,       |
| routing, task lifecycle  |
+-------------------------+
       |
       | authenticated, authorized requests
       v
+-------------------------+
| eef nodes               |
| local capabilities,      |
| local enforcement,       |
| execution, results       |
+-------------------------+
```

## Responsibilities

### eve

- Accepts user requests from supported interfaces.
- Determines whether a model, tool, or device capability is appropriate.
- Requests permission for sensitive actions where required.
- Tracks the task's state and communicates results, errors, and uncertainty.

### eef

- Maintains the coordination and capability-discovery layer.
- Selects a suitable executor under applicable policy.
- Routes supported requests and results.
- Provides a reusable infrastructure interface for other modules and applications.

### eefn

- Runs on participating hosts.
- Advertises only allowed capabilities.
- Enforces local authorization and resource limits.
- Executes accepted tasks and reports their outcomes.

## Example workflow

A request originating on node A may be handled by a capability on node B:

```text
request -> eve -> eef -> eefn B -> eef -> eve -> user
```

The specific messages, channels, and available capabilities vary by implementation version. Network encryption alone does not authorize a task. The receiving node must independently enforce permission boundaries.

## Networking dependency

eve should use eef's supported transport and authorization interfaces. Pairing,
reconnection, relay paths, and any direct peer transfer depend on the specific eef
version and configuration. This repository does not define an eef release schedule
or claim that those modes are available.

## Adaptive distributed intelligence

Direction recorded 2026-11-10. This is an architecture exploration, not an
implemented system, a selected model topology or a fixed technical specification.
It builds on eef's planned
[general-purpose adaptive resource management](https://github.com/eepyfishy/eef/blob/main/docs/V0.5-CONSIDERATIONS.md#adaptive-resource-management-v05).
Resource monitoring, local-owner priority, contribution policy, model-asset
management and executor scheduling belong there and serve applications beyond eve.

### Continuous operation with a lightweight baseline

Aim for a continuous, low-latency assistant experience, while separating service
availability from continuous heavyweight inference. Explore a small responsive
baseline with event-driven or selectively invoked processing, and vary reasoning
effort, processing depth and optional background work as resources change.
Availability is a product goal; no latency, always-loaded model or uninterrupted
GPU service is guaranteed by this note.

### Fast startup on lower-end devices

**Designed, not implemented.** eve should start quickly and keep low idle CPU,
RAM and storage overhead on lower-end devices. Make the interface, controls and
status available while models and optional capabilities initialize. Report
application availability, connection state and actual inference readiness
separately; an open interface must not imply that a model is ready to respond.

Keep large model loads, full memory-history reconstruction, training and optional
background processing off the critical startup path. Explore bounded restoration
from derived memory views and incremental initialization while preserving the
authoritative event log, provenance and consent boundaries. Use authorized remote
compute when available, and offer a useful reduced local experience or clear
unavailability when suitable compute is absent. No fixed model or GPU is required
just to open eve and inspect or control its state.

Measure time to usable controls, time to the first assistant response, idle
resource use and behavior during disconnection on representative low-end
hardware. Startup, memory and package-size budgets remain to be chosen from those
measurements. This requirement does not add a new eef v0.4 feature or promise
instant reasoning on every device.

eve should describe a task's needs and permitted alternatives through eef's typed
services. eef places authorized work against actual capacity; eve decides what
reduced assistant behavior is acceptable. Neither model output nor an urgency
label may override a node owner's limits, local applications or revoked sharing.

### Cooperating and replaceable models

Explore multiple smaller neural networks cooperating across available GPUs,
rather than relying exclusively on one large model. Potential roles include
language interaction, planning, perception, speech and task-specific processing.
Compare this with a single suitable model and hybrid arrangements; no particular
decomposition, model family or orchestration algorithm is selected.

Allow flexible specialization, replication, placement and model selection based
on measured capability, compatibility, response time, quality, cost and permitted
data destinations. Replicas might improve availability or handle concurrent work;
specialists might reduce the cost of a particular task. Coordination, transfers,
duplicated state and cold model loads can also increase latency and resource use.
Measure the complete workflow instead of assuming smaller or distributed models
are faster or better. Cooperation does not imply pooled VRAM, splitting one
model across machines or transparent compatibility between different models.

Avoid fixed dependencies on particular models, devices, GPU counts or hardware
configurations. Model/backend adapters should allow replacements where their
capabilities and contracts fit. Keep future dedicated eve models and learning
mechanisms possible, without making training, online learning or automatic
self-modification prerequisites for the assistant.

### Assistant state outlives model instances

Where feasible, keep identity, memory, conversation context and persistent task
state independent of any individual model process or executor. Loading, unloading,
replacing or relocating a model must not redefine the assistant or discard the
authoritative task record. Model-local caches and hidden/reasoning state may be
non-portable; define explicit reconstructible context and checkpoints rather than
promising seamless transfer of every internal state.

eve owns assistant-specific state and interpretation of continuity. eef retains
its authoritative job lifecycle and execution receipts; eve should reference and
reconcile them rather than create a competing execution journal. Separate
personal identity/memory from optional shared assistant state. Resource sharing
does not merge users' assistants or grant access to their private context.

Only disclose the context needed for an authorized model request to permitted
destinations. A remote executor may see that supplied context; sharing spare GPU
capacity does not make private processing on an untrusted host confidential.
Define retention, tenant isolation and trusted/local-only choices alongside
placement. Model caches are not the authoritative home of assistant memory.

### Adaptation and graceful degradation

When capacity falls, consider reducing optional background analysis, invoking a
cheaper compatible model, using fewer specialists or replicas, shortening an
approved processing path, or deferring work. Preserve safety checks and approval
requirements; reduced resources must not silently weaken them. Make meaningful
changes in available capabilities, response quality or expected delay visible.

One online node should provide the useful subset it can support. If all eligible
nodes are busy, allow bounded waiting, an authorized reduced mode or an explicit
unavailable response. Preserve pending tasks and explain interruptions without
claiming work finished. No model available should mean a visible degraded state,
not invented results or mandatory access to another participant's GPU. Returning
capacity may restore eligible behavior within current policy, without replaying
uncertain device actions or restoring revoked permissions.

### Open architectural decisions

- Which roles benefit from specialists or replicas, and how are their outputs,
  contracts, quality and end-to-end latency evaluated?
- How are latency/quality budgets, reasoning effort and acceptable degraded
  modes expressed without coupling eve to a specific scheduler or model?
- What is the minimum responsive baseline on one constrained PC, and what
  happens when no inference service is available?
- Where is authoritative assistant state stored, and how are durability,
  concurrent updates, privacy, model-version changes and context reconstruction
  handled independently of eef's job records?
- Which task/model state can be checkpointed or migrated safely? How are
  non-portable caches and interrupted multi-model work treated?
- What future dedicated models or learning mechanisms are useful, and what
  consent, data provenance, evaluation, rollback and versioning would they need?

Explore these through measured scenarios in the [roadmap](roadmap.md), without
promising that every mechanism belongs in the first public release.

## Design constraints

- Avoid equating language models with the whole assistant.
- Do not require the coordinator to host heavyweight AI models.
- Do not equate membership in a network with permission to access every resource.
- Keep the capability interface understandable to non-eve applications.
