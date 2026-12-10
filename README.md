# NovaStream Pro 2.0

A fast, native Windows downloader for videos, audio (MP3) and whole playlists — rewritten in Rust.
English / French UI, dark & light themes, four colour palettes, installer with language choice and terms.

## Download
Push a tag (`git tag v2.0.0 && git push --tags`) or run the **Build Windows installer** workflow in the
Actions tab. The finished `NovaStreamPro-Setup-2.0.0.exe` appears as a workflow artifact / release asset.

## Build locally (Windows)
```powershell
cargo build --release
# put yt-dlp.exe, ffmpeg.exe, deno.exe in installer\bin, French.isl in installer\, then:
& "$env:ProgramFiles(x86)\Inno Setup 6\ISCC.exe" installer\setup.iss
```

## Updates and downloads
- Checks GitHub Releases for the latest stable Windows installer from inside Settings.
- Downloads updates with retry and resume support, then launches the standard installer.
- Video format selection requires an actual audio stream; it will not silently fall back to a video-only format.
- Network downloads use longer retry windows, resumable fragments, and conservative fragment concurrency for unstable connections.

## Features
- Video (best … 240p, mp4) or MP3 (96/128/192/320 kbps), subtitles EN/FR (.srt)
- Entire playlists, numbered, in their own folder; unavailable items are skipped
- Cancel, live speed / ETA / item counter, animated wave, download history (Library)
- Themes and palettes recolour the whole app with a smooth transition; larger type; animated controls
- Self-updating download engine; automatic route fallback; optional browser-session fallback
- No telemetry, no accounts. Settings in `%APPDATA%\NovaStreamPro`

## About the YouTube "confirm you're not a bot" error
See `docs/SYSTEM_DESIGN.md`, section 4. Short version: NovaStream tries several anonymous routes first,
keeps yt-dlp current, bundles a JavaScript runtime, and only uses cookies if *you* enable them in
Settings → Advanced. No tool can guarantee anonymous access, because YouTube changes its checks often.

Use only for content you have the right to download. MIT licensed.
