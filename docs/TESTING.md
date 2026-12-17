# Testing and regression guide

This page is the checklist to run before merging a change that touches downloads,
processes, IPC or the download UI. Detailed descriptions of each suite live in the
[README](../README.md#development).

## Supported environments

| Area             | Supported                                                       |
| ---------------- | --------------------------------------------------------------- |
| Operating system | Windows 11 x64 with the WebView2 runtime (CI: `windows-latest`) |
| Node.js / pnpm   | Node 24.x, pnpm 10.33.0 (pinned in `package.json`)              |
| Rust             | Stable, `x86_64-pc-windows-msvc`, rustfmt and Clippy            |
| Media tools      | Versions pinned in `tests/install-media-test-tools.ps1` for CI  |

Windows 10, Linux and macOS have not been validated. Linux and macOS also need the
Tauri native prerequisites.

## Test layers

| Layer                     | Command                                  | Needs network or media tools        |
| ------------------------- | ---------------------------------------- | ----------------------------------- |
| Svelte stores and views   | `pnpm test`                              | No                                  |
| Production CSP and layout | `pnpm test:ui` (builds first)            | No (Chromium headless shell)        |
| Rust units and IPC        | `cargo test --locked` in `src-tauri`     | No (a compiled fake `yt-dlp`)       |
| Real offline downloads    | `real_offline_` tests, `--ignored`       | yt-dlp, FFmpeg, ffprobe; no network |
| Authorized public URLs    | `authorized_public_*` tests, `--ignored` | Network and an explicit URL         |

CI runs every layer except the last one. No CI test contacts a third-party media
host or uses credentials.

### Real offline downloads

The `real_offline_` tests run the real yt-dlp, FFmpeg and ffprobe against a
loopback HTTP server that serves the synthetic DASH fixture from
`src-tauri/tests/fixtures/download`. A path prefix injects a fault into the
segments the manifest references:

| Request                 | Behaviour                                   | Expected result                                |
| ----------------------- | ------------------------------------------- | ---------------------------------------------- |
| `/sample.mpd`           | Intact fixture                              | MKV merge, AAC, MP3 and WAV outputs published  |
| `/sample.mpd` twice     | Same output in the same folder              | Second file named `… (1).m4a`, first unchanged |
| `/truncated/sample.mpd` | Media segments close the connection halfway | `process_failed`, folder left empty            |
| `/corrupt/sample.mpd`   | Initialization segments replaced by garbage | `process_failed` on merge, folder left empty   |
| `/slow/sample.mpd`      | Media segments trickle in 256-byte pieces   | Cancelled mid-transfer, stops within 3 s       |
| `/malformed.mpd`        | Truncated XML manifest                      | `unsupported_content` at extraction            |
| `/missing.mpd`          | HTTP 404                                    | `network_error` at extraction                  |

Run them locally on Windows after installing the pinned tools:

```powershell
.\tests\install-media-test-tools.ps1 -Directory "$PWD\test-results\media-download-tools"
cargo test --manifest-path src-tauri/Cargo.toml --locked --features custom-protocol real_offline_ -- --ignored
```

The script verifies SHA-256 checksums and sets `MEDIA_DOWNLOADER_YT_DLP_PATH`,
`MEDIA_DOWNLOADER_FFMPEG_PATH` and `MEDIA_DOWNLOADER_FFPROBE_PATH` for the current
PowerShell session. Socket timeouts (15 s with retries) are not exercised with real tools to
keep the suite short; the overall deadline and the process-tree kill are covered
by the fake-tool tests.

## Before merging

1. `pnpm format:check`, `pnpm lint`, `pnpm check`, `pnpm test`
2. `pnpm test:ui`
3. In `src-tauri`: `cargo fmt --all -- --check`,
   `cargo clippy --locked --all-targets --features custom-protocol -- -D warnings`,
   `cargo test --locked --features custom-protocol`
4. The `real_offline_` tests when downloads, processes or publication changed
5. A manual desktop check when the download UI or queue changed (below)

## Manual desktop check

With `pnpm tauri dev` and media you are authorized to download:

1. Queue three downloads in a row. At most two run at once; the third shows
   **Queued** and starts when a slot frees.
2. Cancel the queued task: it never starts. Cancel a running task: its progress
   stops and no file appears in the destination.
3. Retry the cancelled task: it gets a new card and completes.
4. Switch views during a transfer: progress keeps updating in Downloads.
5. Point the destination at a removed folder: the task fails with settings guidance.

## Idle memory and CPU

`tests/measure-idle.ps1` starts a release build, waits on the Home view, then
reports the memory of the application and of every process it spawned (WebView2
included) and the average CPU over the sample. It stops only the processes it
started.

```powershell
pnpm tauri build --no-bundle -- --locked
.\tests\measure-idle.ps1 -WarmupSeconds 10 -SampleSeconds 30
```

Private bytes are the most comparable figure: the summed working set counts pages
shared between WebView2 processes several times. Results depend on the machine and
on the WebView2 version, so compare runs on the same machine only.

Reference measurement (2026-12-17, release build at the commit adding this page,
Windows 11 Home, Intel Core i5-12400F with 12 logical processors, 16 GB RAM,
WebView2 159.0.4402.55):

| Process            | Count | Private (MiB) | Working set (MiB) |
| ------------------ | ----- | ------------- | ----------------- |
| `media-downloader` | 1     | 5.2           | 28.7              |
| `msedgewebview2`   | 6     | 167.4         | 333.9             |
| **Total**          | 7     | 172.6         | 362.6             |

Idle CPU over 30 s: 0.02 % of the machine. This was a single run; repeat it before
drawing conclusions from small differences.
