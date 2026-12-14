use crate::services::ssh_service::{execute_ssh_command, execute_ssh_command_checked};
use crate::utils::shell::quote as shq;
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;
use typeshare::typeshare;

// B68. Quick Setup always targets the connection being edited.
fn setup_session() -> Result<ssh2::Session> {
    let (session, config) = super::config_service::preview::connection()?;
    anyhow::ensure!(
        config.engine == crate::types::config::cms_config::SiteEngine::Hugo,
        "사이트 설정에서 Hugo를 저장한 뒤 다시 여세요."
    );
    Ok(session)
}

fn get_server_home_path() -> Result<String> {
    Ok(run_ssh_checked("echo $HOME")?.trim().to_owned())
}

/// channel 생성 + 명령 실행을 한 줄로 처리 (비0 종료가 정상인 확인용 명령)
fn run_ssh(cmd: &str) -> Result<String> {
    let mut channel = setup_session()?.channel_session()?;
    execute_ssh_command(&mut channel, cmd)
}

/// channel 생성 + 명령 실행 + exit code 확인 (변경 작업용)
fn run_ssh_checked(cmd: &str) -> Result<String> {
    let mut channel = setup_session()?.channel_session()?;
    execute_ssh_command_checked(&mut channel, cmd)
}

const GREEK_NAMES: [&str; 24] = [
    "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta", "iota", "kappa",
    "lambda", "mu", "nu", "xi", "omicron", "pi", "rho", "sigma", "tau", "upsilon", "phi", "chi",
    "psi", "omega",
];

#[typeshare]
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PrerequisiteResult {
    pub curl: bool,
    pub tar: bool,
    pub git: bool,
}

/// Check if curl, tar, git are available on the server
pub fn check_prerequisites() -> Result<PrerequisiteResult> {
    let curl_out = run_ssh("which curl")?;
    let tar_out = run_ssh("which tar")?;
    let git_out = run_ssh("which git")?;

    Ok(PrerequisiteResult {
        curl: !curl_out.trim().is_empty(),
        tar: !tar_out.trim().is_empty(),
        git: !git_out.trim().is_empty(),
    })
}

/// Check if hugo is installed on the server
/// Returns the path to hugo if found, None otherwise
pub fn check_hugo_installed() -> Result<Option<String>> {
    // Try `which hugo` first
    let which_out = run_ssh("which hugo")?;
    let which_trimmed = which_out.trim();
    if !which_trimmed.is_empty() && !which_trimmed.contains("not found") {
        return Ok(Some(which_trimmed.to_string()));
    }

    // Try ~/.local/bin/hugo
    let test_out = run_ssh("test -x ~/.local/bin/hugo && echo 'exists'")?;
    if test_out.trim() == "exists" {
        let home = get_server_home_path()?;
        return Ok(Some(format!("{}/.local/bin/hugo", home)));
    }

    Ok(None)
}

/// Detect server OS and architecture
/// Returns (os, arch) tuple e.g. ("Linux", "amd64")
pub fn detect_server_platform() -> Result<(String, String)> {
    let os = run_ssh("uname -s")?;
    let os = os.trim().to_string();

    let arch_raw = run_ssh("uname -m")?;
    let arch_raw = arch_raw.trim();

    let arch = match arch_raw {
        "x86_64" => "amd64".to_string(),
        "aarch64" | "arm64" => "arm64".to_string(),
        other => other.to_string(),
    };

    Ok((os, arch))
}

/// Get the latest Hugo version from GitHub API
pub fn get_latest_hugo_version() -> Result<String> {
    let output = run_ssh(
        "curl -sL https://api.github.com/repos/gohugoio/hugo/releases/latest | grep '\"tag_name\"' | head -1 | sed 's/.*\"v\\([^\"]*\\)\".*/\\1/'"
    )?;

    let version = output.trim().to_string();
    if version.is_empty() {
        bail!("Failed to get latest Hugo version from GitHub API");
    }

    Ok(version)
}

/// Install Hugo on the server
/// Returns the absolute path to the installed hugo binary
pub fn install_hugo(os: &str, arch: &str, version: &str) -> Result<String> {
    // URL 조립에 들어가는 값들 검증 (셸 명령 문자열에 삽입됨)
    let token_ok = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
    };
    if !token_ok(os) || !token_ok(arch) || !token_ok(version) {
        bail!("Invalid platform/version: {} {} {}", os, arch, version);
    }
    run_ssh_checked("mkdir -p ~/.local/bin")?;

    // Build download URL
    let platform = if os == "Darwin" {
        "darwin-universal".to_string()
    } else {
        format!("{}-{}", os.to_lowercase(), arch)
    };
    let url = format!(
        "https://github.com/gohugoio/hugo/releases/download/v{}/hugo_extended_{}_{}.tar.gz",
        version, version, platform
    );

    run_ssh_checked(&format!("curl -sL '{}' -o /tmp/hugo_extended.tar.gz", url))?;
    run_ssh_checked("tar -xzf /tmp/hugo_extended.tar.gz -C ~/.local/bin/ hugo")?;
    run_ssh("rm -f /tmp/hugo_extended.tar.gz")?;
    run_ssh_checked("chmod +x ~/.local/bin/hugo")?;

    // Verify
    let verify = run_ssh_checked("~/.local/bin/hugo version")?;
    if verify.trim().is_empty() {
        bail!("Hugo installation verification failed");
    }

    let home = get_server_home_path()?;
    Ok(format!("{}/.local/bin/hugo", home))
}

/// Generate a unique site name using Greek alphabet
/// Returns (name, full_path) tuple
pub fn generate_site_name() -> Result<(String, String)> {
    let home = get_server_home_path()?;

    let sftp = setup_session()?.sftp()?;

    // Try base Greek names first
    for name in &GREEK_NAMES {
        let full_path = format!("{}/{}", home, name);
        if sftp.stat(Path::new(&full_path)).is_err() {
            return Ok((name.to_string(), full_path));
        }
    }

    // Try Greek names with suffix -1, -2, ...
    for suffix in 1..100 {
        for name in &GREEK_NAMES {
            let suffixed = format!("{}-{}", name, suffix);
            let full_path = format!("{}/{}", home, suffixed);
            if sftp.stat(Path::new(&full_path)).is_err() {
                return Ok((suffixed, full_path));
            }
        }
    }

    bail!("Could not generate a unique site name")
}

/// Create a new Hugo site at the given path
pub fn create_hugo_site(hugo_cmd_path: &str, site_path: &str) -> Result<()> {
    run_ssh_checked(&format!(
        "{} new site {}",
        shq(hugo_cmd_path),
        shq(site_path)
    ))?;
    // Verify site was created
    let sftp = setup_session()?.sftp()?;
    if sftp.stat(Path::new(site_path)).is_err() {
        bail!(
            "Hugo site creation failed: directory not found at {}",
            site_path
        );
    }

    Ok(())
}

/// Initialize git repo in the site directory
pub fn git_init_site(site_path: &str) -> Result<()> {
    run_ssh_checked(&format!("cd {} && git init", shq(site_path)))?;
    Ok(())
}

/// Install a Hugo theme via git submodule
/// theme_url: git repo URL (e.g. "https://github.com/adityatelange/hugo-PaperMod.git")
/// site_path: Hugo site root path
/// Returns the theme directory name
pub fn install_theme(theme_url: &str, site_path: &str) -> Result<String> {
    // Extract theme name from URL: "https://github.com/user/hugo-PaperMod.git" -> "hugo-PaperMod"
    let theme_name = theme_url
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .rsplit('/')
        .next()
        .unwrap_or("theme")
        .to_string();

    // theme_name은 경로/설정 파일에 삽입되므로 안전한 문자만 허용
    if theme_name.is_empty()
        || !theme_name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
    {
        bail!("Invalid theme name derived from URL: {:?}", theme_name);
    }

    // git submodule add
    run_ssh_checked(&format!(
        "cd {} && git submodule add {} themes/{}",
        shq(site_path),
        shq(theme_url),
        theme_name
    ))?;
    // Verify theme directory exists
    let sftp = setup_session()?.sftp()?;
    let theme_path = format!("{}/themes/{}", site_path, theme_name);
    if sftp.stat(Path::new(&theme_path)).is_err() {
        bail!("Theme installation failed: {} not found", theme_path);
    }

    // Append theme to hugo.toml
    let config_path = format!("{}/hugo.toml", site_path);
    run_ssh_checked(&format!(
        "printf '\\ntheme = \"{}\"\\n' >> {}",
        theme_name,
        shq(&config_path)
    ))?;

    Ok(theme_name)
}

/// Validate that a path contains a Hugo project
/// Checks for hugo.toml, config.toml, hugo.yaml, config.yaml, hugo.json, config.json
pub fn validate_hugo_project(path: &str) -> Result<bool> {
    let sftp = setup_session()?.sftp()?;
    let config_files = [
        "hugo.toml",
        "config.toml",
        "hugo.yaml",
        "config.yaml",
        "hugo.json",
        "config.json",
    ];

    for config_file in &config_files {
        let full_path = format!("{}/{}", path, config_file);
        if sftp.stat(Path::new(&full_path)).is_ok() {
            return Ok(true);
        }
    }

    Ok(false)
}
