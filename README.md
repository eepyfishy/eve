# eve

**An assistant who lives on your own PCs.** You talk with her, she remembers what
you tell her, reminds you of things and does what you ask. She thinks with an AI
model on your PC, or on the PC of a friend who lends you one.

> **Early access.** eve works, but she is new and only for Windows. She comes with
> eef: [install page](https://eepyfishy.github.io/eef/) ·
> [ภาษาไทย](https://eepyfishy.github.io/eef/th.html)

## What she can do today

- **Talk**, in many languages, in one conversation that goes on. Tell her how she
  should be with you, and what you want to call her.
- **Remember** what you tell her. You see every memory on her page and can make her
  forget one or all of them.
- **Remind you**, once or every week. She asks first when the time is not clear, and changes it when you tell her.
- **Watch over your PCs**: she says it once when a drive is nearly full, a graphics
  card stays hot or a PC goes offline.
- **Do things on your PCs** when you ask, such as opening an app or finding a file.
  You decide which of these she may do, and which need your yes each time.
- **Chat in a group** with people on other PCs. What is said there stays there.

What comes next is on the [roadmap](https://claude.ai/artifact/9UVC5QuvHDjoxXes7GGLNs),
and everything planned is in the
[feature list](https://claude.ai/artifact/QGjBVc1fGRYUoDEuFXXvaD).

## Good to know

- **She can be wrong.** Her answers come from an AI model. Check what matters.
- **She tries each new model once.** A few made-up tasks show whether it can do things for
  you. With one that gets too many wrong she only talks. Her page shows the result.
- **Your memories stay on your own PCs.** If a friend lends you their model, their PC
  reads what you write to her, because it does the thinking.
- **Almost everything is off at first.** She gets only what you allow, and you can
  take it back.

## eve and eef

[eef](https://github.com/eepyfishy/eef) is the software that connects PCs and decides
what may happen on each of them. eve is a module of eef, like a mod is part of a
game. The download has both, and eve stays off until you press **Get eve**.

## For developers

eve is written in Rust. `cargo test` runs the tests, `cargo build --release` builds
her, and she needs eef 0.5. Start with [the module page](docs/module.md), then
[architecture](docs/architecture.md), [security](docs/security.md) and
[contributing](CONTRIBUTING.md). Older plans: [vision](docs/vision.md),
[capabilities](docs/capabilities.md), [roadmap](docs/roadmap.md).

[MIT License](LICENSE).
