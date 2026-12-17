# Media Downloader

A lightweight, open-source desktop application for downloading and managing media, built with **Tauri 2, Rust, Svelte 5, SvelteKit and TypeScript**.

> [!IMPORTANT]
> **Early development (v0.1.0).** Analyze a public media URL, choose an output, and download one item through Rust/yt-dlp. FFmpeg merges or converts streams when required. Settings manage the native destination and local tool checks.

## Goals

- Provide a clean, responsive desktop interface for media downloads.
- Keep downloads, process management, and filesystem operations in Rust.
- Use **yt-dlp** for media extraction and downloads and **FFmpeg** for media processing.
- Keep idle RAM and CPU usage low; avoid unnecessary background processes.
- Start with Windows, then work toward Linux and macOS support.
- Design for maintainability, testability, accessibility, and secure process execution.

Only download content you are authorized to access, and respect applicable laws and platform terms.

## Technology stack

| Layer                   | Technology             |
| ----------------------- | ---------------------- |
| Desktop application     | Tauri 2                |
| Backend                 | Rust                   |
| Frontend                | Svelte 5 + SvelteKit 2 |
| Frontend language       | TypeScript             |
| Frontend tooling        | Vite + pnpm            |
| Media extraction        | yt-dlp                 |
| Media processing        | FFmpeg                 |
| Asynchronous operations | Tokio                  |
| Styling                 | Tailwind CSS 4         |

## Project status and roadmap

The application shell runs locally; the downloader features are being developed incrementally.

- [x] [CORE-001: Configure project tooling and quality checks](https://github.com/Sylapho/media-downloader/issues/1)
- [x] [CORE-002: Detect yt-dlp and FFmpeg dependencies from Rust](https://github.com/Sylapho/media-downloader/issues/2)
- [x] [CORE-003: Extract media metadata with yt-dlp](https://github.com/Sylapho/media-downloader/issues/3)
- [x] [UI-001: Build the application's main layout](https://github.com/Sylapho/media-downloader/issues/4)
- [x] [UI-002: Connect URL input and media preview to Rust extraction](https://github.com/Sylapho/media-downloader/issues/5)
- [x] [CORE-004: Support yt-dlp JavaScript runtimes reliably](https://github.com/Sylapho/media-downloader/issues/6)
- [x] [SEC-001: Define and enforce extraction and WebView security boundaries](https://github.com/Sylapho/media-downloader/issues/7)
- [x] [DOWNLOAD-001: Define download profiles and safe format selection](https://github.com/Sylapho/media-downloader/issues/8)
- [x] [DOWNLOAD-002: Choose and validate local download destinations](https://github.com/Sylapho/media-downloader/issues/9)
- [x] [DOWNLOAD-003: Implement one end-to-end download in Rust](https://github.com/Sylapho/media-downloader/issues/10)
- [x] [DOWNLOAD-004: Stream progress and post-processing events](https://github.com/Sylapho/media-downloader/issues/11)
- [x] [DOWNLOAD-005: Cancel downloads and clean up subprocesses safely](https://github.com/Sylapho/media-downloader/issues/12)
- [x] [UI-003: Build the download flow and live download cards](https://github.com/Sylapho/media-downloader/issues/13)
- [x] [DOWNLOAD-006: Add an in-memory queue and concurrency limits](https://github.com/Sylapho/media-downloader/issues/15)
- [x] [QA-001: Add offline download integration and failure-regression coverage](https://github.com/Sylapho/media-downloader/issues/14)

Later milestones include persistent history, packaging of external tools, and native installers. See [GitHub Issues](https://github.com/Sylapho/media-downloader/issues) for progress.

## Development

### Prerequisites

- [Node.js](https://nodejs.org/) **24.x** and [pnpm](https://pnpm.io/) **10.33.0** (pinned in `package.json`; install with `npm install --global pnpm@10.33.0`)
- [Rust](https://rustup.rs/) stable with the appropriate target toolchain, plus `rustup component add rustfmt clippy`
- [Tauri 2 system prerequisites](https://v2.tauri.app/start/prerequisites/) for your operating system

On **Windows**, install the Microsoft C++ Build Tools with **Desktop development with C++**, including MSVC and the Windows SDK. The Microsoft WebView2 runtime is also required.

Use the `x86_64-pc-windows-msvc` Rust toolchain on Windows. On Linux or macOS, install the native dependencies listed in the linked Tauri prerequisites before running Cargo or Tauri commands.

**Note:** Missing media tools do not prevent the application from starting. Dependency checks use version-only commands; metadata extraction requires yt-dlp. The app does not install or download external binaries automatically.

### Local media dependencies

Install [yt-dlp](https://github.com/yt-dlp/yt-dlp#installation) and a [FFmpeg package](https://ffmpeg.org/download.html) containing both `ffmpeg` and `ffprobe`. On Windows, use the native `.exe` binaries. Add their executable folders to `PATH`, then restart the app (and the terminal used to launch it) so it inherits the new environment. Open **Settings**: the **Media dependencies** section displays each tool's availability, detected version and any corrective guidance. **Check again** refreshes the results.

The initial supported-version policy is **yt-dlp ≥ 2024.01.01**, **FFmpeg ≥ 6.0** and **ffprobe ≥ 6.0**. Prefer current releases. Numbered FFmpeg releases with vendor suffixes (for example `8.0.1-essentials_build`) and yt-dlp date versions with numeric nightly suffixes are recognized. Unnumbered FFmpeg Git snapshots cannot establish the minimum supported version and are reported unavailable. This check verifies executability and version, not future compatibility with every media site or codec.

To override `PATH` lookup, set any of these environment variables to the **absolute executable file path**, not its containing directory:

| Variable                        | Tool    |
| ------------------------------- | ------- |
| `MEDIA_DOWNLOADER_YT_DLP_PATH`  | yt-dlp  |
| `MEDIA_DOWNLOADER_FFMPEG_PATH`  | ffmpeg  |
| `MEDIA_DOWNLOADER_FFPROBE_PATH` | ffprobe |
| `MEDIA_DOWNLOADER_DENO_PATH`    | Deno    |
| `MEDIA_DOWNLOADER_NODE_PATH`    | Node    |

Example in PowerShell, before `pnpm tauri dev`:

```powershell
$env:MEDIA_DOWNLOADER_YT_DLP_PATH = 'C:\Media Tools\yt-dlp.exe'
$env:MEDIA_DOWNLOADER_FFMPEG_PATH = 'C:\Media Tools\ffmpeg.exe'
$env:MEDIA_DOWNLOADER_FFPROBE_PATH = 'C:\Media Tools\ffprobe.exe'
pnpm tauri dev
```

Spaces are supported; the quotes above are PowerShell syntax and must not be part of the variable's value. An invalid configured path reports an error without silently falling back to another executable. Empty or relative configured paths and `.bat`/`.cmd` scripts are rejected. With no override, lookup uses absolute `PATH` directories and native executable names; relative/empty PATH entries and implicit current-directory lookup are excluded.

Rust runs checks concurrently through `tokio::process::Command`, with fixed version arguments, no shell and a five-second timeout per process. Output is limited to 16 KiB per stream; timed-out or cancelled processes are terminated. The frontend only invokes the typed `check_dependencies` Tauri command. Executable resolution and the process runner are separate interfaces so bundled sidecars can be added later without changing the status contract.

### Media metadata API

Rust's dedicated `YtDlpExtractor` service exposes the asynchronous Tauri command `get_media_info({ url })`. The typed frontend adapter is [`src/lib/media-info.ts`](src/lib/media-info.ts):

```typescript
import { getMediaInfo } from "$lib/media-info";

const info = await getMediaInfo("https://www.youtube.com/watch?v=jNQXAC9IVRw");
console.log(info.title, info.duration, info.formats);
```

In **New media**, paste a public URL and click **Preview media** or press Enter. The shell invokes this command and displays title, uploader, duration, thumbnail and source formats. It never starts a download from the preview.

`get_media_info` returns metadata (`id`, `title`, `duration`, `thumbnail`, `uploader`, `isLive`, `hasDrm`, `formats`) plus Rust-generated `downloadChoices`. Serialized fields use camelCase in both Rust and TypeScript. Optional/unknown metadata is `null`; `formats` is always an array. Each format contains `formatId`, `extension`, `formatNote`, codecs, `hasAudio`/`hasVideo`, dimensions, frame rate, bitrates, sample rate and exact/estimated file sizes. Duration is in seconds, bitrates in kbps, sample rate in Hz and sizes in bytes. A codec explicitly marked absent produces `hasAudio` or `hasVideo: false`; missing codec information produces `null`. Storyboards and known live/DRM formats are omitted. Repeated IDs appear once in the source table but are excluded from output selection because they cannot identify a unique stream. Raw stream URLs, headers and cookies are not returned.

Input must be one HTTP(S) URL of at most 4,096 bytes, without credentials, control characters, local/internal hostnames or nonpublic numeric addresses. Rust checks the initial hostname's DNS answers before starting tools and rejects any nonpublic address, including mixed answers. This check does not pin DNS into yt-dlp or control its subsequent requests/redirects. Executable paths and arguments cannot be supplied through IPC. See [SECURITY.md](SECURITY.md) for the threat model, exact enforceable boundaries and residual risks.

The adapter passes separate arguments, including `--no-playlist --dump-single-json --simulate --skip-download`. It ignores user configuration and plugin directories, disables the disk cache, and limits extraction to one item. It never downloads media or writes metadata files. The operation has a 30-second deadline including runtime detection, a 4 MiB JSON limit and a 64 KiB diagnostic limit for extraction. Timeouts, output-limit errors and cancellation terminate the process. FFmpeg/ffprobe are not prerequisites for this metadata operation.

Failures reject the IPC promise with a typed `{ code, message }` object. `invalid_url`, `unsupported_content`, `timeout` and `missing_yt_dlp` are distinct. Additional codes cover executable configuration/permissions, authentication requirements, JavaScript runtime requirements, network failures, excessive output, invalid metadata and other extraction failures. Messages provide corrective guidance without exposing raw tool diagnostics. Cookies, login and playlist extraction are outside this API.

### Output profiles

The preview's **Output choices** radios select a profile locally; choosing a radio never starts a download. Rust owns format policy in `download_profiles.rs`; TypeScript owns presentation and the selected profile. **Download selected output** explicitly sends only a URL and profile. The metadata IPC returns four choices, each with a plan or an explanation of why it is unavailable.

| Profile        | Output policy                                                                                                                                                                                                                                             |
| -------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `best_video`   | Best available original video with sound where confirmed audio exists. Use a progressive source directly, or merge supported separate video/audio streams into MKV without re-encoding. A genuinely video-only source is explicitly labeled **no sound**. |
| `source_audio` | Prefer an audio-only source in its original container/codec, without FFmpeg. If only combined sources exist, extract their audio with FFmpeg without re-encoding.                                                                                         |
| `mp3_audio`    | Explicit FFmpeg MP3 output; re-encoding is lossy. Existing MP3 may be reused.                                                                                                                                                                             |
| `wav_audio`    | Explicit FFmpeg WAV output; decoding lossy audio does not restore lost detail and may greatly increase size.                                                                                                                                              |

Ranking is deterministic: video height, frame rate, then reported video bitrate (total bitrate if video bitrate is absent); audio bitrate (total bitrate for an audio-only source), then sample rate. Unknown values do not invent quality, codecs or sizes. Prefer a direct progressive stream on a video-quality tie, then use stable format-ID tie breaks. Audio-only sources remain preferred over extracting from combined streams. Selection does not infer HDR, language preference or perceptual quality absent from metadata.

Plans enumerate bounded, ranked alternatives (up to nine video alternatives, six conversion alternatives, three direct/extracted audio alternatives). yt-dlp selectors use `best*[format_id=ID]` with verified stream-kind filters; `+` joins separate streams and `/` provides ordered format-availability fallback. Safe IDs are 1–128 ASCII letters/digits/`_`/`-`/`.`, beginning with a letter/digit. Selector keywords such as `best` and `mp4` are interpreted as literal IDs by the identity filter. Unsafe/ambiguous IDs are never inserted as selector grammar. Output processing options are fixed enums, not frontend flags.

Progressive alternatives retain their source container; `--merge-output-format mkv` affects only a real merge. Every plan describes its actual streams, container and operation. The executor re-extracts/re-plans and pins the highest-ranked validated alternative, including its extension; if that format disappears, it fails rather than silently changing output. Numeric format IDs are quoted as strings in yt-dlp filters. Missing processing tools can yield a lower-quality combined video source, without discarding available audio. Direct audio selections never include extraction options.

Merging/extraction/conversion requires supported FFmpeg and ffprobe. Rust probes versions and FFmpeg's encoder list with fixed arguments, a five-second shared deadline and bounded output; preview analysis stays bounded to 30 seconds. MP3 requires `libmp3lame`, WAV requires `pcm_s16le`. Failed checks disable conversions while direct outputs remain usable. Execution revalidates these checks and binds resolved executable paths. For yt-dlp processing, ffprobe must be the companion of ffmpeg in the same folder; mismatched overrides fail with setup guidance.

Conservative processing compatibility covers H.264/HEVC/VP8/VP9/AV1 video with AAC/ALAC/Opus/Vorbis/MP3/FLAC audio for MKV merges and known audio families for extraction/conversion. Combined sources also need a recognized video container (MP4/WebM/MKV/MOV/AVI/FLV/TS/M2TS/MPEG/MPG/3GP). Other codecs remain eligible for direct outputs with confirmed streams and a valid extension. These checks do not guarantee every source will decode or fit the disk. Reported sizes describe **source bytes**, not converted output sizes.

### Download queue

Choose the destination in **Settings**, preview a public URL, select an available output, then click **Download selected output**. You can queue several downloads this way: Rust runs at most two at once, oldest first, and the others wait as **Waiting in queue**. When a task starts, Rust revalidates the destination, metadata, formats and tools. **Downloads** lists the tasks of this session, newest first, with the running and waiting counts; each card shows queued, preparing, downloading, processing, completed, failed or cancelled state. During the transfer it shows received bytes, total size, speed, time remaining and the current stream (for example 1 of 2 when video and audio are merged). A percentage appears only when yt-dlp reports an exact total; an estimated total is labelled as approximate and an unknown total keeps the bar indeterminate. FFmpeg processing is always indeterminate. **Cancel download** stops a running task or removes a queued one before it starts; **Retry** queues a failed or cancelled task again with the same URL and output. Editing the URL invalidates its preview but keeps every task tracked.

`create_download({ request: { url, profile } })` queues a task and returns its status with a random opaque ID. `watch_downloads({ onEvent })` returns the queue (`{ limit, tasks }`, oldest first) and subscribes a Tauri `Channel` bound to the calling window, replacing any previous subscription; the snapshot and the subscription are taken under the same lock, so no change is lost in between. Rust sends every phase change and terminal state and throttles byte progress to about four updates per second. No global event permission is granted. The UI subscribes only when **Downloads** opens or a download starts, which also rebuilds the list after a window reload. `list_downloads()` returns the same snapshot without subscribing; the UI uses it only as a five-second fallback while a task is unfinished. `get_download_status({ downloadId })` queries one task. `cancel_download({ downloadId })` is idempotent: an unfinished task becomes `cancelled` at once (a queued one never starts; a running one keeps its slot until its process tree has exited), and a terminal or publishing task is returned unchanged. `retry_download({ downloadId })` accepts only failed or cancelled tasks and returns a new task. Rust accepts at most 20 unfinished tasks (`busy` beyond that) and keeps the 50 most recent finished ones; the queue lives in memory and is lost when the app closes. No paths, selectors, cookies, codecs or flags are accepted from the renderer.

yt-dlp writes partials and FFmpeg outputs to an exclusively created staging directory inside the chosen folder. Rust publishes only after successful process exit and a nonempty regular file with the expected extension exists. Names use the backend's portable title/ID policy and collision suffixes. Same-volume hard links publish without overwriting or duplicating large files; unsupported filesystems use exclusive handle-based copying. Errors are bounded static messages. Closing the app or cancelling stops unfinished work; the process guard terminates yt-dlp and its FFmpeg descendants (a Windows job object, a Unix process group). Cancellation removes only the staging directory and its partial files, never an existing file in the destination. Partial downloads are not resumed. Once publication has started the task can no longer be cancelled: it either completes or fails, so a cancelled task never leaves a published file. Cleanup is best-effort, so a crash or disconnected drive can leave a hidden `.media-downloader-*` staging directory, never a reported completed download.

Live/upcoming/still-processing broadcasts and known DRM media have disabled choices with guidance; completed `was_live` recordings can be planned. No formats, unknown stream kinds, audio-only/video-only sources, invalid IDs and unsupported processing codecs produce deterministic failures or direct-source choices. The raw source table remains available for inspection.

Default tests use fixtures without network/media tools. The full preview contract is shared in `src-tauri/tests/fixtures/media-preview.json` and compared against Rust's planner. With yt-dlp installed, this optional **offline simulation** check exercises its real selector parser and progressive fallback without downloading or converting media:

```bash
cargo test --manifest-path src-tauri/Cargo.toml --locked installed_yt_dlp_accepts_generated_selectors_and_progressive_fallback_without_downloading -- --ignored --nocapture
```

Selector and processing semantics follow [yt-dlp format selection](https://github.com/yt-dlp/yt-dlp#format-selection) and [post-processing options](https://github.com/yt-dlp/yt-dlp#post-processing-options). Playlists remain out of scope; the executor described in **Download queue** runs these plans.

### JavaScript runtimes and EJS on Windows

Use a current yt-dlp release: passing the dependency version check does not guarantee site compatibility. The runtime policy was checked against installed **yt-dlp 2026.08.19**, its `--help`, [runtime implementation](https://github.com/yt-dlp/yt-dlp/blob/2026.08.19/yt_dlp/utils/_jsruntime.py), and the official [EJS installation guide](https://github.com/yt-dlp/yt-dlp/wiki/EJS). YouTube needs both a supported JavaScript runtime and matching EJS challenge solver scripts.

Install **stable Deno ≥ 2.3.0** (recommended) **or Node ≥ 22.0.0**. Only one is needed; a Deno-only desktop installation requires neither Node, npm nor pnpm. Node 24 and pnpm remain frontend **development/build** prerequisites, not requirements of the compiled desktop app. Other metadata extractors that do not use JavaScript remain usable without either runtime. QuickJS and Bun are not selected by this app; install Deno or Node for the supported configuration.

On Windows, use the native `deno.exe` from [Deno's installation guide](https://docs.deno.com/runtime/getting_started/installation/) or `node.exe` from [Node's download page](https://nodejs.org/en/download/). You can install Deno with `winget install --id DenoLand.Deno -e`. Add its directory to the user `PATH`, reopen the terminal, and restart the app. Check `deno --version` or `node --version`, then open **Settings → Media dependencies** to inspect versions. The runtime rows are alternatives; an unavailable alternative does not block analysis.

For a location outside PATH, configure an **absolute executable file path** before starting the app, for example:

```powershell
$env:MEDIA_DOWNLOADER_DENO_PATH = 'C:\Media Tools\deno.exe'
pnpm tauri dev # development only; a compiled app can be started directly instead
```

`MEDIA_DOWNLOADER_NODE_PATH` works the same way for `node.exe`. These are process environment variables; a compiled app must inherit them from its launcher or Windows user environment. Values must not contain surrounding quote characters or point to a directory, relative path, `.bat`/`.cmd` wrapper, or another script. A malformed or unusable explicit override is reported without falling back silently; remove it or correct it and restart. Stable numeric versions are supported; old/prerelease/malformed runtime versions are unavailable. An unsupported automatically discovered Deno can fall back to a supported Node.

Rust resolves runtimes only from configured paths or absolute PATH directories, and probes both with fixed `--version` arguments in parallel (5 seconds and 16 KiB per stream). It prefers supported Deno, otherwise supported Node. Before enabling the selected runtime with one `--js-runtimes deno:ABSOLUTE_PATH` or `node:ABSOLUTE_PATH` argument, it passes `--no-js-runtimes` to disable yt-dlp's default/implicit runtime discovery. This avoids yt-dlp's Windows current-directory/runtime-wrapper lookup. No runtime is forced when none is usable; non-JS metadata can still succeed. Detection happens on each analysis, within its 30-second deadline.

EJS is **separate** from Deno/Node. Current official yt-dlp executables include EJS. Python installations should install/update `yt-dlp[default]`; third-party packages must provide the matching `yt-dlp-ejs` version. Update EJS together with yt-dlp. This app always passes **`--no-remote-components`** and ignores user yt-dlp configuration: `ejs:github`/`ejs:npm` downloads are never enabled. Install the components yourself rather than enabling remote downloads through this app.

Errors distinguish `missing_yt_dlp`, `runtime_required`, `runtime_unsupported`, `runtime_invalid_configuration` and `ejs_required`. Known missing/outdated EJS and missing-runtime warnings are checked even if yt-dlp exits successfully, so incomplete challenge-dependent results are not silently presented as success. Other challenge failures use `extraction_failed`; the app does not claim every failure means EJS is missing. Runtime probes and extraction never expose raw stderr, executable paths, signed URLs or secrets in error messages. EJS availability is diagnosed during extraction, not inferred from the version-only Settings check.

Future packaging must explicitly bundle a supported runtime and compatible yt-dlp/EJS together, review their licenses, and update/test them as a set. The existing executable resolver and process-runner interfaces can supply verified sidecar paths later; no packaging, binary installation or component auto-update is implemented here.

### Run locally

```bash
git clone https://github.com/Sylapho/media-downloader.git
cd media-downloader
pnpm install --frozen-lockfile
pnpm tauri dev
```

The first Rust build may take a while.

### Frontend checks and builds

```bash
pnpm format:check
pnpm lint
pnpm check
pnpm test
pnpm build
```

`pnpm format` applies Prettier formatting, including Svelte components. `pnpm lint` runs ESLint for JavaScript, TypeScript and Svelte with zero warnings allowed. `pnpm check` synchronizes SvelteKit and checks Svelte and TypeScript with strict mode enabled. `pnpm test` runs Vitest once; `pnpm test:watch` and `pnpm check:watch` are available while developing.

The frontend tests render the desktop shell, media preview and dependency view in jsdom and mock only the Tauri IPC boundary. They check navigation, focus transfer, URL persistence/validation, metadata and format rendering, nullable fields, broken thumbnails, loading, error guidance, retries, concurrent-submit prevention and stale-result/error suppression. Metadata tests use the same normalized JSON fixture as Rust. They do not require yt-dlp, network access or a running desktop application.

### Desktop shell and browser checks

The shell uses Svelte 5/TypeScript and Tailwind CSS 4 through its Vite plugin. Semantic color/radius tokens live in `src/app.css`; the initial theme stays dark regardless of the OS preference and can be extended for light mode later. Only the native Button and Input patterns from [shadcn-svelte](https://shadcn-svelte.com/) are adopted, in `src/lib/components/ui`, with `clsx` and `tailwind-merge`. No component suite, icon library, animation package or remote font is loaded. Their source license is included beside the components.

The generated demo logos and favicon are removed. `static/favicon.svg` is the source for the shell mark and the native application icons, generated with Tauri's built-in icon command.

**New media**, **Downloads** and **Settings** are local views. The URL and current preview are preserved when switching views. Analysis runs only on form submission, through the typed `get_media_info` command; validation and request state live outside the visual components in `media-preview.svelte.ts`. Basic URL validation happens locally and Rust remains authoritative for supported/public URLs. Errors are translated from known codes into guidance; raw IPC/process messages are never rendered.

Only one extraction can be active. The input and navigation remain usable while it loads. Editing the URL immediately clears the old preview and invalidates the active request, even if the user later returns to the same URL. Its late success/error is ignored; after the current check finishes (Rust enforces a 30-second maximum), submit the new URL. Repeated clicks/Enter cannot launch concurrent extractions. There is no automatic analysis on typing or polling.

Unknown fields remain explicit (untitled media, unknown uploader/duration/streams, unavailable thumbnail or no format information). A failed or unapproved thumbnail falls back without losing metadata. Only credential-free HTTPS thumbnails from the exact origins in [security-policy.json](security-policy.json) are loaded, with no referrer: currently YouTube's `i.ytimg.com` and Vimeo's `i.vimeocdn.com`. Other public media sites remain usable with a thumbnail fallback. Metadata stays escaped text and images never become links or privileged navigation. Format labels distinguish audio-only, video-only, combined and unknown streams and show the source container/codecs. Exact and estimated file sizes are distinguished. The table describes what the source provides; the file actually produced is chosen in **Output choices**.

The interface is available in English and French. **Settings → Language** switches it immediately; the choice is stored locally in the WebView (`localStorage`, key `media-downloader.locale`) and defaults to French when the system language is French, English otherwise. Strings live in `src/lib/i18n/en.ts` and `src/lib/i18n/fr.ts`; the French dictionary is typed against the English keys, so `pnpm check` reports any missing translation. Fixed Rust messages stay in English in Rust and are translated by error code in the frontend, falling back to the original message for unknown codes.

Opening Settings runs one destination check and one local dependency check for yt-dlp, FFmpeg, ffprobe, Deno and Node; rechecks are manual. Their IPC/state controllers live outside the visual components. There are no app polling loops, timers or idle animations.

### Download destination

In Settings, **Choose folder** opens the native single-folder dialog. Cancellation keeps the previous choice. The default is the OS user's Downloads folder (including OS redirection); folders are never created automatically at the destination. **Use Downloads** clears the saved choice. A validated selection is saved as a versioned `destination.json` in Tauri's application configuration directory (`%APPDATA%/com.arthur.media-downloader` on Windows), using a temporary file and atomic replacement. Corrupt/unreadable preferences fail with guidance and can be reset or replaced by a new selection. A saved folder that disappears stays selected but unavailable until restored or explicitly changed; there is no silent fallback. Selection does not start a download or leave output placeholders.

Rust resolves the existing absolute directory, performs a real exclusive one-byte write probe (closed and removed immediately), and checks space available to the current user with `fs4`. Permission, disconnected-drive, no-space and space-query failures block preparation. Below 64 MiB a warning is shown; a metadata size estimate is never treated as a reliable fit calculation. The download executor revalidates the destination immediately before publishing, and a write error fails the task without publishing a partial file, since available space and permissions can change.

`destinations::validate_destination` and `ValidatedDestination::reserve_output` centralize backend preparation. Names use a sanitized title plus media ID and an ASCII alphanumeric extension. Windows device names, invalid characters, controls, trailing dots/spaces, empty names, separators and traversal are handled. Unicode is preserved without splitting characters; names are bounded in both UTF-8 bytes and UTF-16 units. File creation uses `create_new`, with ` (1)`, ` (2)`, etc. on collisions (up to 10,000 candidates), so existing files, directories, links and simultaneous requests cannot silently overwrite each other. The download executor publishes through same-volume hard links named by `output_name`, never replacing an existing entry. On filesystems without hard links it falls back to `reserve_output`, writes through the reserved handle and removes only the file it created if the copy fails. Untrusted titles are never passed as yt-dlp output templates. Neither API is exposed through IPC or called merely by choosing a folder.

Offline Rust tests cover missing/invalid destinations, injected permission/space failures, preference restart/reset/failure, Unicode/space paths, very long and malicious titles, reserved names, hard links, case collisions on Windows and concurrent reservations. The registered destination commands are also exercised through Tauri IPC with an isolated app-config directory: a new app restores the preference, web-provided paths cannot change it, concurrent mutations are rejected, and missing/corrupt preferences return typed errors. Svelte/browser tests cover native-selection IPC, cancellation, unavailable-folder recovery, escaped path display, busy controls and idle behavior. For a native smoke check, open Settings, choose a temporary folder containing spaces and Unicode, cancel a second dialog, restart the app to verify persistence, then remove that temporary folder and check again; finally use Downloads. See [SECURITY.md](SECURITY.md) for the local-filesystem trust boundary.

To run the browser checks against a fresh production build:

```bash
pnpm exec playwright install chromium --only-shell
pnpm test:ui
```

Playwright is a development-only dependency. The tests cover six viewport sizes (800×600, 640×480, 1024×768, 480×640, 320×640 and 400×300), all three views, populated metadata/formats, long version strings, Enter submission, loading/editing, stale results, setup errors, keyboard navigation, the skip link, visible focus, a consistent dark theme and idle network/IPC behavior. The smaller layouts and populated previews scroll vertically when needed; controls and content must not overflow horizontally. `test:ui` also runs Rust's `production_security_assets` test with `custom-protocol`, checking generated app permissions and exporting Tauri's actual production assets/CSP into ignored test artifacts. A dedicated test server serves those headers/assets on `127.0.0.1:4173`; browser tests mock the Tauri IPC boundary and intercept fixture thumbnails. Security checks cover inline/remote scripts, eval, frames, network/image escapes, thumbnail redirects and malicious metadata under that production CSP. Workspace and populated-preview screenshots are saved under ignored `test-results/`; failed checks retain screenshots and traces there.

### Rust checks

```bash
cd src-tauri
cargo fmt --all -- --check
cargo check --locked
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Run `cargo fmt --all` in `src-tauri` to apply Rust formatting. Rust tests cover version parsing, configured/PATH resolution, structured errors, registered Tauri IPC commands and the mockable runner. Security tests cover local protocols/names, private numeric and DNS addresses, mixed DNS answers, DNS failures/timeouts, thumbnail origins, navigation restrictions and fixed help topics. Runtime tests cover no runtime, Deno-only, Node-only, both, old/malformed versions, fallback, invalid overrides, and sanitized runtime/EJS warnings on successful and failed extractions. Metadata fixtures cover audio-only, video-only, combined, direct and unknown formats, malformed responses and unsupported playlists. A small native fixture is compiled with the installed Rust compiler to exercise paths containing spaces, literal URL arguments, large JSON, broken/missing executables, failed exits, output limits, timeouts and cancellation. The default suite needs no network or installed media tools.

On Windows MSVC, `build.rs` embeds the Common Controls v6 manifest in the application and test targets so the Tauri IPC test harness loads correctly. This preserves Tauri's default manifest dependency and avoids [the known manifest-less test loading failure](https://github.com/tauri-apps/tauri/issues/13419).

If FFmpeg and ffprobe are already installed locally, run the optional real-tool smoke test from `src-tauri`:

```bash
cargo test --locked locally_installed_ffmpeg_and_ffprobe_are_detected -- --ignored --nocapture
```

For an optional real yt-dlp integration check, choose a public single-media URL you are authorized to access. With yt-dlp and its runtime installed, run from the repository root in PowerShell:

```powershell
$env:MEDIA_DOWNLOADER_YT_DLP_PATH = 'C:\Media Tools\yt-dlp.exe' # optional when on PATH
$env:MEDIA_DOWNLOADER_TEST_URL = 'https://www.youtube.com/watch?v=jNQXAC9IVRw'
cargo test --manifest-path src-tauri/Cargo.toml --locked authorized_public_url_integration -- --ignored --nocapture
```

On Unix, export the same environment variables with your local executable path. This check asserts a nonempty media ID and format list and prints a metadata summary. It performs no media download. Both real-tool checks are ignored by the default test suite and CI; fixture tests remain independent of network access and media-site availability.

With the same authorized URL configured, the optional `authorized_public_url_ipc_integration` test exercises the actual registered `get_media_info` command through Tauri's IPC test harness and checks the serialized preview contract:

```bash
cargo test --manifest-path src-tauri/Cargo.toml --locked authorized_public_url_ipc_integration -- --ignored --nocapture
```

This real-tool check is also ignored in the default suite and CI and downloads no media.

The real offline download tests use the committed one-second synthetic DASH fixture,
an ephemeral loopback HTTP server, installed yt-dlp/FFmpeg/ffprobe, and ffprobe checks
of merged MKV, source AAC, MP3 and WAV streams. The server also injects interrupted,
slow and corrupt segments and malformed or missing manifests, to check failures,
cancellation mid-transfer, name collisions and cleanup (see [docs/TESTING.md](docs/TESTING.md)):

```bash
cargo test --manifest-path src-tauri/Cargo.toml --locked --features custom-protocol real_offline_ -- --ignored
```

These tests are opt-in locally and explicitly run in CI after installing pinned,
SHA-256-verified media tools with `tests/install-media-test-tools.ps1`. Fixture
requests stay on loopback; production commands continue to reject private URLs.
The ordinary Rust suite needs no media tools and covers streaming process faults,
missing/empty/wrong outputs, collisions, bounded errors, descendant termination,
typed IPC, stable IDs and exclusive task ownership.

To test a real public **source-audio download**, independently of the metadata-only
checks, set an explicitly authorized URL:

```powershell
$env:MEDIA_DOWNLOADER_DOWNLOAD_TEST_URL = 'https://storage.googleapis.com/shaka-demo-assets/sintel/dash.mpd'
cargo test --manifest-path src-tauri/Cargo.toml --locked --features custom-protocol authorized_public_download_ipc_integration -- --ignored --nocapture
```

The example is the open Blender film Sintel in [Shaka's downloadable demo assets](https://github.com/shaka-project/shaka-player/blob/main/demo/common/assets.js).
This test exercises preview, creation and status through the registered Tauri IPC
commands. It stores the completed file and a status record under an isolated
`test-results/public-download-*/Téléchargements 日本語 avec espaces` folder;
it does not change the user's actual saved destination. It is never run in CI.

### Desktop build and smoke check

From the repository root:

```bash
pnpm tauri build --debug --no-bundle -- --locked
pnpm tauri dev
```

The first command compiles the frontend and desktop executable without generating installers. In the development window, paste an authorized public URL and press Enter or click **Preview media**. Check its title/uploader/duration/thumbnail and source format labels. During a request, edit the URL and verify that the previous response is ignored, then analyze the new URL after the request ends. Check a malformed URL and retry after any error. Switch to Downloads, then Settings and verify the five tool statuses, the Deno/Node alternative guidance and **Check again**. Navigate with Tab/Shift+Tab and Enter, verify focus and the skip link, and resize the window: the layout should reflow without horizontal clipping. Choose an output and click Download selected output only for media you are authorized to download. Check the current task in Downloads and the completed path or failure guidance. Close the application and stop the development command when finished.

### Continuous integration

Before merging, follow the checklist, manual desktop check and idle memory/CPU measurement in [docs/TESTING.md](docs/TESTING.md).

[`.github/workflows/ci.yml`](.github/workflows/ci.yml) runs on pull requests and pushes to `main`. It installs dependencies from `pnpm-lock.yaml`, checks frontend formatting, lint and types, runs Vitest, builds the frontend, installs Chromium's headless shell and runs the layout tests, checks Rust formatting, runs Cargo check, Clippy and tests with `Cargo.lock`, runs the offline real-tool download, failure and cancellation tests, and compiles the desktop application without installers.

The workflow targets `windows-latest`, which supplies Visual Studio/MSVC and the Windows SDK. It uses Node 24, the pinned pnpm version and stable Rust with rustfmt/Clippy. Tests do not open a WebView; interactive local development requires WebView2. Linux and macOS runners are not configured by this ticket and would need their Tauri native prerequisites.

Keep `pnpm-lock.yaml` and `src-tauri/Cargo.lock` under version control. Generated frontend output (`.svelte-kit`, `build`, `package`, `coverage`), browser test artifacts (`test-results`, `playwright-report`), dependencies, Cargo `target` and Tauri generated schemas are ignored. Update lockfiles intentionally when changing dependencies; CI uses frozen/locked installations.

## Architecture direction

```text
Svelte 5 / TypeScript
        |
        | Tauri commands and events
        v
    Tauri 2 / Rust
        |
        +-- Media extraction / download services
        |       +-- yt-dlp (external process)
        |       +-- FFmpeg (external process)
        |
        +-- Settings and download state
```

The frontend has no generic shell-execution API. Rust validates input and invokes external tools with explicit arguments, bounded lifetimes, and structured errors. Twelve typed local main-window commands cover metadata, dependency checks, fixed setup guides, native destination selection and a download queue API (create, watch, list, status, cancel, retry). A restrictive production CSP and native navigation/new-window handlers protect the WebView. The opener's JavaScript handler/default permissions are disabled; setup guides use a Rust enum mapped to fixed HTTPS pages. See [SECURITY.md](SECURITY.md) before adding IPC privileges.

## Contributing

Contributions and bug reports are welcome through [GitHub Issues](https://github.com/Sylapho/media-downloader/issues). For now, keep changes scoped to a single issue and explain how you validated them.

## License

Media Downloader is released under the [MIT License](LICENSE). yt-dlp, FFmpeg, Deno, Node and any future bundled component keep their own licenses, which must be reviewed before they are redistributed with the app.

## Inspiration

Inspired by [Logidownload by La Digitale](https://codeberg.org/ladigitale/logidownload). Media Downloader is an independent project and is not affiliated with La Digitale.
