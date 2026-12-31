use serde_json::Value;
use std::time::Duration;

pub const GITHUB_OWNER: &str = "Alx16546";
pub const GITHUB_REPO: &str = "winux";
pub const GITHUB_RELEASES_LATEST_API: &str =
    "https://api.github.com/repos/Alx16546/winux/releases/latest";
pub const GITHUB_RELEASES_LIST_API: &str =
    "https://api.github.com/repos/Alx16546/winux/releases?per_page=5";
pub const GITHUB_RELEASES_WEB_URL: &str = "https://github.com/Alx16546/winux/releases";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const CURRENT_DISPLAY_VERSION: &str = concat!("alpha ", env!("CARGO_PKG_VERSION"));

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub display_version: String,
    pub release_name: String,
    pub html_url: String,
    pub asset_name: Option<String>,
    pub download_url: Option<String>,
    pub asset_size_bytes: Option<u64>,
    pub notes_summary: String,
    pub published_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    UpToDate {
        latest_tag: String,
        checked_at: String,
    },
    UpdateAvailable(ReleaseInfo),
    Installing {
        version: String,
        stage: String,
    },
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallOutcome {
    RestartToApply,
    ExtractedManual(String),
}

/// Parses a SemVer tuple `(major, minor, patch)` from tags or titles such as
/// `"1.3.6"`, `"v1.3.6"`, `"alpha 1.3.7"`, `"Winux alpha 1.4.0"`, `"v1.3.7-beta.1"`, or `"1.4"`.
pub fn parse_semver_tuple(raw: &str) -> Option<(u64, u64, u64)> {
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'.' {
            continue;
        }
        let major = raw[start..i].parse::<u64>().ok()?;
        i += 1;
        let minor_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == minor_start {
            continue;
        }
        let minor = raw[minor_start..i].parse::<u64>().ok()?;
        let patch = if i < bytes.len() && bytes[i] == b'.' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 {
                raw[i + 1..j].parse::<u64>().ok()?
            } else {
                0
            }
        } else {
            0
        };
        return Some((major, minor, patch));
    }
    None
}

/// Returns true strictly when `candidate` represents a higher SemVer than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver_tuple(current), parse_semver_tuple(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

/// Formats a GitHub tag or version string as `"alpha X.Y.Z"`.
pub fn format_display_version(raw: &str) -> String {
    if let Some((maj, min, pat)) = parse_semver_tuple(raw) {
        return format!("alpha {maj}.{min}.{pat}");
    }
    let cleaned = raw.trim().trim_start_matches(['v', 'V']);
    if cleaned.is_empty() {
        CURRENT_DISPLAY_VERSION.to_string()
    } else if cleaned.to_ascii_lowercase().starts_with("alpha ") {
        cleaned.to_string()
    } else {
        format!("alpha {cleaned}")
    }
}

/// Validates that a URL points strictly to the `Alx16546/winux` GitHub repository
/// or GitHub's official release asset CDN hosts.
pub fn is_trusted_github_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed.chars().any(|c| {
            c.is_control()
                || c.is_whitespace()
                || matches!(c, '\'' | '"' | '`' | '\\' | '<' | '>')
        })
    {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower == "https://github.com/alx16546/winux"
        || lower.starts_with("https://github.com/alx16546/winux/")
        || lower.starts_with("https://objects.githubusercontent.com/")
        || lower.starts_with("https://release-assets.githubusercontent.com/")
}

/// Strips Markdown headings/markers from GitHub release notes into a concise 1-line summary.
pub fn summarize_release_notes(body: &str, max_chars: usize) -> String {
    let limit = max_chars.max(24);
    let mut picked = String::new();
    for line in body.lines() {
        let mut s = line.trim();
        if s.is_empty() || s.starts_with('#') || s.starts_with('>') || s.starts_with("```") {
            continue;
        }
        s = s
            .trim_start_matches(['-', '*', '+'])
            .trim_start_matches(|c: char| c.is_whitespace());
        if s.is_empty() {
            continue;
        }
        let cleaned: String = s
            .chars()
            .filter(|&c| !matches!(c, '*' | '`' | '_'))
            .collect();
        let cleaned = cleaned.trim();
        if cleaned.is_empty() {
            continue;
        }
        let lower = cleaned.to_ascii_lowercase();
        if lower.starts_with("descarga únicamente") || lower.starts_with("descarga unicamente") {
            continue;
        }
        picked = cleaned.to_string();
        break;
    }
    if picked.is_empty() {
        return "Nueva versión publicada en GitHub (Alx16546/winux).".to_string();
    }
    let chars: Vec<char> = picked.chars().collect();
    if chars.len() > limit {
        let mut out: String = chars.into_iter().take(limit.saturating_sub(1)).collect();
        out.push('…');
        out
    } else {
        picked
    }
}

fn parse_single_release(obj: &serde_json::Map<String, Value>) -> Option<ReleaseInfo> {
    if obj.get("draft").and_then(Value::as_bool).unwrap_or(false) {
        return None;
    }
    let tag_name = obj.get("tag_name").and_then(Value::as_str)?.trim();
    if tag_name.is_empty() {
        return None;
    }
    let html_url = obj.get("html_url").and_then(Value::as_str)?.trim();
    if !is_trusted_github_url(html_url) {
        return None;
    }

    let release_name = obj
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(tag_name)
        .to_string();

    let mut chosen_win_zip: Option<(String, String, Option<u64>)> = None;
    let mut chosen_any_zip: Option<(String, String, Option<u64>)> = None;
    if let Some(assets) = obj.get("assets").and_then(Value::as_array) {
        for asset in assets {
            let Some(aobj) = asset.as_object() else {
                continue;
            };
            let Some(name) = aobj.get("name").and_then(Value::as_str).map(str::trim) else {
                continue;
            };
            let lower = name.to_ascii_lowercase();
            if !lower.ends_with(".zip") {
                continue;
            }
            let Some(url) = aobj
                .get("browser_download_url")
                .and_then(Value::as_str)
                .map(str::trim)
            else {
                continue;
            };
            if !is_trusted_github_url(url) {
                continue;
            }
            let size = aobj.get("size").and_then(Value::as_u64);
            let candidate = (name.to_string(), url.to_string(), size);
            if lower.contains("windows") && chosen_win_zip.is_none() {
                chosen_win_zip = Some(candidate);
            } else if chosen_any_zip.is_none() {
                chosen_any_zip = Some(candidate);
            }
        }
    }

    let (asset_name, download_url, asset_size_bytes) = match chosen_win_zip.or(chosen_any_zip) {
        Some((n, u, sz)) => (Some(n), Some(u), sz),
        None => (None, None, None),
    };

    let body = obj.get("body").and_then(Value::as_str).unwrap_or("");
    let published_at = obj
        .get("published_at")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    Some(ReleaseInfo {
        tag_name: tag_name.to_string(),
        display_version: format_display_version(tag_name),
        release_name,
        html_url: html_url.to_string(),
        asset_name,
        download_url,
        asset_size_bytes,
        notes_summary: summarize_release_notes(body, 140),
        published_at,
    })
}

/// Parses either a single GitHub release object (`/releases/latest`) or an array (`/releases`).
/// Ignores draft releases and selects the highest SemVer release when given an array.
pub fn parse_release_json(value: &Value) -> Option<ReleaseInfo> {
    match value {
        Value::Object(map) => parse_single_release(map),
        Value::Array(items) => {
            let mut best: Option<ReleaseInfo> = None;
            let mut best_ver: Option<(u64, u64, u64)> = None;
            for item in items {
                let Some(map) = item.as_object() else {
                    continue;
                };
                let Some(info) = parse_single_release(map) else {
                    continue;
                };
                let ver = parse_semver_tuple(&info.tag_name);
                let replace = match (&best, best_ver, ver) {
                    (None, _, _) => true,
                    (Some(_), Some(bv), Some(cv)) => cv > bv,
                    (Some(_), None, Some(_)) => true,
                    _ => false,
                };
                if replace {
                    best_ver = ver;
                    best = Some(info);
                }
            }
            best
        }
        _ => None,
    }
}

/// Compares a parsed GitHub release against `current_version`.
pub fn evaluate_release(
    current_version: &str,
    release: ReleaseInfo,
    checked_at: String,
) -> UpdateStatus {
    if is_newer_version(current_version, &release.tag_name) {
        UpdateStatus::UpdateAvailable(release)
    } else {
        UpdateStatus::UpToDate {
            latest_tag: release.display_version,
            checked_at,
        }
    }
}

/// Builds the Windows `HKCU\...\Run` command line with `--autostart` and optional `--minimized`.
pub fn build_startup_command(exe_path: &str, start_minimized: bool) -> String {
    if start_minimized {
        format!("\"{exe_path}\" --autostart --minimized")
    } else {
        format!("\"{exe_path}\" --autostart")
    }
}

#[cfg(any(test, target_os = "windows"))]
fn escape_cmd_percent(s: &str) -> String {
    s.replace('%', "%%")
}

/// Generates a CRLF Windows batch script that waits for `pid` to exit, replaces `Winux.exe`
/// (and optional `LEEME.txt`), relaunches Winux, and cleans up `temp_dir`.
pub fn build_windows_update_script(
    pid: u32,
    new_exe: &str,
    target_exe: &str,
    new_leeme: Option<&str>,
    target_leeme: Option<&str>,
    temp_dir: &str,
) -> String {
    #[cfg(not(any(test, target_os = "windows")))]
    fn escape_cmd_percent(s: &str) -> String {
        s.replace('%', "%%")
    }

    let n_exe = escape_cmd_percent(new_exe);
    let t_exe = escape_cmd_percent(target_exe);
    let t_dir = escape_cmd_percent(temp_dir);

    let mut script = String::new();
    script.push_str("@echo off\r\n");
    script.push_str("chcp 65001 >nul\r\n");
    script.push_str("setlocal\r\n");
    script.push_str(&format!("set \"PID={pid}\"\r\n"));
    script.push_str("set /a TRIES=0\r\n");
    script.push_str(":wait_loop\r\n");
    script.push_str("tasklist /FI \"PID eq %PID%\" 2>NUL | find /I \"%PID%\" >NUL\r\n");
    script.push_str("if not errorlevel 1 (\r\n");
    script.push_str("    set /a TRIES+=1\r\n");
    script.push_str("    if %TRIES% GEQ 40 goto do_copy\r\n");
    script.push_str("    ping -n 2 127.0.0.1 >nul\r\n");
    script.push_str("    goto wait_loop\r\n");
    script.push_str(")\r\n");
    script.push_str(":do_copy\r\n");
    script.push_str("set /a CTRIES=0\r\n");
    script.push_str(":copy_loop\r\n");
    script.push_str(&format!("copy /Y \"{n_exe}\" \"{t_exe}\" >nul 2>&1\r\n"));
    script.push_str("if errorlevel 1 (\r\n");
    script.push_str("    set /a CTRIES+=1\r\n");
    script.push_str("    if %CTRIES% GEQ 12 goto finish\r\n");
    script.push_str("    ping -n 2 127.0.0.1 >nul\r\n");
    script.push_str("    goto copy_loop\r\n");
    script.push_str(")\r\n");
    if let (Some(nl), Some(tl)) = (new_leeme, target_leeme) {
        let nl_esc = escape_cmd_percent(nl);
        let tl_esc = escape_cmd_percent(tl);
        script.push_str(&format!("if exist \"{nl_esc}\" copy /Y \"{nl_esc}\" \"{tl_esc}\" >nul 2>&1\r\n"));
    }
    script.push_str(":finish\r\n");
    script.push_str(&format!("start \"\" \"{t_exe}\"\r\n"));
    script.push_str(&format!("rmdir /S /Q \"{t_dir}\" >nul 2>&1\r\n"));
    script.push_str("endlocal\r\n");
    script
}

#[cfg(target_os = "windows")]
fn system_curl_path() -> std::path::PathBuf {
    if let Some(root) = std::env::var_os("SystemRoot") {
        let p = std::path::PathBuf::from(root)
            .join("System32")
            .join("curl.exe");
        if p.exists() {
            return p;
        }
    }
    std::path::PathBuf::from("curl.exe")
}

#[cfg(target_os = "windows")]
fn ps_escape(s: &str) -> String {
    s.replace('\'', "''")
}

fn fetch_url_text(url: &str) -> Result<String, String> {
    let ua = format!("Winux-Updater/{CURRENT_VERSION}");

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;

        let curl_out = Command::new(system_curl_path())
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "-fsSL",
                "--connect-timeout",
                "8",
                "--max-time",
                "15",
                "-H",
                "Accept: application/vnd.github+json",
                "-H",
                &format!("User-Agent: {ua}"),
                url,
            ])
            .output();
        if let Ok(out) = curl_out
            && out.status.success()
        {
            return String::from_utf8(out.stdout)
                .map_err(|e| format!("Respuesta no válida UTF-8: {e}"));
        }

        let ps_url = ps_escape(url);
        let ps_ua = ps_escape(&ua);
        let script = format!(
            "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
             (Invoke-WebRequest -UseBasicParsing -TimeoutSec 15 \
             -Headers @{{ 'Accept'='application/vnd.github+json'; 'User-Agent'='{ps_ua}' }} \
             -Uri '{ps_url}').Content"
        );
        let ps_out = Command::new("powershell.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &script,
            ])
            .output()
            .map_err(|e| format!("No se pudo consultar GitHub: {e}"))?;
        if ps_out.status.success() {
            return String::from_utf8(ps_out.stdout)
                .map_err(|e| format!("Respuesta UTF-8 inválida: {e}"));
        }
        let stderr = String::from_utf8_lossy(&ps_out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "Sin conexión con GitHub o límite de API alcanzado.".to_string()
        } else {
            stderr
        });
    }

    #[cfg(not(target_os = "windows"))]
    {
        use std::process::Command;

        let out = Command::new("curl")
            .args([
                "-fsSL",
                "--connect-timeout",
                "8",
                "--max-time",
                "15",
                "-H",
                "Accept: application/vnd.github+json",
                "-H",
                &format!("User-Agent: {ua}"),
                url,
            ])
            .output()
            .map_err(|e| format!("No se pudo ejecutar curl: {e}"))?;
        if out.status.success() {
            String::from_utf8(out.stdout).map_err(|e| format!("Respuesta no válida UTF-8: {e}"))
        } else {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(if stderr.is_empty() {
                "No se pudo conectar con GitHub (curl).".to_string()
            } else {
                stderr
            })
        }
    }
}

fn fetch_latest_release_once() -> Result<ReleaseInfo, String> {
    let mut last_err = String::new();
    for api_url in [GITHUB_RELEASES_LATEST_API, GITHUB_RELEASES_LIST_API] {
        match fetch_url_text(api_url) {
            Ok(body) => {
                if let Ok(val) = serde_json::from_str::<Value>(&body)
                    && let Some(info) = parse_release_json(&val)
                {
                    return Ok(info);
                }
                last_err = "GitHub respondió sin releases publicados válidos.".to_string();
            }
            Err(e) => {
                last_err = e;
            }
        }
    }
    Err(last_err)
}

/// Queries `Alx16546/winux` on GitHub for a newer release.
/// When `autostart_retry` is true, waits briefly for network initialization at Windows login.
pub fn check_github_update(autostart_retry: bool) -> UpdateStatus {
    if autostart_retry {
        std::thread::sleep(Duration::from_secs(3));
    }
    let delays: &[u64] = if autostart_retry { &[0, 8, 20] } else { &[0, 3] };

    let mut last_err = "No se pudo verificar actualizaciones.".to_string();
    for &delay_secs in delays {
        if delay_secs > 0 {
            std::thread::sleep(Duration::from_secs(delay_secs));
        }
        match fetch_latest_release_once() {
            Ok(info) => {
                let checked_at = chrono::Local::now().format("%H:%M").to_string();
                return evaluate_release(CURRENT_VERSION, info, checked_at);
            }
            Err(e) => {
                last_err = e;
            }
        }
    }
    UpdateStatus::Error(last_err)
}

#[cfg(target_os = "windows")]
fn find_extracted_exe(root: &std::path::Path) -> Option<(std::path::PathBuf, Option<std::path::PathBuf>)> {
    let direct = root.join("Winux.exe");
    if direct.is_file() {
        let leeme = root.join("LEEME.txt");
        return Some((direct, leeme.is_file().then_some(leeme)));
    }
    let entries = std::fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let nested = path.join("Winux.exe");
            if nested.is_file() {
                let leeme = path.join("LEEME.txt");
                return Some((nested, leeme.is_file().then_some(leeme)));
            }
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn sanitize_tag_for_path(tag: &str) -> String {
    let out: String = tag
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .take(24)
        .collect();
    if out.is_empty() {
        "latest".to_string()
    } else {
        out
    }
}

/// Downloads, validates, extracts, and launches a detached Windows replacement script for `info`.
pub fn install_windows_update<F: FnMut(String)>(
    info: &ReleaseInfo,
    mut on_stage: F,
) -> Result<InstallOutcome, String> {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = info;
        on_stage("Solo Windows".to_string());
        Err("La instalación automática solo está disponible en Windows.".to_string())
    }

    #[cfg(target_os = "windows")]
    {
        use std::io::Read;
        use std::os::windows::process::CommandExt;
        use std::process::Command;

        let download_url = info
            .download_url
            .as_deref()
            .ok_or_else(|| "El release no incluye un archivo ZIP para Windows.".to_string())?;
        if !is_trusted_github_url(download_url) {
            return Err("URL de descarga no confiable.".to_string());
        }

        let safe_tag = sanitize_tag_for_path(&info.tag_name);
        let temp_dir = std::env::temp_dir().join(format!("winux_update_{safe_tag}"));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir)
            .map_err(|e| format!("No se pudo crear carpeta temporal: {e}"))?;

        let zip_path = temp_dir.join("update.zip");
        let extract_dir = temp_dir.join("extracted");
        let ua = format!("Winux-Updater/{CURRENT_VERSION}");

        on_stage("Descargando paquete desde GitHub...".to_string());
        let zip_str = zip_path.to_string_lossy().to_string();
        let curl_ok = Command::new(system_curl_path())
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "-fsSL",
                "--connect-timeout",
                "10",
                "--max-time",
                "180",
                "-H",
                &format!("User-Agent: {ua}"),
                "-o",
                &zip_str,
                download_url,
            ])
            .status()
            .is_ok_and(|s| s.success());

        if !curl_ok {
            let ps_url = ps_escape(download_url);
            let ps_zip = ps_escape(&zip_str);
            let ps_ua = ps_escape(&ua);
            let dl_script = format!(
                "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
                 Invoke-WebRequest -UseBasicParsing -TimeoutSec 180 \
                 -Headers @{{ 'User-Agent'='{ps_ua}' }} -Uri '{ps_url}' -OutFile '{ps_zip}'"
            );
            let status = Command::new("powershell.exe")
                .creation_flags(CREATE_NO_WINDOW)
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    &dl_script,
                ])
                .status()
                .map_err(|e| format!("Error al descargar actualización: {e}"))?;
            if !status.success() {
                return Err("No se pudo descargar el ZIP desde GitHub.".to_string());
            }
        }

        on_stage("Extrayendo archivos...".to_string());
        let ps_zip = ps_escape(&zip_str);
        let ps_ext = ps_escape(&extract_dir.to_string_lossy());
        let ext_script = format!(
            "Expand-Archive -LiteralPath '{ps_zip}' -DestinationPath '{ps_ext}' -Force"
        );
        let ext_status = Command::new("powershell.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &ext_script,
            ])
            .status()
            .map_err(|e| format!("No se pudo extraer el ZIP: {e}"))?;
        if !ext_status.success() {
            return Err("Falló la extracción del archivo ZIP descargado.".to_string());
        }

        on_stage("Verificando Winux.exe...".to_string());
        let (new_exe, new_leeme) = find_extracted_exe(&extract_dir)
            .ok_or_else(|| "El ZIP descargado no contiene Winux.exe.".to_string())?;
        let meta = std::fs::metadata(&new_exe)
            .map_err(|e| format!("No se pudo leer Winux.exe descargado: {e}"))?;
        if meta.len() < 500_000 {
            return Err("El ejecutable descargado está incompleto o es demasiado pequeño.".to_string());
        }
        let mut magic = [0u8; 2];
        std::fs::File::open(&new_exe)
            .and_then(|mut f| f.read_exact(&mut magic))
            .map_err(|e| format!("No se pudo validar cabecera PE: {e}"))?;
        if &magic != b"MZ" {
            return Err("El ejecutable descargado no tiene una cabecera Windows PE válida.".to_string());
        }

        let target_exe = std::env::current_exe()
            .map_err(|e| format!("No se pudo determinar la ruta de Winux.exe: {e}"))?;
        let target_dir = target_exe
            .parent()
            .ok_or_else(|| "No se pudo determinar la carpeta de instalación.".to_string())?;

        // Probe whether the current installation directory is writable.
        let probe_path = target_dir.join(".winux_write_probe");
        let writable = std::fs::write(&probe_path, b"ok").is_ok();
        let _ = std::fs::remove_file(&probe_path);
        if !writable {
            return Ok(InstallOutcome::ExtractedManual(
                extract_dir.to_string_lossy().to_string(),
            ));
        }

        on_stage("Preparando reinicio para aplicar actualización...".to_string());
        let target_leeme = target_dir.join("LEEME.txt");
        let new_exe_str = new_exe.to_string_lossy().to_string();
        let target_exe_str = target_exe.to_string_lossy().to_string();
        let new_leeme_str = new_leeme.as_ref().map(|p| p.to_string_lossy().to_string());
        let target_leeme_str = new_leeme
            .as_ref()
            .map(|_| target_leeme.to_string_lossy().to_string());
        let temp_dir_str = temp_dir.to_string_lossy().to_string();

        let script = build_windows_update_script(
            std::process::id(),
            &new_exe_str,
            &target_exe_str,
            new_leeme_str.as_deref(),
            target_leeme_str.as_deref(),
            &temp_dir_str,
        );
        let script_path = temp_dir.join("apply_update.cmd");
        std::fs::write(&script_path, script.as_bytes())
            .map_err(|e| format!("No se pudo escribir script de actualización: {e}"))?;

        Command::new("cmd.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["/C", &script_path.to_string_lossy()])
            .spawn()
            .map_err(|e| format!("No se pudo iniciar el instalador: {e}"))?;

        Ok(InstallOutcome::RestartToApply)
    }
}
