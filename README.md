# Rangka

> A 3D game engine written in Rust.

*Rangka* means "frame" or "skeleton" in Indonesian: the framework your game is built on.

**Status:** early development. This is a learning project, built step by step.

## Goals

- A general-purpose 3D engine, starting with isometric 2.5D games (ARPG, tactics, RTS, tower defense).
- Good-looking graphics that stay light on GPU memory.
- A Unity-style editor, written in Rust with egui.
- Runs on Windows and Linux; games also target Android and iOS.

## Tech

Rust, wgpu, winit, glam, bevy_ecs, bevy_reflect, rapier3d, serde + ron, glTF 2.0, kira, egui.

See [docs/PROJECT_NOTES.md](docs/PROJECT_NOTES.md) for the full plan and roadmap (in Indonesian).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this project, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
