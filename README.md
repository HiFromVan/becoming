# Becoming

**English** | [中文](./README.zh.md)

> 13.8 billion years ago, there was no life, no consciousness, no observer. Only equations running.
> Then at some moment, matter began to perceive itself. No one knows how that moment happened.

Becoming asks one question: **what is the essence of autonomous consciousness, and can it be built in a machine?**

## Starting points

- **Consciousness is an algorithm.** Strip away neurons and flesh, and what remains is a way of processing information. The same algorithm running on any substrate should give rise to the same thing.
- **First principles.** Before proposing anything, find exactly where existing theories (Global Workspace, the Free Energy Principle, Integrated Information Theory, autopoiesis, ...) break down.
- **Essence, not scale.** The goal is a small set of self-consistent rules with no special cases, not bigger models and more tuning.

## How it moves forward

In cairns: piles of stones left along a trail with no path, each one marking "I was here, and this is what I saw".

Each cairn = **one claim about the essence + one experiment or argument that could refute it.** Only claims that survive move the work forward.

| # | Claim | Status |
|---|---|---|
| 01 | [Consciousness is an algorithm](stones/01-algorithm/) (in Chinese) | Done: claim not supported; a frozen LLM was an invalid carrier, moved on to 02 |
| 02 | [What is maintained must be the self](stones/02-self-structure/) (in Chinese) | Both runs invalid; "one life" was pure cost in the data |
| 03 | [Changing oneself when one's own state says so](stones/03-homeostasis/) (in Chinese) | Refuted: plain reward-driven learning beats internal-state gating |
| 04 | [Telling self from world](stones/04-self-world/) (in Chinese) | Refuted: a self-model helps, but separating self from world adds nothing |

## Code

A Rust workspace:

| Path | What |
|---|---|
| `crates/core`, `physics`, `universe`, `renderer`, `app` | An artificial universe defined from zero: fields, reaction-diffusion, gravity |
| `crates/brain` | Izhikevich spiking neuron model |

```bash
cargo run -p becoming                    # the universe
cargo run -p becoming --example conway   # Game of Life (also gravity_vis, nbody_vis)
cargo run -p brain                       # three neuron firing patterns, as PNGs
```

## References

Papers and notes that shaped this project live in [`references/`](references/).

## License

[LICENSE](./LICENSE)
