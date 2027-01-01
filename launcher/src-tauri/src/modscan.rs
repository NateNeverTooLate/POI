//! Mod safety: look inside a mod before it is installed or loaded, and manage it safely.
//!
//! What this is, and is not. A mod is a DLL that runs inside the game with the game's
//! rights, so a bad one can do real harm. This module does two things:
//!
//! 1. It reads the file itself, never running it: file type, packing, the Windows
//!    functions it imports, and telltale text (stolen-password folders, webhook addresses,
//!    Defender tampering, hidden shell commands). Findings are explained in plain words.
//! 2. It can hand a file to the computer's own antivirus (Microsoft Defender on Windows,
//!    ClamAV on Linux) for a second opinion.
//!
//! "No warning signs" is never "safe": a determined attacker can avoid any checklist.
//! Files that match a fixed list of official builds are reported as verified.

use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
use sha2::{Digest, Sha256};

const MAX_SCAN: u64 = 256 * 1024 * 1024;
const MAX_TEXT: usize = 2 * 1024 * 1024;
const MAX_ZIP_FILES: usize = 32;
const MAX_ZIP_TOTAL: u64 = 400 * 1024 * 1024;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// "info", "warn" or "danger".
    pub level: &'static str,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub path: String,
    pub name: String,
    pub sha256: String,
    pub size: u64,
    /// "verified", "clean", "review", "danger" or "unreadable".
    pub verdict: &'static str,
    pub findings: Vec<Finding>,
}

fn finding(level: &'static str, text: &str) -> Finding {
    Finding { level, text: text.to_owned() }
}

// ---- known official files -------------------------------------------------------

/// Files POI itself installs and pins by checksum.
fn known_good() -> HashMap<String, &'static str> {
    let mut map = HashMap::new();
    for (name, sha) in crate::multiplayer::CLIENT_FILES {
        map.insert(sha.to_owned(), name);
    }
    map
}

// ---- reading a Windows program --------------------------------------------------

struct Section {
    name: String,
    raw_ptr: usize,
    raw_size: usize,
    virt_addr: u32,
    virt_size: u32,
}

struct Pe {
    sections: Vec<Section>,
    imports: Vec<(String, Vec<String>)>,
    signed: bool,
    dll: bool,
}

fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(data.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn u64_at(data: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(data.get(at..at.checked_add(8)?)?.try_into().ok()?))
}

fn rva_to_offset(sections: &[Section], rva: u32) -> Option<usize> {
    sections
        .iter()
        .find(|s| rva >= s.virt_addr && (rva - s.virt_addr) < s.virt_size.max(s.raw_size as u32))
        .map(|s| s.raw_ptr + (rva - s.virt_addr) as usize)
}

fn c_string(data: &[u8], at: usize) -> String {
    let end = data.get(at..).map_or(0, |tail| tail.iter().take(256).position(|b| *b == 0).unwrap_or(tail.len().min(256)));
    String::from_utf8_lossy(&data[at..at + end]).into_owned()
}

fn parse_pe(data: &[u8]) -> Option<Pe> {
    if !data.starts_with(b"MZ") {
        return None;
    }
    let pe = u32_at(data, 0x3c)? as usize;
    if data.get(pe..pe + 4)? != b"PE\0\0" {
        return None;
    }
    let count = u16_at(data, pe + 6)? as usize;
    let characteristics = u16_at(data, pe + 22)?;
    let opt_size = u16_at(data, pe + 20)? as usize;
    let opt = pe + 24;
    let magic = u16_at(data, opt)?;
    let plus = match magic {
        0x10b => false,
        0x20b => true,
        _ => return None,
    };
    let dirs = opt + if plus { 112 } else { 96 };
    let import_rva = u32_at(data, dirs + 8)?;
    let security_size = u32_at(data, dirs + 4 * 8 + 4).unwrap_or(0);
    let table = opt + opt_size;
    let mut sections = Vec::new();
    for i in 0..count.min(96) {
        let at = table + i * 40;
        let name_bytes = data.get(at..at + 8)?;
        let name = String::from_utf8_lossy(name_bytes).trim_end_matches('\0').to_owned();
        sections.push(Section {
            name,
            virt_size: u32_at(data, at + 8)?,
            virt_addr: u32_at(data, at + 12)?,
            raw_size: u32_at(data, at + 16)? as usize,
            raw_ptr: u32_at(data, at + 20)? as usize,
        });
    }
    let mut imports = Vec::new();
    if import_rva != 0 {
        if let Some(mut desc) = rva_to_offset(&sections, import_rva) {
            for _ in 0..512 {
                let thunk_rva = u32_at(data, desc);
                let name_rva = u32_at(data, desc + 12);
                let first = u32_at(data, desc + 16);
                let (Some(thunk_rva), Some(name_rva), Some(first)) = (thunk_rva, name_rva, first) else { break };
                if name_rva == 0 && thunk_rva == 0 {
                    break;
                }
                let dll = rva_to_offset(&sections, name_rva).map(|o| c_string(data, o)).unwrap_or_default().to_ascii_lowercase();
                let mut names = Vec::new();
                let start = rva_to_offset(&sections, if thunk_rva != 0 { thunk_rva } else { first });
                if let Some(mut at) = start {
                    for _ in 0..4096 {
                        let entry = if plus { u64_at(data, at) } else { u32_at(data, at).map(u64::from) };
                        let Some(entry) = entry else { break };
                        if entry == 0 {
                            break;
                        }
                        let ordinal = if plus { entry >> 63 == 1 } else { entry >> 31 == 1 };
                        if !ordinal {
                            if let Some(o) = rva_to_offset(&sections, (entry & 0x7fff_ffff) as u32) {
                                names.push(c_string(data, o + 2));
                            }
                        }
                        at += if plus { 8 } else { 4 };
                    }
                }
                imports.push((dll, names));
                desc += 20;
            }
        }
    }
    Some(Pe { sections, imports, signed: security_size > 0, dll: characteristics & 0x2000 != 0 })
}

fn entropy(bytes: &[u8]) -> f64 {
    if bytes.is_empty() {
        return 0.0;
    }
    let mut counts = [0usize; 256];
    for b in bytes {
        counts[*b as usize] += 1;
    }
    let total = bytes.len() as f64;
    counts
        .iter()
        .filter(|c| **c > 0)
        .map(|c| {
            let p = *c as f64 / total;
            -p * p.log2()
        })
        .sum()
}

/// Printable text inside a binary (plain and UTF-16), lower-cased, one run per line.
fn strings_of(data: &[u8]) -> String {
    let mut out = String::new();
    let mut run = String::new();
    for b in data {
        if (0x20..0x7f).contains(b) {
            run.push(b.to_ascii_lowercase() as char);
        } else {
            if run.len() >= 5 {
                out.push_str(&run);
                out.push('\n');
            }
            run.clear();
        }
    }
    if run.len() >= 5 {
        out.push_str(&run);
        out.push('\n');
    }
    // UTF-16: every other byte is zero.
    let mut wide = String::new();
    let mut i = 0;
    while i + 1 < data.len() {
        if (0x20..0x7f).contains(&data[i]) && data[i + 1] == 0 {
            wide.push(data[i].to_ascii_lowercase() as char);
            i += 2;
        } else {
            if wide.len() >= 5 {
                out.push_str(&wide);
                out.push('\n');
            }
            wide.clear();
            i += 1;
        }
    }
    if wide.len() >= 5 {
        out.push_str(&wide);
        out.push('\n');
    }
    out
}

fn any(text: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|p| text.contains(p))
}

/// The rules that read text, shared by programs and scripts. `decrypts_logins` is true when
/// the program imports the Windows call browsers use to protect saved passwords.
///
/// A single mention of browser or wallet folders is only a warning: programs with an
/// embedded web page contain such words innocently. Several independent signs together
/// are what make a file dangerous.
fn text_findings(text: &str, decrypts_logins: bool, findings: &mut Vec<Finding>) {
    if any(text, &["add-mppreference", "set-mppreference", "disablerealtimemonitoring", "exclusionpath"]) {
        findings.push(finding("danger", "Tries to change Windows Defender settings or add exclusions."));
    }
    let mut stolen = 0;
    if text.contains("login data") && any(text, &["\\user data\\", "/user data/", "chrome", "msedge"]) {
        stolen += 1;
    }
    if any(text, &["logins.json", "key4.db", "cookies.sqlite"]) {
        stolen += 1;
    }
    if any(text, &["wallet.dat", "\\metamask", "\\exodus\\", "electrum\\wallets"]) {
        stolen += 1;
    }
    if any(text, &["discord\\local storage", "discordcanary\\local storage", "discordptb\\local storage", "discord/local storage"]) {
        stolen += 1;
    }
    if decrypts_logins {
        stolen += 1;
    }
    if stolen >= 2 {
        findings.push(finding("danger", "Several signs of reading saved passwords, browser data, wallets or Discord logins."));
    } else if stolen == 1 {
        findings.push(finding("warn", "Mentions where browsers, wallets or Discord keep saved logins."));
    }
    if any(text, &["discord.com/api/webhooks", "discordapp.com/api/webhooks", "api.telegram.org/bot", "grabify", "iplogger"]) {
        findings.push(finding("danger", "Contains an address typically used to send stolen data out."));
    } else if any(text, &["pastebin.com/raw", "transfer.sh", ".ngrok.io", "ngrok-free.app"]) {
        findings.push(finding("warn", "Contains an address of a paste, file-drop or tunnel service."));
    }
    if any(text, &["powershell -enc", "powershell.exe -enc", "-encodedcommand", "-windowstyle hidden", "-w hidden", "mshta ", "certutil -urlcache", "certutil.exe -urlcache", "bitsadmin /transfer", "regsvr32 /s /u /i:http"]) {
        findings.push(finding("danger", "Contains hidden or encoded command lines (a common way to start malware)."));
    }
    if any(text, &["\\currentversion\\run", "schtasks /create", "\\start menu\\programs\\startup"]) {
        findings.push(finding("warn", "Can make itself start with Windows."));
    }
}

fn scan_pe(data: &[u8], pe: &Pe, findings: &mut Vec<Finding>) {
    let imported = |name: &str| pe.imports.iter().any(|(_, fns)| fns.iter().any(|f| f == name));
    let imported_any = |names: &[&str]| names.iter().any(|n| imported(n));
    let dll_used = |name: &str| pe.imports.iter().any(|(dll, _)| dll.starts_with(name));

    // Packing and obfuscation: legitimate mods have no reason to hide their code.
    let packer_names = ["upx0", "upx1", ".vmp0", ".vmp1", ".themida", ".aspack", ".petite", ".mpress", ".enigma1", ".winlice"];
    if pe.sections.iter().any(|s| packer_names.contains(&s.name.to_ascii_lowercase().as_str())) {
        findings.push(finding("warn", "The file is packed or protected, which hides what it does."));
    } else {
        let total_imports: usize = pe.imports.iter().map(|(_, f)| f.len()).sum();
        let hot = pe.sections.iter().any(|s| {
            let end = (s.raw_ptr + s.raw_size.min(4 * 1024 * 1024)).min(data.len());
            s.raw_ptr < end && s.raw_size > 4096 && entropy(&data[s.raw_ptr..end]) > 7.4
        });
        if hot && total_imports < 12 {
            findings.push(finding("warn", "Most of the file looks scrambled and it imports almost nothing, a sign of a packer."));
        }
    }

    // Starting other programs after downloading them.
    let downloads = imported_any(&["URLDownloadToFileA", "URLDownloadToFileW", "URLDownloadToCacheFileA", "URLDownloadToCacheFileW"]);
    let launches = imported_any(&["ShellExecuteA", "ShellExecuteW", "ShellExecuteExA", "ShellExecuteExW", "WinExec", "CreateProcessA", "CreateProcessW"]);
    if downloads && launches {
        findings.push(finding("danger", "Can download a file and start it."));
    } else if downloads {
        findings.push(finding("warn", "Can download files from the internet."));
    }

    // Reaching into other programs.
    if imported("CreateRemoteThread") && imported_any(&["WriteProcessMemory", "VirtualAllocEx"]) {
        findings.push(finding("warn", "Can inject code into other running programs (a mod normally only touches the game)."));
    }
    if imported_any(&["NtUnmapViewOfSection", "SetThreadContext", "QueueUserAPC"]) && imported("WriteProcessMemory") {
        findings.push(finding("warn", "Uses process hollowing style functions."));
    }

    // Reading the keyboard and sending data out.
    let network = dll_used("ws2_32") || dll_used("wininet") || dll_used("winhttp") || dll_used("urlmon");
    let keys = imported_any(&["SetWindowsHookExA", "SetWindowsHookExW", "GetAsyncKeyState", "GetKeyboardState", "GetRawInputData"]);
    if keys && network {
        findings.push(finding("warn", "Reads keystrokes and has network access. Chat and menu mods do this too, so make sure you trust the source."));
    }
    if imported_any(&["BitBlt", "PrintWindow"]) && network && keys {
        findings.push(finding("warn", "Can capture the screen, read keystrokes and use the network."));
    }
    if imported_any(&["RegSetValueExA", "RegSetValueExW", "CreateServiceA", "CreateServiceW", "AdjustTokenPrivileges"]) {
        findings.push(finding("info", "Changes the registry, services or privileges."));
    }
    if network {
        findings.push(finding("info", "Uses the network."));
    }
    findings.push(finding("info", if pe.signed { "Carries a digital signature (POI does not check who signed it)." } else { "Not digitally signed." }));
}

fn verdict_of(findings: &[Finding]) -> &'static str {
    if findings.iter().any(|f| f.level == "danger") {
        "danger"
    } else if findings.iter().any(|f| f.level == "warn") {
        "review"
    } else {
        "clean"
    }
}

/// A report for a file that could not be read at all.
pub fn unreadable(path: &Path, error: &anyhow::Error) -> Report {
    Report {
        path: path.to_string_lossy().into_owned(),
        name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        sha256: String::new(),
        size: 0,
        verdict: "unreadable",
        findings: vec![Finding { level: "warn", text: format!("Could not read the file: {error:#}") }],
    }
}

pub(crate) fn sha256_bytes(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Read-only scan of one file.
pub fn scan_file(path: &Path) -> Result<Report> {
    let meta = fs::metadata(path).with_context(|| format!("Could not read {}", path.display()))?;
    ensure!(meta.is_file(), "{} is not a file", path.display());
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut report = Report {
        path: path.to_string_lossy().into_owned(),
        name: name.clone(),
        sha256: String::new(),
        size: meta.len(),
        verdict: "unreadable",
        findings: Vec::new(),
    };
    if meta.len() > MAX_SCAN {
        report.findings.push(finding("warn", "The file is very large, so only its name and type were checked."));
        report.verdict = "review";
        return Ok(report);
    }
    let mut data = Vec::with_capacity(meta.len() as usize);
    fs::File::open(path)?.read_to_end(&mut data)?;
    report.sha256 = sha256_bytes(&data);

    if let Some(official) = known_good().get(&report.sha256) {
        report.findings.push(finding("info", &format!("Matches the official FasterMP file {official} that POI installs (checked by checksum).")));
        report.verdict = "verified";
        return Ok(report);
    }

    let lower = name.to_ascii_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");
    let disabled = lower.ends_with(".disabled");
    let ext = if disabled { lower.trim_end_matches(".disabled").rsplit('.').next().unwrap_or("") } else { ext };
    let mut findings = Vec::new();

    match ext {
        "dll" | "asi" | "exe" | "scr" | "sys" => match parse_pe(&data) {
            Some(pe) => {
                if ext == "exe" || ext == "scr" {
                    findings.push(finding("warn", "This is a program, not a mod. The game never loads it, so there is no reason for it to be here."));
                }
                if ext == "dll" && !pe.dll {
                    findings.push(finding("warn", "The file is named .dll but is not a library."));
                }
                scan_pe(&data, &pe, &mut findings);
                let decrypts = pe.imports.iter().any(|(_, f)| f.iter().any(|n| n == "CryptUnprotectData"));
                text_findings(&strings_of(&data), decrypts, &mut findings);
            }
            None => findings.push(finding("danger", "The file is not a valid Windows program. A real mod would be one, so it may be disguised.")),
        },
        "bat" | "cmd" | "ps1" | "vbs" | "js" | "jse" | "wsf" | "hta" | "lnk" | "msi" | "jar" => {
            findings.push(finding("danger", "Scripts and installers do not belong in a mods folder. The game never uses them, but a person double-clicking one would run it."));
        }
        "luau" | "lua" | "txt" | "ini" | "json" | "toml" | "cfg" => {
            let text = String::from_utf8_lossy(&data[..data.len().min(MAX_TEXT)]).to_ascii_lowercase();
            text_findings(&text, false, &mut findings);
            if any(&text, &["os.execute", "io.popen", "loadstring(game:httpget", "loadstring(http"]) {
                findings.push(finding("danger", "The script runs system commands or downloads and runs code."));
            }
        }
        _ => findings.push(finding("info", "An unfamiliar file type. POI cannot judge it.")),
    }
    report.verdict = verdict_of(&findings);
    if findings.is_empty() {
        findings.push(finding("info", "No warning signs found."));
    }
    report.findings = findings;
    Ok(report)
}

// ---- the computer's own antivirus -----------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AntivirusResult {
    /// "clean", "threat" or "unavailable".
    pub status: &'static str,
    pub engine: String,
    pub detail: String,
}

fn run_limited(program: &Path, args: &[String], secs: u64) -> Option<(i32, String)> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let program = program.to_path_buf();
    let args = args.to_vec();
    thread::spawn(move || {
        let mut command = Command::new(&program);
        command.args(&args).stdin(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        let result = command.output().ok().map(|o| {
            let mut text = String::from_utf8_lossy(&o.stdout).into_owned();
            text.push_str(&String::from_utf8_lossy(&o.stderr));
            (o.status.code().unwrap_or(-1), text)
        });
        let _ = sender.send(result);
    });
    receiver.recv_timeout(Duration::from_secs(secs)).ok().flatten()
}

#[cfg(windows)]
fn defender_program() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(data) = std::env::var_os("ProgramData") {
        let platform = Path::new(&data).join("Microsoft").join("Windows Defender").join("Platform");
        if let Ok(entries) = fs::read_dir(platform) {
            let mut versions: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
            versions.sort();
            if let Some(latest) = versions.pop() {
                candidates.push(latest.join("MpCmdRun.exe"));
            }
        }
    }
    if let Some(files) = std::env::var_os("ProgramFiles") {
        candidates.push(Path::new(&files).join("Windows Defender").join("MpCmdRun.exe"));
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// Ask the installed antivirus to scan one file or folder. Nothing is changed or removed.
pub fn antivirus_scan(path: &Path) -> AntivirusResult {
    let target = path.to_string_lossy().into_owned();
    #[cfg(windows)]
    {
        let Some(program) = defender_program() else {
            return AntivirusResult { status: "unavailable", engine: "Microsoft Defender".into(), detail: "Microsoft Defender was not found. Another antivirus may be in charge.".into() };
        };
        let args = vec!["-Scan".to_owned(), "-ScanType".to_owned(), "3".to_owned(), "-File".to_owned(), target, "-DisableRemediation".to_owned()];
        return match run_limited(&program, &args, 300) {
            Some((0, _)) => AntivirusResult { status: "clean", engine: "Microsoft Defender".into(), detail: "Defender found no threats.".into() },
            Some((2, text)) => AntivirusResult { status: "threat", engine: "Microsoft Defender".into(), detail: text.trim().chars().take(600).collect() },
            Some((code, _)) => AntivirusResult { status: "unavailable", engine: "Microsoft Defender".into(), detail: format!("Defender could not scan (code {code}). It may be turned off.") },
            None => AntivirusResult { status: "unavailable", engine: "Microsoft Defender".into(), detail: "Defender did not answer in time.".into() },
        };
    }
    #[cfg(not(windows))]
    {
        let args = vec!["--no-summary".to_owned(), "-r".to_owned(), target];
        match run_limited(Path::new("clamscan"), &args, 300) {
            Some((0, _)) => AntivirusResult { status: "clean", engine: "ClamAV".into(), detail: "ClamAV found no threats.".into() },
            Some((1, text)) => AntivirusResult { status: "threat", engine: "ClamAV".into(), detail: text.trim().chars().take(600).collect() },
            _ => AntivirusResult { status: "unavailable", engine: "ClamAV".into(), detail: "ClamAV (clamscan) is not installed or did not answer.".into() },
        }
    }
}

// ---- installing, removing and quarantining --------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallOutcome {
    pub installed: Vec<String>,
    pub reports: Vec<Report>,
    pub ignored: Vec<String>,
    pub blocked: bool,
    pub needs_confirmation: bool,
}

fn safe_mod_name(raw: &str) -> Option<String> {
    let base = raw.rsplit(['/', '\\']).next()?.trim();
    let ok = !base.is_empty()
        && base.len() <= 100
        && !base.starts_with('.')
        && base.to_ascii_lowercase().ends_with(".dll")
        && base.chars().all(|c| c.is_ascii_alphanumeric() || " -_.()+".contains(c));
    ok.then(|| base.to_owned())
}

fn staging_dir() -> PathBuf {
    std::env::temp_dir().join(format!("poi-mod-{}-{}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)))
}

/// Scan a .dll or a .zip of .dll files and, when nothing is dangerous, add them to `mods_dir`.
pub fn install(source: &Path, mods_dir: &Path, allow_review: bool) -> Result<InstallOutcome> {
    let meta = fs::metadata(source).with_context(|| format!("Could not read {}", source.display()))?;
    ensure!(meta.is_file() && meta.len() <= MAX_ZIP_TOTAL, "Choose a .dll file or a .zip with mods in it (up to 400 MB).");
    let ext = source.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let stage = staging_dir();
    fs::create_dir_all(&stage).context("Could not prepare a temporary folder")?;
    let result = install_staged(source, &ext, &stage, mods_dir, allow_review);
    let _ = fs::remove_dir_all(&stage);
    result
}

fn install_staged(source: &Path, ext: &str, stage: &Path, mods_dir: &Path, allow_review: bool) -> Result<InstallOutcome> {
    let mut staged: Vec<(String, PathBuf)> = Vec::new();
    let mut ignored = Vec::new();
    match ext {
        "dll" => {
            let name = source.file_name().and_then(|n| n.to_str()).and_then(safe_mod_name).context("The file name has characters a mod name should not have. Rename it using letters, numbers, spaces, - or _ and try again.")?;
            let target = stage.join(&name);
            fs::copy(source, &target).context("Could not read the mod")?;
            staged.push((name, target));
        }
        "zip" => {
            let file = fs::File::open(source)?;
            let mut archive = zip::ZipArchive::new(file).context("That is not a valid zip file")?;
            ensure!(archive.len() <= 2000, "The zip has too many files to be a mod.");
            let mut total = 0u64;
            for index in 0..archive.len() {
                let mut entry = archive.by_index(index).context("The zip could not be read")?;
                if entry.is_dir() {
                    continue;
                }
                let raw = entry.name().to_owned();
                match safe_mod_name(&raw) {
                    Some(name) => {
                        ensure!(staged.len() < MAX_ZIP_FILES, "The zip holds more than {MAX_ZIP_FILES} mods.");
                        total += entry.size();
                        ensure!(total <= MAX_ZIP_TOTAL, "The zip is too large when unpacked.");
                        ensure!(!staged.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name)), "The zip holds two files named {name}.");
                        let target = stage.join(&name);
                        let mut out = fs::File::create(&target)?;
                        let mut limited = (&mut entry).take(MAX_SCAN);
                        std::io::copy(&mut limited, &mut out).context("Could not unpack a file")?;
                        out.flush()?;
                        staged.push((name, target));
                    }
                    None => ignored.push(raw),
                }
            }
            ensure!(!staged.is_empty(), "The zip has no .dll mods in it.");
        }
        _ => bail!("Choose a .dll file or a .zip with mods in it."),
    }

    let mut reports = Vec::new();
    for (name, path) in &staged {
        let mut report = scan_file(path)?;
        report.name = name.clone();
        reports.push(report);
    }
    let danger = reports.iter().any(|r| r.verdict == "danger");
    let review = reports.iter().any(|r| r.verdict == "review");
    if danger {
        return Ok(InstallOutcome { installed: Vec::new(), reports, ignored, blocked: true, needs_confirmation: false });
    }
    if review && !allow_review {
        return Ok(InstallOutcome { installed: Vec::new(), reports, ignored, blocked: false, needs_confirmation: true });
    }
    fs::create_dir_all(mods_dir).with_context(|| format!("Could not create {}", mods_dir.display()))?;
    for (name, _) in &staged {
        ensure!(!mods_dir.join(name).exists() && !mods_dir.join(format!("{name}.disabled")).exists(), "{name} is already installed. Remove the old one first.");
    }
    let mut installed = Vec::new();
    for (name, path) in &staged {
        let dest = mods_dir.join(name);
        let partial = mods_dir.join(format!("{name}.part"));
        fs::copy(path, &partial).with_context(|| format!("Could not write {}", partial.display()))?;
        fs::rename(&partial, &dest).context("Could not finish installing the mod")?;
        installed.push(name.clone());
    }
    Ok(InstallOutcome { installed, reports, ignored, blocked: false, needs_confirmation: false })
}

/// Move a mod out of every folder the game reads, under a name that cannot be loaded.
pub fn quarantine(path: &Path, base: &Path) -> Result<PathBuf> {
    let dir = base.join("quarantine");
    fs::create_dir_all(&dir)?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).context("Missing file name")?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let dest = dir.join(format!("{stamp}-{name}.quarantined"));
    if fs::rename(path, &dest).is_err() {
        fs::copy(path, &dest).context("Could not move the mod. Close the game first.")?;
        fs::remove_file(path).context("Could not remove the original. Close the game first.")?;
    }
    Ok(dest)
}

pub fn remove(path: &Path) -> Result<()> {
    fs::remove_file(path).with_context(|| format!("Could not remove {}. Close the game first.", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mod_names_are_checked() {
        assert_eq!(safe_mod_name("folder/My Mod-1.dll").as_deref(), Some("My Mod-1.dll"));
        assert_eq!(safe_mod_name("..\\..\\evil.dll").as_deref(), Some("evil.dll"));
        assert!(safe_mod_name("readme.txt").is_none());
        assert!(safe_mod_name("a;b.dll").is_none());
        assert!(safe_mod_name(".hidden.dll").is_none());
    }

    #[test]
    fn bad_text_is_flagged() {
        let mut f = Vec::new();
        text_findings("curl https://discord.com/api/webhooks/123", false, &mut f);
        assert_eq!(verdict_of(&f), "danger");
        let mut one = Vec::new();
        text_findings("embedded browser: discord, local storage, leveldb", false, &mut one);
        assert!(one.is_empty());
        let mut few = Vec::new();
        text_findings("google\\chrome\\user data\\default\\login data", false, &mut few);
        assert_eq!(verdict_of(&few), "review");
        let mut many = Vec::new();
        text_findings("chrome\\user data\\login data logins.json", true, &mut many);
        assert_eq!(verdict_of(&many), "danger");
        let mut quiet = Vec::new();
        text_findings("hello world, nothing to see", false, &mut quiet);
        assert!(quiet.is_empty());
    }

    #[test]
    fn not_a_program_is_flagged_as_dangerous() {
        let dir = std::env::temp_dir().join("poi-modscan-test");
        let _ = fs::create_dir_all(&dir);
        let fake = dir.join("fake.dll");
        fs::write(&fake, b"this is not a program at all").unwrap();
        let report = scan_file(&fake).unwrap();
        assert_eq!(report.verdict, "danger");
        let script = dir.join("run.bat");
        fs::write(&script, b"@echo off").unwrap();
        assert_eq!(scan_file(&script).unwrap().verdict, "danger");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn entropy_tells_random_from_text() {
        assert!(entropy(&[7u8; 1000]) < 0.1);
        let random: Vec<u8> = (0..65536u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
        assert!(entropy(&random) > 7.0);
    }

    #[test]
    fn pe_reader_survives_garbage() {
        assert!(parse_pe(b"MZ").is_none());
        let mut junk = vec![0u8; 4096];
        junk[0] = b'M';
        junk[1] = b'Z';
        junk[0x3c] = 0x80;
        assert!(parse_pe(&junk).is_none());
    }
}
