//! Download engine: drives a bundled yt-dlp (+ffmpeg, deno) as a child process.
//! No shell is ever involved: arguments are passed as an argv array.

use crate::settings::Browser;
use eframe::egui;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct JobParams {
    pub url: String,
    pub out_dir: String,
    pub audio: bool,
    pub quality: String,
    pub mp3_kbps: u32,
    pub subs: Vec<&'static str>,
    pub playlist: bool,
    pub embed_meta: bool,
    pub browser: Browser,
    pub cookies_file: String,
}

#[derive(Clone, Debug)]
pub struct Progress {
    pub pct: f32,
    pub speed: String,
    pub speed_mb: f32,
    pub eta: String,
    pub idx: Option<(u32, u32)>,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Ok,
    Bot,
    EngineMissing,
    Failed,
    Cancelled,
}

pub enum Msg {
    Log(String),
    Retry,
    Progress(Progress),
    Finalizing,
    File(String),
    Finished(Outcome),
    Engine(String),
    UpdateDone,
    AppUpdateAvailable(String, String),
    AppUpdateCurrent(String),
    AppUpdateError(String),
    AppInstallerReady(String),
}

pub struct Handle {
    pub cancel: Arc<AtomicBool>,
    pid: Arc<AtomicU32>,
}

impl Handle {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
        let pid = self.pid.load(Ordering::SeqCst);
        if pid != 0 {
            kill_tree(pid);
        }
    }
}

// ── helpers ──────────────────────────────────────────────────────────────────
pub fn sanitize_url(raw: &str) -> Option<String> {
    let url = raw.trim();
    if url.is_empty() || url.starts_with('-') {
        return None;
    }
    // '&' is legal in URLs (playlist links need it) and harmless: no shell is ever used.
    if url.chars().any(|c| matches!(c, ';' | '|' | '`' | '$' | '<' | '>' | '\'' | '"' | '\\')) {
        return None;
    }
    let lower = url.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() || host.contains(char::is_whitespace) {
        return None;
    }
    Some(url.to_string())
}

pub fn looks_like_playlist(url: &str) -> bool {
    url.contains("/playlist?") || (url.contains("list=") && !url.contains("v=") && !url.contains("youtu.be/"))
}

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn tool(name: &str) -> Option<PathBuf> {
    let file = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    let d = exe_dir();
    [d.join("bin").join(&file), d.join(&file)].into_iter().find(|p| p.exists())
}

fn command(p: &Path) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(p);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

fn kill_tree(pid: u32) {
    #[cfg(windows)]
    {
        let _ = command(Path::new("taskkill")).args(["/PID", &pid.to_string(), "/T", "/F"]).output();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("kill").arg(pid.to_string()).output();
    }
}

fn send(tx: &Sender<Msg>, ctx: &egui::Context, m: Msg) {
    let _ = tx.send(m);
    ctx.request_repaint();
}

fn parse_speed_mb(s: &str) -> f32 {
    let num: String = s.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let n: f32 = num.parse().unwrap_or(0.0);
    if s.contains("GiB") {
        n * 1024.0
    } else if s.contains("MiB") {
        n
    } else if s.contains("KiB") {
        n / 1024.0
    } else {
        0.0
    }
}

fn clean(s: &str) -> String {
    let t = s.trim();
    if t.is_empty() || t == "NA" || t.starts_with("Unknown") { "—".into() } else { t.into() }
}

/// Number of `|`-separated fields in the progress template after the `NSP|` prefix:
/// status, percent, speed, eta, playlist_index, n_entries, title.
const NSP_FIELDS: usize = 7;

enum Parsed {
    Finished,
    Progress(Progress),
}

fn parse_progress_line(rest: &str) -> Option<Parsed> {
    // splitn keeps any '|' inside the title in the last field
    let f: Vec<&str> = rest.splitn(NSP_FIELDS, '|').collect();
    if f.len() != NSP_FIELDS {
        return None;
    }
    if f[0] == "finished" {
        return Some(Parsed::Finished);
    }
    let pct = f[1].trim().trim_end_matches('%').parse::<f32>().unwrap_or(0.0) / 100.0;
    let idx = match (f[4].trim().parse::<u32>(), f[5].trim().parse::<u32>()) {
        (Ok(i), Ok(n)) => Some((i, n)),
        _ => None,
    };
    Some(Parsed::Progress(Progress {
        pct: pct.clamp(0.0, 1.0),
        speed: clean(f[2]),
        speed_mb: parse_speed_mb(f[2].trim()),
        eta: clean(f[3]),
        idx,
        title: f[6].trim().to_string(),
    }))
}

// ── attempts ladder (no sign-in required unless the user opted in) ───────────
fn attempts(p: &JobParams) -> Vec<Vec<String>> {
    let ea = |v: &str| vec!["--extractor-args".to_string(), format!("youtube:player_client={v}")];
    let mut v = vec![vec![], ea("default,tv"), ea("web_embedded,mweb"), ea("android_vr")];
    // last resort — only if the user explicitly configured cookies in Settings
    let mut last = vec![];
    if !p.cookies_file.trim().is_empty() {
        last.push("--cookies".to_string());
        last.push(p.cookies_file.trim().to_string());
    } else if let Some(b) = p.browser.arg() {
        last.push("--cookies-from-browser".to_string());
        last.push(b.to_string());
    }
    if !last.is_empty() {
        v.push(last);
    }
    v
}

fn base_args(p: &JobParams, ytdlp_dir_has_deno: Option<PathBuf>) -> Vec<String> {
    let s = |x: &str| x.to_string();
    let mut a: Vec<String> = vec![
        s("--ignore-config"), s("--newline"), s("--no-colors"), s("--progress"),
        s("--windows-filenames"), s("--trim-filenames"), s("180"),
        s("--continue"), s("--no-overwrites"),
        s("--socket-timeout"), s("30"), s("--buffer-size"), s("64K"),
        s("--retries"), s("20"), s("--fragment-retries"), s("20"),
        s("--extractor-retries"), s("5"), s("--file-access-retries"), s("10"),
        s("--retry-sleep"), s("http:exp=1:20"),
        s("--retry-sleep"), s("fragment:exp=1:20"),
        s("--retry-sleep"), s("extractor:exp=1:10"),
        s("--concurrent-fragments"), s("2"),
        s("--progress-template"),
        s("download:NSP|%(progress.status)s|%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s|%(info.playlist_index)s|%(info.n_entries)s|%(info.title)s"),
        s("--print"), s("after_move:NSDONE|%(filepath)s"),
    ];
    if let Some(ff) = tool("ffmpeg") {
        a.push(s("--ffmpeg-location"));
        a.push(ff.to_string_lossy().into_owned());
    }
    if let Some(d) = ytdlp_dir_has_deno {
        a.push(s("--js-runtimes"));
        a.push(format!("deno:{}", d.to_string_lossy()));
    }
    let out = PathBuf::from(&p.out_dir);
    let tmpl = if p.playlist {
        a.push(s("--yes-playlist"));
        a.push(s("--ignore-errors"));
        out.join("%(playlist_title)s").join("%(playlist_index)03d - %(title)s.%(ext)s")
    } else {
        a.push(s("--no-playlist"));
        out.join("%(title)s.%(ext)s")
    };
    a.push(s("-o"));
    a.push(tmpl.to_string_lossy().into_owned());

    if !p.subs.is_empty() {
        a.extend([s("--write-subs"), s("--sub-langs"), p.subs.join(","), s("--convert-subs"), s("srt")]);
    }
    if p.audio {
        a.extend([
            s("-f"), s("bestaudio/best"), s("-x"), s("--audio-format"), s("mp3"),
            s("--audio-quality"), format!("{}K", p.mp3_kbps),
        ]);
        if p.embed_meta {
            a.extend([s("--embed-metadata"), s("--embed-thumbnail"), s("--convert-thumbnails"), s("jpg")]);
        }
    } else {
        let q = p.quality.trim_end_matches('p');
        let fmt = if q == "best" || q.is_empty() {
            "bestvideo[height>0][ext=mp4]+bestaudio[acodec!=none][ext=m4a]/bestvideo[height>0]+bestaudio[acodec!=none]/best[height>0][acodec!=none]".to_string()
        } else {
            format!("bestvideo[height<={q}][ext=mp4]+bestaudio[acodec!=none][ext=m4a]/bestvideo[height<={q}]+bestaudio[acodec!=none]/best[height<={q}][height>0][acodec!=none]")
        };
        a.extend([s("-f"), fmt, s("--merge-output-format"), s("mp4")]);
        if p.embed_meta {
            a.push(s("--embed-metadata"));
        }
    }
    a
}

enum Attempt {
    Ok,
    Bot,
    Fail,
    Cancelled,
}

fn run_attempt(
    exe: &Path,
    args: &[String],
    url: &str,
    handle: &Handle,
    files: &mut u32,
    tx: &Sender<Msg>,
    ctx: &egui::Context,
) -> Attempt {
    let mut cmd = command(exe);
    cmd.args(args).arg("--").arg(url).stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            send(tx, ctx, Msg::Log(format!("spawn error: {e}")));
            return Attempt::Fail;
        }
    };
    handle.pid.store(child.id(), Ordering::SeqCst);
    if handle.cancel.load(Ordering::SeqCst) {
        kill_tree(child.id());
    }
    let bot = Arc::new(AtomicBool::new(false));
    let last_err = Arc::new(Mutex::new(String::new()));

    let stderr = child.stderr.take().unwrap();
    let (tx2, ctx2, bot2, le2) = (tx.clone(), ctx.clone(), bot.clone(), last_err.clone());
    let err_thread = std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            let l = line.to_lowercase();
            if l.contains("not a bot") || l.contains("sign in to confirm") || l.contains("no video formats found") {
                bot2.store(true, Ordering::SeqCst);
            }
            *le2.lock().unwrap() = line.clone();
            send(&tx2, &ctx2, Msg::Log(line));
        }
    });

    let stdout = child.stdout.take().unwrap();
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        if let Some(rest) = line.strip_prefix("NSP|") {
            match parse_progress_line(rest) {
                Some(Parsed::Finished) => send(tx, ctx, Msg::Finalizing),
                Some(Parsed::Progress(p)) => send(tx, ctx, Msg::Progress(p)),
                None => {}
            }
        } else if let Some(path) = line.strip_prefix("NSDONE|") {
            *files += 1;
            send(tx, ctx, Msg::File(path.trim().to_string()));
        } else if !line.trim().is_empty() {
            send(tx, ctx, Msg::Log(line));
        }
    }
    let status = child.wait();
    let _ = err_thread.join();
    handle.pid.store(0, Ordering::SeqCst);

    if handle.cancel.load(Ordering::SeqCst) {
        Attempt::Cancelled
    } else if status.map(|s| s.success()).unwrap_or(false) {
        Attempt::Ok
    } else if bot.load(Ordering::SeqCst) && *files == 0 {
        Attempt::Bot
    } else {
        Attempt::Fail
    }
}

pub fn start(params: JobParams, tx: Sender<Msg>, ctx: egui::Context) -> Handle {
    let handle = Handle { cancel: Arc::new(AtomicBool::new(false)), pid: Arc::new(AtomicU32::new(0)) };
    let h2 = Handle { cancel: handle.cancel.clone(), pid: handle.pid.clone() };
    std::thread::spawn(move || {
        let Some(exe) = tool("yt-dlp") else {
            send(&tx, &ctx, Msg::Finished(Outcome::EngineMissing));
            return;
        };
        let deno_dir = tool("deno");
        let mut files = 0u32;
        let ladder = attempts(&params);
        let mut outcome = Outcome::Failed;
        for (i, extra) in ladder.iter().enumerate() {
            if h2.cancel.load(Ordering::SeqCst) {
                outcome = Outcome::Cancelled;
                break;
            }
            if i > 0 {
                send(&tx, &ctx, Msg::Retry);
            }
            let mut args = base_args(&params, deno_dir.clone());
            args.extend(extra.iter().cloned());
            match run_attempt(&exe, &args, &params.url, &h2, &mut files, &tx, &ctx) {
                Attempt::Ok => {
                    outcome = Outcome::Ok;
                    break;
                }
                Attempt::Cancelled => {
                    outcome = Outcome::Cancelled;
                    break;
                }
                Attempt::Bot => {
                    outcome = Outcome::Bot;
                    continue;
                }
                Attempt::Fail => {
                    // a playlist with some unavailable items still counts as success if we got files
                    outcome = if files > 0 && params.playlist { Outcome::Ok } else { Outcome::Failed };
                    break;
                }
            }
        }
        send(&tx, &ctx, Msg::Finished(outcome));
    });
    handle
}


fn version_parts(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches('v').split('.')
        .map(|part| part.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0))
        .collect()
}

fn version_is_newer(latest: &str, current: &str) -> bool {
    let a = version_parts(latest);
    let b = version_parts(current);
    for i in 0..a.len().max(b.len()) {
        let av = *a.get(i).unwrap_or(&0);
        let bv = *b.get(i).unwrap_or(&0);
        if av != bv { return av > bv; }
    }
    false
}

pub fn check_app_update(tx: Sender<Msg>, ctx: egui::Context) {
    std::thread::spawn(move || {
        let output = command(Path::new("curl.exe"))
            .args(["--location", "--fail", "--silent", "--show-error", "--retry", "4",
                "--retry-delay", "2", "--connect-timeout", "25", "--max-time", "60",
                "--header", "User-Agent: NovaStream-Pro",
                "https://api.github.com/repos/Rizinkovic/NovaStreamApp/releases/latest"])
            .output();
        let Ok(output) = output else {
            send(&tx, &ctx, Msg::AppUpdateError("Could not start curl.exe.".into()));
            return;
        };
        if !output.status.success() {
            send(&tx, &ctx, Msg::AppUpdateError("GitHub update check failed. Check your connection and retry.".into()));
            return;
        }
        let data: serde_json::Value = match serde_json::from_slice(&output.stdout) {
            Ok(v) => v,
            Err(_) => {
                send(&tx, &ctx, Msg::AppUpdateError("GitHub returned an invalid release response.".into()));
                return;
            }
        };
        let tag = data.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").trim();
        let latest = tag.trim_start_matches('v');
        if latest.is_empty() {
            send(&tx, &ctx, Msg::AppUpdateError("No published release was found.".into()));
            return;
        }
        if !version_is_newer(latest, env!("CARGO_PKG_VERSION")) {
            send(&tx, &ctx, Msg::AppUpdateCurrent(latest.to_string()));
            return;
        }
        let asset = data.get("assets").and_then(|v| v.as_array()).and_then(|assets| {
            assets.iter().find(|a| a.get("name").and_then(|v| v.as_str())
                .map(|n| n.starts_with("novastream-pro_v") && n.ends_with(".exe")).unwrap_or(false))
        });
        let Some(url) = asset.and_then(|a| a.get("browser_download_url")).and_then(|v| v.as_str()) else {
            send(&tx, &ctx, Msg::AppUpdateError("The latest release has no Windows installer asset.".into()));
            return;
        };
        send(&tx, &ctx, Msg::AppUpdateAvailable(latest.to_string(), url.to_string()));
    });
}

pub fn download_app_update(version: String, url: String, tx: Sender<Msg>, ctx: egui::Context) {
    std::thread::spawn(move || {
        let file = std::env::temp_dir().join(format!("NovaStreamPro-update-v{version}.exe"));
        let output = command(Path::new("curl.exe"))
            .args(["--location", "--fail", "--show-error", "--retry", "8",
                "--retry-delay", "3", "--retry-connrefused", "--connect-timeout", "30",
                "--continue-at", "-", "--output"])
            .arg(&file).arg(&url).output();
        match output {
            Ok(result) if result.status.success() && std::fs::metadata(&file).map(|m| m.len() > 1_000_000).unwrap_or(false) => {
                send(&tx, &ctx, Msg::AppInstallerReady(file.to_string_lossy().into_owned()));
            }
            Ok(_) => send(&tx, &ctx, Msg::AppUpdateError("Installer download failed. Retry when your connection is stable; partial data is kept for resume.".into())),
            Err(e) => send(&tx, &ctx, Msg::AppUpdateError(format!("Could not download the update: {e}"))),
        }
    });
}

/// `yt-dlp -U` (self-update) then report the version.
pub fn update_engine(update: bool, tx: Sender<Msg>, ctx: egui::Context) {
    std::thread::spawn(move || {
        if let Some(exe) = tool("yt-dlp") {
            if !update {
                // version only
            } else if let Ok(o) = command(&exe).arg("-U").output() {
                for l in String::from_utf8_lossy(&o.stdout).lines().chain(String::from_utf8_lossy(&o.stderr).lines()) {
                    if !l.trim().is_empty() {
                        send(&tx, &ctx, Msg::Log(l.to_string()));
                    }
                }
            }
            if let Ok(o) = command(&exe).arg("--version").output() {
                send(&tx, &ctx, Msg::Engine(String::from_utf8_lossy(&o.stdout).trim().to_string()));
            }
        }
        send(&tx, &ctx, Msg::UpdateDone);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_version_comparison() {
        assert!(version_is_newer("2.4.1", "2.4.0"));
        assert!(version_is_newer("2.5.0", "2.4.9"));
        assert!(!version_is_newer("2.4.0", "2.4.0"));
        assert!(!version_is_newer("2.3.9", "2.4.0"));
    }

    #[test]
    fn url_rules() {
        assert!(sanitize_url("https://www.youtube.com/watch?v=abc&list=PL1").is_some());
        assert!(sanitize_url("  https://youtu.be/abc ").is_some());
        assert!(sanitize_url("ftp://x.com/a").is_none());
        assert!(sanitize_url("--exec calc").is_none());
        assert!(sanitize_url("https://a.com/x;rm -rf").is_none());
        assert!(sanitize_url("javascript:alert(1)").is_none());
    }
    #[test]
    fn playlist_detect() {
        assert!(looks_like_playlist("https://www.youtube.com/playlist?list=PLx"));
        assert!(!looks_like_playlist("https://www.youtube.com/watch?v=a&list=PLx"));
    }
    #[test]
    fn speed() {
        assert!((parse_speed_mb("2.50MiB/s") - 2.5).abs() < 0.01);
        assert!((parse_speed_mb("512.00KiB/s") - 0.5).abs() < 0.01);
    }
    #[test]
    fn progress_line_parses() {
        let line = "downloading| 42.5%|2.50MiB/s|00:12|3|10|My | piped title";
        match parse_progress_line(line) {
            Some(Parsed::Progress(p)) => {
                assert!((p.pct - 0.425).abs() < 1e-4);
                assert_eq!(p.idx, Some((3, 10)));
                assert_eq!(p.title, "My | piped title");
                assert!((p.speed_mb - 2.5).abs() < 0.01);
            }
            _ => panic!("progress line was not parsed"),
        }
        assert!(matches!(parse_progress_line("finished|100%|NA|NA|NA|NA|t"), Some(Parsed::Finished)));
        // single (non-playlist) video: index fields are "NA"
        match parse_progress_line("downloading|10%|1.0MiB/s|00:30|NA|NA|Clip") {
            Some(Parsed::Progress(p)) => assert_eq!(p.idx, None),
            _ => panic!(),
        }
        assert!(parse_progress_line("garbage").is_none());
    }
    #[test]
    fn ladder_with_cookies_last() {
        let p = JobParams { url: "https://a.b".into(), out_dir: ".".into(), audio: false, quality: "best".into(), mp3_kbps: 128,
            subs: vec![], playlist: false, embed_meta: true, browser: Browser::Chrome, cookies_file: String::new() };
        let l = attempts(&p);
        assert_eq!(l.len(), 5);
        assert!(l[0].is_empty());
        assert_eq!(l[4][0], "--cookies-from-browser");
    }
}
