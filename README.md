# ffcli

A lightweight desktop GUI wrapper around FFmpeg (built with Tauri v2 and Svelte 5) for browsing media folders, batch-converting files, and doing quick video/audio cuts on Linux and Windows.

## What it can do

- Browse local folders of video, audio, and image files and inspect their codecs, resolution, duration, and thumbnails.
- Batch-convert selected files using presets or custom FFmpeg arguments, grouped by media type.
- Create reusable presets manually or from an AI-generated JSON prompt, and export/import presets as JSON.
- Run FFmpeg tasks in a background queue with configurable worker threads, live progress, and job interruption.
- Quickly trim video and audio files with a waveform preview, optional audio fade-in/out, `-c copy` or frame-accurate re-encoding, and optional file overwrite.

## Requirements

`ffcli` requires **`ffmpeg`** and **`ffprobe`** in your system `PATH`:

- **Windows**: `winget install Gyan.FFmpeg` *(or extract a build, add its `bin` folder such as `C:\ffmpeg\bin` to `Path` in Environment Variables, and reopen `ffcli`)*
- **Fedora**: `sudo dnf install ffmpeg`
- **Ubuntu / Debian**: `sudo apt install ffmpeg`

## Development

Prerequisites: **Node.js**, **pnpm**, and **Rust** (`cargo`).

```bash
pnpm install
pnpm tauri dev
```

## Build Release

```bash
pnpm tauri build
```

Installers and binaries are output to `src-tauri/target/release/bundle/`.
