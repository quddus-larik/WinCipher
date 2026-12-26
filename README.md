<p align="center">
  <img src="src-tauri/icons/icon.png" alt="WinCipher logo" width="120" height="120" />
</p>

<h1 align="center">WinCipher</h1>

<p align="center">
  <strong>A minimal Windows app that converts files into other formats quickly, privately, and entirely offline.</strong>
</p>

<p align="center">
  Just install, drop your files in, and convert with WinCipher.
</p>

<p align="center">
  <a href="https://github.com/quddus-larik/WinCipher/releases">
    <img alt="Download for Windows" src="https://img.shields.io/badge/Download-Windows-0ea5e9?style=for-the-badge&logo=windows11&logoColor=white" />
  </a>
  <img alt="Offline first" src="https://img.shields.io/badge/Offline-100%25-16a34a?style=for-the-badge" />
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24c8d8?style=for-the-badge&logo=tauri&logoColor=white" />
  <img alt="React 19" src="https://img.shields.io/badge/React-19-087ea4?style=for-the-badge&logo=react&logoColor=white" />
</p>

<p align="center">
  <img alt="TypeScript" src="https://img.shields.io/badge/TypeScript-6-3178c6?style=flat-square&logo=typescript&logoColor=white" />
  <img alt="Vite" src="https://img.shields.io/badge/Vite-8-646cff?style=flat-square&logo=vite&logoColor=white" />
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024-000000?style=flat-square&logo=rust&logoColor=white" />
  <img alt="Tailwind CSS" src="https://img.shields.io/badge/Tailwind_CSS-4-06b6d4?style=flat-square&logo=tailwindcss&logoColor=white" />
</p>

---
<img src="./src/assets/instant-mode-ui.gif" >

## Why WinCipher?

Most converters make you upload your files, create an account, or wait through an ad-filled website. WinCipher does none of that.

- **Fast** — native image, audio, document, and PDF conversion powered by Rust.
- **Private** — your files never leave your computer.
- **Offline** — no internet connection required.
- **Minimal** — a tiny Windows app built for one job: convert and save.
- **Batch-friendly** — convert multiple files and save them all to a folder in one flow.
- **Explorer context menu** — right-click supported files in Windows File Explorer to convert directly from the **Convert** submenu (silent background conversion, or **Select Pages** for PDF-to-image).
- **Clear feedback** — per-file progress, inline errors, and a success check when conversion completes.
- **Signed auto-updates** — checks GitHub Releases for new versions in the title bar.

## Supported formats

WinCipher supports native image, audio, document, PDF, and video-to-audio conversion:

| Type | Input | Convert to |
| --- | --- | --- |
| Image | PNG, JPG / JPEG / JFIF, WEBP, BMP, GIF, TIFF / TIF, ICO, TGA, QOI, PNM / PPM / PGM / PBM / PAM, HDR, FF | Any other supported image format above, plus **PDF** |
| Audio | MP1, MP2, MP3, WAV / WAVE, FLAC, AAC, M4A / MP4A, M4B, OGG / OGA, AIFF / AIF / AIFC, CAF, MKA | WAV, FLAC, MP3, AAC, M4A, AIFF (excluding same format) |
| Video *(audio extraction)* | MP4, M4V, MOV, MKV | WAV, FLAC, MP3, AAC, M4A, AIFF |
| Document | DOC | DOCX, Markdown, HTML, TXT, PDF |
| Document | DOCX | Markdown, HTML, TXT, PDF |
| Document | TXT | Markdown, HTML, DOCX, PDF |
| Document | Markdown (`MD` / `MARKDOWN`) | TXT, HTML, DOCX, PDF |
| Document | HTML (`HTML` / `HTM`) | TXT, Markdown, DOCX, PDF |
| PDF *(images)* | PDF | PNG, JPG / JPEG, WEBP, BMP, GIF, TIFF, TGA, QOI *(with **Select Pages** preview window)* |
| PDF *(text/docs)* | PDF | TXT, Markdown, HTML, DOCX |

Only conversions that can be completed by the native conversion engine are shown, so you never pick an unsupported output format.

- Large images exported to **ICO** are automatically resized to fit within `256×256` while preserving aspect ratio.
- **MP4 / M4V / MOV / MKV** extract the audio track when it uses a supported codec (AAC, MP3, FLAC, PCM, ALAC, Vorbis, ADPCM). Full video-to-video conversion is not yet supported.
- **HEIC / HEIF** images are not supported yet.
- For **PDF → image**, use **Select Pages** in the app (or click the target format from the Windows Explorer **Convert** submenu) to pick which pages to export. **PDF → TXT / Markdown / HTML / DOCX** extracts text from the whole document directly, or only the selected pages if you used **Select Pages**.

## Windows Explorer context menu

After launching WinCipher once, it registers a cascading **Convert** submenu under `HKEY_CURRENT_USER` (no administrator privileges required):

1. Right-click a supported file in **File Explorer**. *(On Windows 11, click **Show more options** or press `Shift + Right-Click`.)*
2. Hover **Convert** and choose a target format.
3. Images, audio, documents, and PDF-to-text convert silently in the background and save next to the original file (without overwriting existing files).
4. PDF-to-image opens the **Select Pages** window and saves the selected pages alongside the source PDF.

Context-menu registry entries are automatically removed on uninstall via the NSIS post-uninstall hook.

## Install

1. Open the [Releases page](https://github.com/quddus-larik/WinCipher/releases).
2. Download the latest Windows installer.
3. Install and launch **WinCipher**.
4. Drag images, audio, video (for audio extraction), document, or PDF files into the window — or click the **+** button to choose files.
5. Select an output format for each file, then click **Convert** or **Convert all**.
6. Click **Save** or **Save all** and choose a destination folder using the native Windows folder picker.

That's it. No accounts, no uploads, no waiting.

## Development

### Prerequisites

- [Node.js](https://nodejs.org/) and [pnpm](https://pnpm.io/)
- [Rust](https://www.rust-lang.org/tools/install) with the stable toolchain
- [Tauri 2 Windows prerequisites](https://v2.tauri.app/start/prerequisites/) (WebView2 and the MSVC build tools)

### Run locally

```bash
pnpm install
pnpm tauri dev
```

This starts the full desktop app. `pnpm dev` runs only the Vite frontend and does not include the Rust conversion backend.

### Build

```bash
pnpm tauri build
```

The Windows installer and executable are written under `src-tauri/target/release/bundle/`.

> **Note:** `tsconfig.json` no longer uses the deprecated `baseUrl` option, so `pnpm build` passes without `TS5101` workarounds.

### Type checking

```bash
pnpm exec tsc --noEmit
```

## Tech stack

- **Tauri 2** — lightweight native desktop shell
- **Rust** — image, audio, and document decoding, conversion, and native file saving
- **React 19 + TypeScript 6** — UI and state
- **Vite 8** — frontend tooling
- **Tailwind CSS 4** — styling
- **React Aria Components + shadcn** — accessible UI primitives
- **Hugeicons** — icons

## Project structure

```text
src/                  React frontend
  components/         UI, file table, title bar
    ui/windows/       PDF page picker popup window
  config/             Supported format conversion matrix
  hooks/              File upload and drag/drop state
  lib/                Format detection and conversion helpers
src-tauri/            Rust backend
  src/lib.rs          Tauri commands, PDF handling, CLI routing
  src/converter.rs    Shared image, audio, document, and PDF converters
  src/registry.rs     Windows Explorer context menu registration
  resources/          Bundled pdfium.dll and third-party licenses
  windows/hooks.nsh   NSIS post-uninstall context menu cleanup
  icons/              App icons and logo
```

## Privacy

WinCipher processes every file locally. Converted files are held in memory by the Rust backend only until you save them or remove them from the queue. Nothing is sent to a server.

---

<p align="center">
  Made for quick, quiet, offline file conversion.
</p>
