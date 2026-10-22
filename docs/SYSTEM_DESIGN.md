# NovaStream Pro — system design

## 1. Goals
Single native .exe GUI, no Python, installable with a standard wizard, resilient to YouTube changes.

## 2. Architecture
```
┌────────────── NovaStreamPro.exe (Rust, egui/eframe) ──────────────┐
│ app.rs      UI state machine, pages, animation, history           │
│ widgets.rs  animated custom widgets (toggle, segmented, buttons)  │
│ theme.rs    Colors (eased each frame) -> egui Visuals             │
│ settings.rs JSON settings/history in %APPDATA%\NovaStreamPro      │
│ i18n.rs     EN/FR strings                                         │
│ engine.rs   job runner (thread) <-> UI via mpsc channel           │
└──────────────┬────────────────────────────────────────────────────┘
               │ argv array (no shell)             stdout/stderr lines
               ▼
   bin\yt-dlp.exe  +  bin\ffmpeg.exe  +  bin\deno.exe   (installed next to the app)
```
Why wrap yt-dlp instead of re-implementing YouTube extraction in Rust? YouTube's player, signature
and token logic change every few weeks. yt-dlp has hundreds of maintainers tracking this; a from-scratch
extractor would break constantly. The Rust app owns UX, safety, orchestration and packaging.

## 3. Data flow of one download
1. UI validates the URL (`sanitize_url`: http/https only, no leading `-`, no shell metacharacters).
2. `engine::start` spawns a worker thread that walks the **attempt ladder** (below).
3. Each attempt runs yt-dlp with `--progress-template`/`--print`, parsed line by line into `Msg`
   values (progress, file finished, log) sent to the UI, which repaints.
4. `Cancel` kills the whole process tree (`taskkill /T /F`).
5. Finished files are appended to the Library.

## 4. The "Sign in to confirm you're not a bot" problem
YouTube flags requests it considers automated (older yt-dlp, datacenter/VPN/shared IPs, missing
proof-of-origin token, outdated client). Mitigations built in, in order:
1. **Auto-update yt-dlp** on launch (`yt-dlp -U`); installed per-user so no admin rights are needed.
2. **Bundled Deno** passed via `--js-runtimes`, needed by current yt-dlp to solve YouTube's player challenges.
3. **Attempt ladder**: default clients -> `default,tv` -> `web_embedded,mweb` -> `android_vr`.
4. **Opt-in last resort**: `--cookies-from-browser <browser>` or a `cookies.txt` (Settings -> Advanced).
   Never used unless the user enables it.

Not guaranteed: if YouTube blocks your IP, only a signed-in session (step 4) or a different network helps.
A PO-token provider plugin (bgutil) can be added later as step 3b.

## 5. Security
- argv array only; `--` before the URL stops option injection; no shell.
- TLS verification stays on (yt-dlp default).
- Child processes hidden with `CREATE_NO_WINDOW`.
- Release build: LTO, stripped, `panic = "abort"`.

## 6. Packaging / CI
GitHub Actions (windows-latest): `cargo build --release` -> fetch yt-dlp, ffmpeg (LGPL build), deno ->
Inno Setup compiles `installer/setup.iss` (language picker FR/EN -> terms in chosen language -> install).
