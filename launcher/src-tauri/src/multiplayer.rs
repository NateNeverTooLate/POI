//! Multiplayer: install, run and manage a FasterMP server, and install the matching
//! game client, from the launcher.
//!
//! What this module does and does not do:
//! - It downloads only the exact files listed in `PINS`, from the project's own site,
//!   over HTTPS, without following redirects, and checks SHA-256 twice (the archive and
//!   the file taken from it). A file that does not match is never kept.
//! - It starts the server with command-line flags built from checked values. No shell is
//!   involved, so a server name can never become a command.
//! - It never scans ports or probes other machines. The only network reads are the pinned
//!   downloads and, if installed, the local `tailscale` program.
//! - Server data (identity key, certificate, settings, resources) lives in one folder that
//!   updates never touch.

use std::{
    collections::VecDeque,
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::UdpSocket,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{Mutex, MutexGuard, OnceLock},
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const DEFAULT_PORT: u16 = 30120;
const LOG_LIMIT: usize = 2000;
const RESTART_CODE: i32 = 75;

struct Pin {
    url: &'static str,
    archive_sha256: &'static str,
    /// The file inside the archive and its own checksum.
    member: &'static str,
    member_sha256: &'static str,
}

#[cfg(windows)]
const SERVER_FILE: &str = "sixm-server.exe";
#[cfg(not(windows))]
const SERVER_FILE: &str = "sixm-server";

// FasterMP build 214, protocol 11. Checksums are from the project's published list and
// were compared with the downloaded files.
#[cfg(windows)]
const SERVER_PIN: Pin = Pin {
    url: "https://fastermp.app/downloads/sixm-server-p11.zip",
    archive_sha256: "6c2ea07d3e485444b39af47458bbfb14e905939fa04a89757c039970ed2e2f65",
    member: "sixm-server-p11/sixm-server.exe",
    member_sha256: "0122708681c000e7c86885106be0a93895eee0c93dbbf87b67da19724128e4a7",
};
#[cfg(not(windows))]
const SERVER_PIN: Pin = Pin {
    url: "https://fastermp.app/downloads/sixm-server-linux-x64.tar.gz",
    archive_sha256: "07ec7c9eb15e57fb575fa8cd23a2fe7cd57e3b765144dd009a6c900d4ffc4b06",
    member: "sixm-server/sixm-server",
    member_sha256: "61cec2b79ad2b095dcaa51db6ae2f71470ee77b3f86d5ee658694fc67682575f",
};

const CLIENT_URL: &str = "https://fastermp.app/downloads/sixm-mod-p11.zip";
const CLIENT_ARCHIVE_SHA256: &str = "19d5a60d0a9e429ffdfd07fe85c3b164a494a75477b99c1bd8edd14c48db0b9d";
pub(crate) const CLIENT_FILES: [(&str, &str); 2] = [
    ("sixm.dll", "c10d36f76b7bd0e8ff12d1824d28e95e455a114b80836b188f3ba3ffaba64061"),
    ("sixm_host.dll", "e0425a709b9c8a524e3d43d4de42dd99fd14444c03f85a271afe26273ae18d41"),
];

// ---- shared state ---------------------------------------------------------------

struct Running {
    child: Child,
    stdin: Option<ChildStdin>,
    started: Instant,
}

#[derive(Default)]
struct ServerState {
    running: Option<Running>,
    log: VecDeque<String>,
    total: usize,
    exe: PathBuf,
    dir: PathBuf,
    args: Vec<String>,
    auto_restart: bool,
}

fn state() -> MutexGuard<'static, ServerState> {
    static STATE: OnceLock<Mutex<ServerState>> = OnceLock::new();
    STATE
        .get_or_init(|| Mutex::new(ServerState::default()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn push_line(line: String) {
    let mut guard = state();
    push_locked(&mut guard, line);
}

fn push_locked(guard: &mut ServerState, line: String) {
    if guard.log.len() >= LOG_LIMIT {
        guard.log.pop_front();
    }
    guard.log.push_back(line);
    guard.total += 1;
}

/// Remove colour codes so the log reads cleanly in the launcher.
fn clean(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for next in chars.by_ref() {
                    if next.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else if !c.is_control() || c == '\t' {
            out.push(c);
        }
    }
    out.trim_end().to_owned()
}

fn pump<R: Read + Send + 'static>(reader: R) {
    thread::spawn(move || {
        let mut reader = BufReader::new(reader);
        let mut buffer = Vec::new();
        loop {
            buffer.clear();
            match reader.read_until(b'\n', &mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let line = clean(&String::from_utf8_lossy(&buffer));
                    if !line.is_empty() {
                        push_line(line);
                    }
                }
            }
        }
    });
}

// ---- paths and information ------------------------------------------------------

pub fn server_dir(base: &Path) -> PathBuf {
    base.join("multiplayer").join("server")
}

fn server_exe(base: &Path) -> PathBuf {
    server_dir(base).join(SERVER_FILE)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tailscale {
    pub installed: bool,
    pub running: bool,
    pub state: String,
    pub ip4: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    pub supported: bool,
    pub server_dir: String,
    pub server_installed: bool,
    pub running: bool,
    pub pid: Option<u32>,
    pub uptime_secs: Option<u64>,
    pub last_exit: Option<String>,
    pub lan_ip: Option<String>,
    pub tailscale: Tailscale,
    pub default_port: u16,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientStatus {
    pub dir: String,
    pub installed: bool,
}

pub fn info(base: &Path) -> Result<Info> {
    {
        let mut guard = state();
        refresh_locked(&mut guard);
    }
    let (running, pid, uptime_secs) = {
        let guard = state();
        match &guard.running {
            Some(r) => (true, Some(r.child.id()), Some(r.started.elapsed().as_secs())),
            None => (false, None, None),
        }
    };
    let last_exit = state()
        .log
        .iter()
        .rev()
        .find(|l| l.starts_with("[poi] server ended") || l.starts_with("[poi] server stopped") || l.starts_with("[poi] server could not"))
        .cloned();
    Ok(Info {
        supported: cfg!(windows) || cfg!(all(target_os = "linux", target_arch = "x86_64")),
        server_dir: server_dir(base).to_string_lossy().into_owned(),
        server_installed: server_exe(base).is_file(),
        running,
        pid,
        uptime_secs,
        last_exit,
        lan_ip: lan_ip(),
        tailscale: tailscale(),
        default_port: DEFAULT_PORT,
    })
}

pub fn client_status(mods_dir: &Path) -> ClientStatus {
    let installed = CLIENT_FILES.iter().all(|(name, _)| mods_dir.join(name).is_file());
    ClientStatus { dir: mods_dir.to_string_lossy().into_owned(), installed }
}

/// The address this PC uses on its local network. UDP "connect" only picks the route:
/// nothing is sent, and 192.0.2.1 is a documentation address that is never contacted.
fn lan_ip() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    let ip = socket.local_addr().ok()?.ip();
    if ip.is_unspecified() || ip.is_loopback() { None } else { Some(ip.to_string()) }
}

fn quiet(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command
}

/// Run a program and wait at most `secs`. `Err(())` means it could not be started.
fn run_limited(program: &Path, args: &[&str], secs: u64) -> Result<Option<String>, ()> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let program = program.to_path_buf();
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    thread::spawn(move || {
        let mut command = Command::new(&program);
        command.args(&args).stdin(Stdio::null());
        let result = quiet(&mut command).output();
        let _ = sender.send(match result {
            Ok(output) => Ok(String::from_utf8_lossy(&output.stdout).into_owned()),
            Err(_) => Err(()),
        });
    });
    match receiver.recv_timeout(Duration::from_secs(secs)) {
        Ok(Ok(text)) => Ok(Some(text)),
        Ok(Err(())) => Err(()),
        Err(_) => Ok(None),
    }
}

fn tailscale() -> Tailscale {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        candidates.push(PathBuf::from(r"C:\Program Files\Tailscale\tailscale.exe"));
    }
    candidates.push(PathBuf::from("tailscale"));
    for program in candidates {
        match run_limited(&program, &["status", "--json"], 4) {
            Err(()) => continue,
            Ok(None) => {
                return Tailscale {
                    installed: true,
                    running: false,
                    state: "Not answering".into(),
                    ip4: None,
                    name: None,
                };
            }
            Ok(Some(text)) => return parse_tailscale(&text),
        }
    }
    Tailscale { installed: false, running: false, state: String::new(), ip4: None, name: None }
}

fn parse_tailscale(text: &str) -> Tailscale {
    let value: serde_json::Value = serde_json::from_str(text).unwrap_or(serde_json::Value::Null);
    let state = value["BackendState"].as_str().unwrap_or("").to_owned();
    let ip4 = value["Self"]["TailscaleIPs"]
        .as_array()
        .and_then(|list| list.iter().filter_map(|ip| ip.as_str()).find(|ip| !ip.contains(':')))
        .map(str::to_owned);
    let name = value["Self"]["DNSName"]
        .as_str()
        .map(|n| n.trim_end_matches('.').to_owned())
        .filter(|n| !n.is_empty());
    Tailscale { installed: true, running: state == "Running", state, ip4, name }
}

// ---- verified downloads ---------------------------------------------------------

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path).with_context(|| format!("Could not read {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Download `url` into `dest`, keeping it only when its SHA-256 equals `expected`.
fn download_verified(url: &str, expected: &str, dest: &Path) -> Result<()> {
    ensure!(url.starts_with("https://fastermp.app/downloads/"), "Refusing an unexpected download address");
    let client = reqwest::blocking::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(900))
        .build()
        .context("Could not prepare the download")?;
    let mut response = client
        .get(url)
        .send()
        .context("Could not reach fastermp.app. Check your internet connection.")?
        .error_for_status()
        .context("The download address did not answer with the file")?;
    let partial = dest.with_extension("part");
    let mut file = fs::File::create(&partial).with_context(|| format!("Could not write {}", partial.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let count = response.read(&mut buffer).context("The download was interrupted")?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
        file.write_all(&buffer[..count])?;
    }
    drop(file);
    let actual = format!("{:x}", hasher.finalize());
    if actual != expected {
        let _ = fs::remove_file(&partial);
        bail!("The download does not match the checksum POI expects ({actual}). It was discarded. The project may have released a newer build.");
    }
    fs::rename(&partial, dest).context("Could not finish the download")?;
    Ok(())
}

fn temp_file(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("poi-mp-{name}"))
}

/// Copy one file out of a zip into `dest`, then check its own checksum.
fn extract_zip_member(archive_path: &Path, member: &str, dest: &Path, expected: &str) -> Result<()> {
    let file = fs::File::open(archive_path)?;
    let mut archive = zip::ZipArchive::new(file).context("The download is not a valid zip file")?;
    let mut entry = archive.by_name(member).with_context(|| format!("{member} is missing from the download"))?;
    let partial = dest.with_extension("part");
    {
        let mut out = fs::File::create(&partial).with_context(|| format!("Could not write {}", partial.display()))?;
        std::io::copy(&mut entry, &mut out)?;
    }
    finish_member(&partial, dest, expected)
}

fn finish_member(partial: &Path, dest: &Path, expected: &str) -> Result<()> {
    let actual = sha256_file(partial)?;
    if actual != expected {
        let _ = fs::remove_file(partial);
        bail!("A file from the download does not match its expected checksum. It was discarded.");
    }
    if dest.exists() {
        fs::remove_file(dest).with_context(|| {
            format!("Could not replace {}. Close the game or server first.", dest.display())
        })?;
    }
    fs::rename(partial, dest).context("Could not place the file")?;
    Ok(())
}

/// Download and install the server into the launcher's multiplayer folder.
pub fn install_server(base: &Path) -> Result<()> {
    ensure!(
        cfg!(windows) || cfg!(all(target_os = "linux", target_arch = "x86_64")),
        "The server is available for Windows and for Linux on x86-64 only."
    );
    {
        let mut guard = state();
        refresh_locked(&mut guard);
        ensure!(guard.running.is_none(), "Stop the server before updating it.");
    }
    let dir = server_dir(base);
    fs::create_dir_all(&dir).with_context(|| format!("Could not create {}", dir.display()))?;
    let archive = temp_file("server.archive");
    download_verified(SERVER_PIN.url, SERVER_PIN.archive_sha256, &archive)?;
    let dest = dir.join(SERVER_FILE);
    let result = extract_server(&archive, &dest);
    let _ = fs::remove_file(&archive);
    result?;
    // First install writes server.toml, admins.txt and the default resources, and keeps
    // anything already there.
    let mut init = Command::new(&dest);
    init.arg("init").current_dir(&dir).stdin(Stdio::null());
    let status = quiet(&mut init).output().context("Could not run the server to set it up")?;
    ensure!(status.status.success(), "The server could not set up its folder");
    Ok(())
}

#[cfg(windows)]
fn extract_server(archive: &Path, dest: &Path) -> Result<()> {
    extract_zip_member(archive, SERVER_PIN.member, dest, SERVER_PIN.member_sha256)
}

#[cfg(not(windows))]
fn extract_server(archive: &Path, dest: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let scratch = temp_file("server.extract");
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch)?;
    let mut tar = Command::new("tar");
    tar.arg("-xzf").arg(archive).arg("-C").arg(&scratch).arg(SERVER_PIN.member).stdin(Stdio::null());
    let output = tar.output().context("Could not run `tar`. Install it to unpack the server.")?;
    ensure!(output.status.success(), "The server archive could not be unpacked");
    let extracted = scratch.join(SERVER_PIN.member);
    let partial = dest.with_extension("part");
    fs::copy(&extracted, &partial).context("Could not copy the server")?;
    let _ = fs::remove_dir_all(&scratch);
    fs::set_permissions(&partial, fs::Permissions::from_mode(0o755))?;
    finish_member(&partial, dest, SERVER_PIN.member_sha256)
}

/// Install the game client mod (two DLLs) into the runner's mods folder.
pub fn install_client(mods_dir: &Path) -> Result<()> {
    fs::create_dir_all(mods_dir).with_context(|| format!("Could not create {}", mods_dir.display()))?;
    let archive = temp_file("client.zip");
    download_verified(CLIENT_URL, CLIENT_ARCHIVE_SHA256, &archive)?;
    let result = (|| -> Result<()> {
        for (name, sha) in CLIENT_FILES {
            extract_zip_member(&archive, name, &mods_dir.join(name), sha)?;
        }
        Ok(())
    })();
    let _ = fs::remove_file(&archive);
    result
}

pub fn remove_client(mods_dir: &Path) -> Result<()> {
    for (name, _) in CLIENT_FILES {
        let path = mods_dir.join(name);
        if path.is_file() {
            fs::remove_file(&path).with_context(|| {
                format!("Could not remove {}. Close the game first.", path.display())
            })?;
        }
    }
    Ok(())
}

// ---- running the server ---------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartOptions {
    pub name: String,
    pub who: String,
    pub max_players: u32,
    pub port: u16,
    pub open_port: bool,
    pub introduce: bool,
    pub time: String,
    pub empty_world: bool,
    pub no_wanted: bool,
    pub no_cops: bool,
    pub no_ambient: bool,
    pub first_join: bool,
    pub traffic: f32,
    pub people: f32,
    pub anticheat: String,
}

fn build_args(options: &StartOptions) -> Result<Vec<String>> {
    ensure!(matches!(options.who.as_str(), "home" | "friends" | "everyone"), "Choose who can join");
    let name = options.name.trim();
    ensure!(!name.is_empty() && name.chars().count() <= 48, "The server name must be 1 to 48 characters");
    ensure!(!name.chars().any(char::is_control), "The server name cannot contain control characters");
    ensure!((1..=128).contains(&options.max_players), "Players must be between 1 and 128");
    ensure!(options.port >= 1024, "Use a port from 1024 to 65535");
    ensure!((0.0..=1.0).contains(&options.traffic) && (0.0..=1.0).contains(&options.people), "Traffic and people must be between 0 and 1");
    ensure!(matches!(options.anticheat.as_str(), "off" | "log" | "kick"), "Choose an anticheat mode");
    let time = options.time.trim();
    let time_ok = time.len() == 5
        && time.as_bytes()[2] == b':'
        && time[..2].parse::<u32>().map(|h| h < 24).unwrap_or(false)
        && time[3..].parse::<u32>().map(|m| m < 60).unwrap_or(false);
    ensure!(time_ok, "The start time must look like 12:00");

    let mut args = vec![
        "--who".to_owned(),
        options.who.clone(),
        "--name".to_owned(),
        name.to_owned(),
        "--max-players".to_owned(),
        options.max_players.to_string(),
        "--bind".to_owned(),
        format!("0.0.0.0:{}", options.port),
        "--time".to_owned(),
        time.to_owned(),
        "--traffic".to_owned(),
        format!("{:.2}", options.traffic),
        "--people".to_owned(),
        format!("{:.2}", options.people),
        format!("--anticheat={}", options.anticheat),
    ];
    if !options.open_port {
        args.push("--no-open-port".to_owned());
    }
    if options.introduce {
        args.push("--introduce".to_owned());
    }
    for (on, flag) in [
        (options.empty_world, "--empty-world"),
        (options.no_wanted, "--no-wanted"),
        (options.no_cops, "--no-cops"),
        (options.no_ambient, "--no-ambient"),
        (options.first_join, "--first-join"),
    ] {
        if on {
            args.push(flag.to_owned());
        }
    }
    Ok(args)
}

fn spawn_locked(guard: &mut ServerState) -> Result<()> {
    let mut command = Command::new(&guard.exe);
    command
        .args(&guard.args)
        .current_dir(&guard.dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // The client's usage counts stay off, and `restart` ends the process with code 75
        // so POI can start it again, as the project's own start script does.
        .env("FASTERMP_NO_ANALYTICS", "1")
        .env("SIXM_RESTART", "exit");
    let mut child = quiet(&mut command).spawn().context("Could not start the server")?;
    let stdin = child.stdin.take();
    if let Some(out) = child.stdout.take() {
        pump(out);
    }
    if let Some(err) = child.stderr.take() {
        pump(err);
    }
    push_locked(guard, format!("[poi] server started (pid {})", child.id()));
    guard.running = Some(Running { child, stdin, started: Instant::now() });
    Ok(())
}

/// Notice a server that has ended, and restart it when it asked to (`restart`).
fn refresh_locked(guard: &mut ServerState) {
    let exited = match guard.running.as_mut() {
        Some(running) => match running.child.try_wait() {
            Ok(Some(status)) => Some(status.code()),
            _ => None,
        },
        None => None,
    };
    let Some(code) = exited else { return };
    guard.running = None;
    match code {
        Some(code) => push_locked(guard, format!("[poi] server ended with code {code}")),
        None => push_locked(guard, "[poi] server ended".to_owned()),
    }
    if code == Some(RESTART_CODE) && guard.auto_restart {
        push_locked(guard, "[poi] server restarting".to_owned());
        if let Err(error) = spawn_locked(guard) {
            push_locked(guard, format!("[poi] server could not restart: {error:#}"));
        }
    }
}

pub fn start(base: &Path, options: &StartOptions) -> Result<()> {
    let args = build_args(options)?;
    let exe = server_exe(base);
    ensure!(exe.is_file(), "Install the server first.");
    let mut guard = state();
    refresh_locked(&mut guard);
    ensure!(guard.running.is_none(), "The server is already running.");
    guard.exe = exe;
    guard.dir = server_dir(base);
    guard.args = args;
    guard.auto_restart = true;
    spawn_locked(&mut guard)
}

pub fn stop() -> Result<()> {
    let running = {
        let mut guard = state();
        guard.auto_restart = false;
        guard.running.take()
    };
    let Some(mut running) = running else { return Ok(()) };
    drop(running.stdin.take());
    #[cfg(unix)]
    {
        // Ctrl+C lets the server close the router port it opened.
        let _ = Command::new("kill").arg("-INT").arg(running.child.id().to_string()).status();
    }
    #[cfg(not(unix))]
    {
        let _ = running.child.kill();
    }
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        match running.child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(100)),
            _ => {
                let _ = running.child.kill();
                let _ = running.child.wait();
                break;
            }
        }
    }
    push_line("[poi] server stopped".to_owned());
    Ok(())
}

/// Send one console command (`invite`, `who friends`, `players`, `say hello`, ...).
pub fn send(command: &str) -> Result<()> {
    let command = command.trim();
    ensure!(!command.is_empty() && command.chars().count() <= 200, "Type a command of up to 200 characters");
    ensure!(!command.chars().any(char::is_control), "A command cannot contain control characters");
    let mut guard = state();
    refresh_locked(&mut guard);
    let running = guard.running.as_mut().context("The server is not running.")?;
    let stdin = running.stdin.as_mut().context("The server's console is closed.")?;
    writeln!(stdin, "{command}").context("Could not send the command")?;
    stdin.flush().context("Could not send the command")?;
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogChunk {
    pub lines: Vec<String>,
    pub next: usize,
    pub running: bool,
}

pub fn log(since: usize) -> LogChunk {
    let mut guard = state();
    refresh_locked(&mut guard);
    let first = guard.total - guard.log.len();
    let start = since.max(first);
    let lines = guard.log.iter().skip(start - first).cloned().collect();
    LogChunk { lines, next: guard.total, running: guard.running.is_some() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> StartOptions {
        StartOptions {
            name: "My server".into(),
            who: "friends".into(),
            max_players: 16,
            port: DEFAULT_PORT,
            open_port: true,
            introduce: false,
            time: "12:00".into(),
            empty_world: false,
            no_wanted: false,
            no_cops: false,
            no_ambient: false,
            first_join: false,
            traffic: 0.6,
            people: 1.0,
            anticheat: "off".into(),
        }
    }

    #[test]
    fn arguments_are_built_from_checked_values() {
        let args = build_args(&options()).unwrap();
        assert!(args.windows(2).any(|w| w == ["--who", "friends"]));
        assert!(args.contains(&"--bind".to_owned()));
        assert!(!args.contains(&"--no-open-port".to_owned()));
    }

    #[test]
    fn bad_values_are_refused() {
        let mut o = options();
        o.who = "anyone; rm -rf".into();
        assert!(build_args(&o).is_err());
        let mut o = options();
        o.name = "bad\nname".into();
        assert!(build_args(&o).is_err());
        let mut o = options();
        o.port = 80;
        assert!(build_args(&o).is_err());
        let mut o = options();
        o.time = "25:00".into();
        assert!(build_args(&o).is_err());
        let mut o = options();
        o.traffic = 2.0;
        assert!(build_args(&o).is_err());
    }

    #[test]
    fn colour_codes_are_removed() {
        assert_eq!(clean("\u{1b}[32mhello\u{1b}[0m world"), "hello world");
    }

    #[test]
    fn tailscale_status_is_read() {
        let text = r#"{"BackendState":"Running","Self":{"DNSName":"pc.tail1234.ts.net.","TailscaleIPs":["100.64.0.5","fd7a::5"]}}"#;
        let t = parse_tailscale(text);
        assert!(t.running);
        assert_eq!(t.ip4.as_deref(), Some("100.64.0.5"));
        assert_eq!(t.name.as_deref(), Some("pc.tail1234.ts.net"));
        assert!(!parse_tailscale("not json").running);
    }

    #[test]
    fn log_cursor_returns_only_new_lines() {
        {
            let mut guard = state();
            guard.log.clear();
            guard.total = 0;
            push_locked(&mut guard, "a".into());
            push_locked(&mut guard, "b".into());
        }
        let all = log(0);
        assert_eq!(all.lines, vec!["a", "b"]);
        let rest = log(all.next);
        assert!(rest.lines.is_empty());
    }
}
