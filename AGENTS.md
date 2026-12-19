# Swivl — Agent & Repository Guide

## Overview
**Swivl** is a high-performance Windows desktop launcher, Start Menu replacement, Run dialog, MRU Task Switcher, Virtual Desktop Manager, and Power/Shutdown menu built in **Rust** with **egui** (`eframe` / `egui_wgpu` or `egui_glow`).

- **Shared Kit**: Use `LarryC42/kit` where applicable for shared Rust/`egui` utilities, theming, or windowing helpers.
- **Target OS**: Windows 10 / Windows 11 (Win32 APIs via the `windows` crate).

## Project Structure
- `docs/DESIGN.md` — Visual design, UX flows, card aesthetics, virtualized list behavior, and keyboard-first ergonomics.
- `docs/ARCHITECTURE.md` — Crate layout, threading model, Win32 integration, icon/card caching, and virtual desktop/power subsystems.
- `docs/FEATURES.md` — Complete feature specification for Available (Run), Running (Task Switcher + Virtual Desktops), and Shutdown/Power.

## Development Conventions
- **Performance First**: Never block the `egui` UI thread with filesystem scans, icon extraction, or Win32 window/desktop enumeration. Run indexing and thumbnail/icon extraction on background worker threads and communicate via lock-free or bounded channels.
- **Virtualization**: Both the Available and Running lists MUST use virtualized scrolling (only laying out and painting visible cards + a small overscan buffer).
- **Caching**: Extracted icons (`.exe`, `.ico`, `.lnk`, `.cpl`, script badges) and rendered card metadata/thumbnails must be cached in memory (and optionally persisted to disk) as `egui::TextureHandle`s.
- **Keyboard-First**: Every core action (switching views via `Tab`, filtering, launching, switching virtual desktops, closing apps, opening the Shutdown menu) must be reachable without touching the mouse.
- **Error Handling**: Log Win32/COM errors gracefully without crashing the launcher; degrade cleanly if a virtual desktop COM interface or Windows Update power state is unavailable.

## Build & Verification
- `cargo check` / `cargo build` — Verify compilation.
- `cargo test` — Run unit and integration tests.
- `cargo clippy --all-targets` — Enforce lints and idiomatic Rust.
