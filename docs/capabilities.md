# Capabilities and implementation status

A first eve runs as a [module for eef](module.md). What has been tried for real
is listed first; everything in the second table is planned. Features implemented
in eef alone do not prove an eve integration works.

## Tried for real

Version 0.2.0 (cbd6c2c) inside an installed eef test build (0.5.0-alpha.18) on
Windows 11, with a local language model and two connected nodes:

| Capability | Seen | Not tried for real yet |
| --- | --- | --- |
| Conversation | Answers in English and Thai | Long conversations |
| How your nodes are | Shows both nodes; answers questions about them | |
| Warnings | One warning about a nearly full drive, as a notice and on her page | Memory, heat, a node going offline |
| Forgetting a person | Their texts are gone from her file | |
| Routines | A reminder at the agreed time (0.1.0) | Again with 0.2.0 |
| Doing things on nodes (0.3.0, eef 0.5.0-alpha.19) | Looked in a folder and read a file after a yes, left one, did nothing while it was off, did it unasked once allowed; an instruction inside the file had no effect. A local model chose the right task, or none, in all 18 test requests | Notices, writing files and opening apps; another node |
| Change some permissions, and the camera or microphone, when told to or when what was asked needs it | eve's and eef's tests, and a small local model with a made-up person | A longer time in daily use |
| Private chat and group chats | Two nodes in eve's tests; a small local model in made-up groups, also asked to tell private things | Two real nodes |
| Memory shared by nodes | Only in eef's tests, with a helper program | Two real nodes |

## Planned

| Capability | Public objective | Public verification |
| --- | --- | --- |
| Assistant interaction | Interpret requests and return useful responses | Planned |
| Tool/capability requests | Call approved eef capabilities | Planned |
| Multi-node task execution | Request work on a different node | Planned |
| Permission-aware operations | Reject tasks without the required authority | Planned |
| Model flexibility | Support interchangeable model backends | Planned |
| Voice and media workflows | Accept audio/video-related input through integrations | Planned |
| Cross-interface continuity | Maintain a coherent assistant identity across interfaces | Planned |
| Multi-instance tasks | Handle unrelated tasks concurrently | Proposed |
| Group resource cooperation | Access contributed, narrowly approved resources | Planned / depends on eef |
| Direct peer transfers | Move approved data between peers | Planned / depends on eef networking |

## How to update this page

For each confirmed feature, record:

- **Version/commit:** the relevant public revision.
- **Evidence:** link to a test, demonstration, or release notes.
- **Conditions:** operating system, hardware, network setup, and permissions used.
- **Limitations:** known caveats and unsupported cases.

Do not infer implementation merely because a capability appears in architectural documentation.
