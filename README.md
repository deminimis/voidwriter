# Void Writer

A local-first desktop writer for Markdown and plain text. Draft a scene, organize a manuscript into chapters, or settle into a three-line writing view. Your work lives in regular files on your computer.

![Void Writer showing a formatted chapter beside the project library](docs/void-writer.png)

## Writing

- Switch between Markdown source and formatted editing with **MD**. The formatted editor loads on demand. Editing there can normalize Markdown syntax. Drafts with unsupported extensions, such as tables, open in source mode.
- Set the page width, font, and line spacing in **Writing preferences**. Typewriter mode keeps the caret at the center or upper third. Show the full page, focus a paragraph, or pick a window of 1–40 wrapped lines and dim or hide the surrounding text.
- Press **F11** for full-screen writing. Use **Esc** to exit. The clock opens a session timer and word goal. Word goals count net additions across drafts during the session.
- Use **Manuscript search** to find titles and passages, or open **Writing outline** to jump between headings and chapters.
- Name a snapshot before a rewrite, compare it with the current draft, or restore it. Restoring saves the current version first.

## Projects and exports

Choose **New project** in the library. Open **Manage project** to create, import, or reorder chapters. To attach an existing draft, use **Document actions → Move to project**. Chapters keep their own autosave and cursor position. Restoring a chapter from Trash brings it back to its place in the project.

| Export | Contents |
| --- | --- |
| Combined manuscript | Active chapters in order, with titles, in a single Markdown or text file |
| Chapter folder | Numbered Markdown files, such as `001 - The arrival.md` |
| Portable project backup | One `.voidproject` file with chapter order, drafts, Trash, selections, stars, and snapshots |

In Obsidian, use **Open folder as vault** on the chapter folder. In Scrivener, import the numbered Markdown files into the Binder and use the filenames to check the order. [Obsidian vault guide](https://obsidian.md/help/Files%2Band%2Bfolders/Manage%2Bvaults) · [Scrivener for Windows manual](https://www.literatureandlatte.com/downloads/scrivener-win-user_manual-altcolour.pdf#page=166)

Use **Document actions → Import project backup** to restore a separate copy of a project. Backups can be up to 128 MiB.

## Keyboard shortcuts

| Action | Windows and Linux | macOS |
| --- | --- | --- |
| New Markdown draft | Ctrl+N | ⌘N |
| New plain-text draft | Ctrl+Shift+N | ⌘⇧N |
| Import file | Ctrl+O | ⌘O |
| Save now | Ctrl+S | ⌘S |
| Export options | Ctrl+Shift+S | ⌘⇧S |
| Find in the current draft | Ctrl+F | ⌘F |
| Find and replace | Ctrl+H | ⌘⇧H |
| Manuscript search | Ctrl+K | ⌘K |
| Focus mode | Ctrl+Shift+F | ⌘⇧F |
| Full-screen writing | F11 | ⌃⌘F |
| Exit full screen | Esc | Esc |
| Previous or next chapter | Ctrl+Shift+Page Up / Down | ⌘⇧Page Up / Down |
| Writing timer and goals | Ctrl+Shift+T | ⌘⇧T |
| Toggle library | Ctrl+\ | ⌘\ |

## Build from source

Install [Rust](https://rustup.rs/) 1.93 or newer, [Node.js](https://nodejs.org/) 20.19+ on the 20.x line or 22.12+, and pnpm 10.33.2. If you need pnpm, run `npm install --global pnpm@10.33.2`.

| Platform | System prerequisites |
| --- | --- |
| Windows | Microsoft C++ Build Tools with **Desktop development with C++**, an MSVC Rust target, and WebView2 |
| macOS 13+ | Xcode Command Line Tools |
| Linux | WebKitGTK 4.1 and the desktop development packages for your distribution |

For Debian or Ubuntu, install the build libraries from the distribution packages. See the full [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for other distributions and platform setup.

```sh
sudo apt-get update
sudo apt-get install build-essential file libwebkit2gtk-4.1-dev libxdo-dev \
  libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

From the repository root, launch the development build.

```sh
pnpm install --frozen-lockfile
pnpm tauri dev
```

Run the checks and build a native bundle on your current platform. Bundles go to `src-tauri/target/release/bundle/`. For an executable without packaging, use `pnpm tauri build --no-bundle`.

```sh
pnpm check
cargo test --locked --manifest-path src-tauri/Cargo.toml
pnpm tauri build
```

The [GitHub Actions workflow](.github/workflows/check.yml) checks desktop builds on Windows, Apple Silicon and Intel macOS, and Ubuntu.

## Release builds

On GitHub, open **Actions → Release builds → Run workflow**. When the jobs finish, download the three files from the run's **Artifacts** section and attach them to a GitHub release. The [release workflow](.github/workflows/release-builds.yml) builds the files without publishing a release.

| Platform | Release file | Run it |
| --- | --- | --- |
| Windows 10 or 11, x64 | `.exe` | Open the executable. It requires Microsoft Edge WebView2. |
| Linux x64 | `.AppImage` | Run `chmod +x Void-Writer-*-linux-x64.AppImage` and open the file. The build uses Ubuntu 22.04 as its baseline. |
| macOS 13+, Intel or Apple Silicon | `.zip` | Extract and open `Void Writer.app`. The workflow uses an ad hoc signature, so macOS may require approval in Privacy & Security. |

Each build runs without an installer and stores the library in the usual per-user location.

If FUSE is unavailable on Linux, run the AppImage with `--appimage-extract-and-run`.

## Local storage

The library lives in the operating system’s per-user local data directory under `app.voidwriter.desktop`. On Windows that is `%LOCALAPPDATA%\app.voidwriter.desktop`. Drafts are UTF-8 Markdown or plain-text files with JSON metadata. Projects keep their chapters and chapter order together in dedicated folders. A single draft can be up to 4 MiB.

Autosave writes files atomically and flushes pending edits on normal close or when switching drafts. Void Writer reopens the last draft at its saved cursor and scroll position. An abrupt termination can lose edits made after the last completed save. Automatic snapshots preserve up to 12 earlier versions per draft, with at least 15 minutes between checkpoints. Named snapshots and restore points are kept separately.
