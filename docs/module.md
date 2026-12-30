# The eve module

The first eve that runs: a small program that is always on, as a sandboxed
module of [eef](https://github.com/eepyfishy/eef). It is not a chat bot. There is
one ongoing conversation with each person, and between events eve only waits; no
model is loaded for that.

- **Remembers** what you tell her, per person, on your own nodes. Every memory is
  on her page with a button to forget it.
- **Never drops anything old** to make room (0.3.8, with eef 0.5.0-alpha.25). From 80% on her page says how
  full her memory of you is, at 90% she says so once, and reminders come also when it is full.
- **Routines:** she says something at a time you gave. One you ask
  for with a clear time starts at once and changes when you say so (0.5.28); when she
  is not sure she asks for a yes. No model is needed when the moment comes.
- **Models are parts, not eve.** She asks eef for an answer, never for a model by
  name. Another one can take its place without her losing anything.
- **Several nodes:** on a node without a model, another of your nodes answers.
- **Watches your nodes**, if you let her: a nearly full drive, memory that stays
  full, a graphics card that stays hot, a node that went offline. She says each
  once, you can turn each off, and no model runs for it.
- **Does things you ask for** (0.3.0): shows a notice on another node, looks in a folder,
  reads or writes a text file, opens an app, keeps eef's work off a node you need.
  eef decides about each: refused, started, or waiting for your yes. She says it
  is done only when eef says so. What a file or folder holds is shown to you and
  never given to a model, so words in a file cannot tell her what to do.
- **Private and in groups** (0.5.12): beside the private chat, her page has group chats with people at other
  nodes. Whoever makes a group adds and kicks people. In a group she answers when someone says "eve", replies to
  her or goes on talking with her. She has only what was said in that group, never anything from a private chat,
  and there she only talks: no reminders and nothing on your nodes. Everyone in a group can read all of it. The
  node that made it thinks for her. It needs `eefn modules permit eepyfishy.eve groups` and eef's chat on.
- **Honest:** what did not work is listed on her page, without anything you said.

She has no network and no files but her own folder. Models and notices work only
after `eefn modules permit eepyfishy.eve models` (and `notices`, `status`, `jobs`) on that node.
What she may do from which node is set in eef (docs/MODULE-COMMANDS.md there).

Needs eef 0.5.0-alpha.52 or newer.

| File | What |
| --- | --- |
| `src/eve.rs` | what she does when something happens |
| `src/memory.rs` | what she keeps for a person |
| `src/habits.rs` | what she picks up from how a person writes |
| `src/mind.rs` | what she asks a model, and what she makes of the answer |
| `src/clock.rs` | local time and routines |
| `src/tasks.rs` | what she can ask eef to do, and how she tells the end |
| `src/watch.rs` | how the nodes are, and what is worth a warning |
| `src/page.rs` | her page |
| `src/group.rs` | group chats, apart from everything she knows of a person |
| `src/eef.rs` | her line to eefn |

`cargo test` runs the tests. `build.sh` does the same with llvm-mingw instead of
Visual Studio's tools.

## How she is with you

With everyone, eve starts like someone you met online not long ago: friendly, honest, with opinions of
her own when you ask, and in correct grammar. Anything beyond that comes from you. Under **How I am with
you** on her page you say in your own words how she should be, such as "tease me more" or "keep it
short", and you can take it back there. It is kept with what she knows about you, counts for you alone,
and changes only how she talks: not what is true, and not what she may do.

From about 30 messages on she also picks up how you write, one thing at a time (0.4.0): in lower case, short or
at length, a face you use a lot, joking more when you laugh a lot. That is counted, no model judges you. Each is
listed there with a **Don't** button, and she drops one by herself when you stop doing it. Your own words win over
all of it, and none of it counts when you are sad or in trouble.

## What she knows about you

Every fact keeps when and on which node you told it. When you say that something changed, the old fact
is not deleted: it moves to **How it was before**, so she can still talk about it. If she got that wrong,
press **Still true**. **Forget** removes a fact for good. Older facts come along when you talk about
something they fit, so she does not have to read everything each time.

What you say about her, such as "your concept is an owl", she keeps too, marked **About eve**, so it is
never mixed up with you. Asked where she lives, she names the node and the folder.
