use crate::services::config_service::get_hugo_config;
use crate::types::config::SshConfig;
use anyhow::{Context, Result};
use im_not_notion::workspace::WorkspaceMatch;
use once_cell::sync::Lazy;
use ssh2::{Channel, Session, Sftp};
use std::{
    io::{Read, Write},
    net::{TcpStream, ToSocketAddrs},
    ops::{Deref, DerefMut},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    sync::Mutex,
    time::Duration,
};

const TCP_CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const ALIVE_CHECK_TIMEOUT_MS: u32 = 2000;

static SSH_CLIENT: Lazy<Mutex<Option<Session>>> = Lazy::new(|| Mutex::new(None));
static SFTP_CACHE: Lazy<Mutex<Option<Sftp>>> = Lazy::new(|| Mutex::new(None));
// 재연결 시 증가 — 이전 세션에서 대여된 SftpHandle이 죽은 Sftp를
// 캐시에 되돌려 넣는 것을 방지한다
static SSH_GENERATION: AtomicU64 = AtomicU64::new(0);

/// RAII wrapper: drop 시 SFTP 세션을 캐시에 반환 (같은 세션 세대일 때만)
pub struct SftpHandle(Option<Sftp>, u64);

impl Drop for SftpHandle {
    fn drop(&mut self) {
        if let Some(sftp) = self.0.take() {
            let mut cache = SFTP_CACHE.lock().unwrap_or_else(|p| p.into_inner());
            if self.1 == SSH_GENERATION.load(Ordering::SeqCst) {
                *cache = Some(sftp);
            }
        }
    }
}

impl Deref for SftpHandle {
    type Target = Sftp;
    fn deref(&self) -> &Sftp {
        self.0.as_ref().unwrap()
    }
}

impl DerefMut for SftpHandle {
    fn deref_mut(&mut self) -> &mut Sftp {
        self.0.as_mut().unwrap()
    }
}

/// 기존 세션이 살아있는지 빠르게 확인 (타임아웃 일시 적용)
fn is_session_alive(session: &Session) -> bool {
    if !session.authenticated() {
        return false;
    }
    session.set_timeout(ALIVE_CHECK_TIMEOUT_MS);
    let alive = session.channel_session().is_ok();
    session.set_timeout(0); // 원복: 무제한
    alive
}

pub fn disconnect_ssh() {
    SSH_GENERATION.fetch_add(1, Ordering::SeqCst);
    let previous = SSH_CLIENT.lock().unwrap_or_else(|p| p.into_inner()).take();
    if let Some(session) = &previous {
        session.set_timeout(ALIVE_CHECK_TIMEOUT_MS);
    }
    *SFTP_CACHE.lock().unwrap_or_else(|p| p.into_inner()) = None;
    if let Some(session) = previous {
        let _ = session.disconnect(None, "Workspace closed", None);
    }
}

// B54. A terminal needs a dedicated socket, but must resolve the same host,
// default port, and connection settings as its parent workspace.
pub(super) fn open_session(ssh_config: &SshConfig, timeout: Duration) -> Result<Session> {
    anyhow::ensure!(ssh_config.unreadable.is_none(), "SSH 비밀번호를 다시 입력하세요.");
    let mut session = Session::new().context("Failed to create SSH session")?;
    let port = if ssh_config.port.trim().is_empty() {
        "22"
    } else {
        ssh_config.port.trim()
    };
    let addr = format!("{}:{}", ssh_config.host.trim(), port);
    let sock_addr = addr
        .to_socket_addrs()
        .context("Failed to resolve SSH address")?
        .next()
        .context("No address found for SSH host")?;
    let tcp = TcpStream::connect_timeout(&sock_addr, timeout)
        .context("Failed to connect to SSH server (timeout)")?;
    session.set_timeout(15_000);
    session.set_tcp_stream(tcp);
    session
        .handshake()
        .context("Failed to perform SSH handshake")?;
    // NAT 타임아웃/무단절 링크 감지용 keepalive
    session.set_keepalive(true, 30);

    if !ssh_config.password.is_empty() {
        session
            .userauth_password(&ssh_config.username, &ssh_config.password)
            .context("Failed to authenticate with password")?;
    }

    Ok(session)
}

pub fn connect_ssh_with_config(ssh_config: &SshConfig) -> Result<()> {
    let session = open_session(ssh_config, TCP_CONNECT_TIMEOUT)?;
    use_session(session);
    Ok(())
}

// B68. A preview may become active only after the previous workspace has closed.
pub(super) fn use_session(session: Session) {
    // A retry may be adopting a clone of the very same preview connection.
    SSH_GENERATION.fetch_add(1, Ordering::SeqCst);
    *SFTP_CACHE.lock().unwrap_or_else(|p| p.into_inner()) = None;
    session.set_timeout(0);
    *SSH_CLIENT.lock().unwrap_or_else(|p| p.into_inner()) = Some(session);
}

/// SSH 세션이 살아있는지 확인
pub fn is_ssh_connected() -> bool {
    let client = SSH_CLIENT.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(ref session) = *client {
        is_session_alive(session)
    } else {
        false
    }
}

pub fn get_channel_session() -> Result<Channel> {
    let channel = SSH_CLIENT
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .context("SSH session not initialized")?
        .channel_session()
        .context("Failed to open SSH channel session")?;
    Ok(channel)
}

pub fn get_sftp_session() -> Result<SftpHandle> {
    let generation = SSH_GENERATION.load(Ordering::SeqCst);
    // 캐시에서 꺼내기
    let cached = SFTP_CACHE.lock().unwrap_or_else(|p| p.into_inner()).take();
    if let Some(sftp) = cached {
        // 살아있는지 간단 확인
        if sftp.stat(Path::new(".")).is_ok() {
            return Ok(SftpHandle(Some(sftp), generation));
        }
    }
    Ok(SftpHandle(Some(workspace_sftp()?), generation))
}

// CMS-05. A workspace keeps its own channel on the session selected in server settings.
pub fn workspace_session() -> Result<Session> {
    SSH_CLIENT
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .cloned()
        .context("SSH session not initialized")
}

pub fn workspace_sftp() -> Result<Sftp> {
    let sftp = SSH_CLIENT
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .context("SSH session not initialized")?
        .sftp()
        .context("Failed to open SFTP session")?;
    Ok(sftp)
}

/// SSH 서버의 홈 디렉토리 경로를 가져옴
pub fn get_server_home_path() -> Result<String> {
    let mut channel = get_channel_session()?;
    let output = execute_ssh_command(&mut channel, "echo $HOME")?;
    Ok(output.trim().to_string())
}

/// 원격 명령 실행 + exit code 확인. 비0 종료를 stderr와 함께 에러로 전파한다.
/// (grep/pkill처럼 비0 종료가 정상인 명령에는 execute_ssh_command를 사용)
pub fn execute_ssh_command_checked(channel: &mut Channel, command: &str) -> Result<String> {
    channel
        .exec(command)
        .context("Failed to execute SSH command")?;

    read_checked(channel)
}

fn read_checked(channel: &mut Channel) -> Result<String> {
    let mut stdout = String::new();
    channel
        .read_to_string(&mut stdout)
        .context("Failed to read from SSH stdout")?;

    let mut stderr = String::new();
    channel
        .stderr()
        .read_to_string(&mut stderr)
        .context("Failed to read from SSH stderr")?;

    channel
        .wait_close()
        .context("Failed to close SSH channel")?;
    let exit_status = channel
        .exit_status()
        .context("Failed to get SSH exit status")?;
    if exit_status != 0 {
        return Err(anyhow::anyhow!(
            "Remote command failed (exit {}): {}",
            exit_status,
            stderr.trim()
        ));
    }
    Ok(stdout)
}

pub fn execute_ssh_command(channel: &mut Channel, command: &str) -> Result<String> {
    channel
        .exec(command)
        .context("Failed to execute SSH command")?;

    let mut stdout = String::new();
    channel
        .read_to_string(&mut stdout)
        .context("Failed to read from SSH stdout")?;

    let mut stderr = String::new();
    channel
        .stderr()
        .read_to_string(&mut stderr)
        .context("Failed to read from SSH stderr")?;

    if !stderr.is_empty() {
        eprintln!("run_command stderr: {}", stderr);
    }

    Ok(stdout)
}

// ── Content Search ──

use crate::utils::shell::quote as shell_escape;

/// Search Hugo content (both public + hidden) via SSH grep.
///
/// tags가 있으면 front matter의 tags 줄 기준으로 파일을 한정한다.
/// match_all=true면 모든 태그 보유(AND), false면 하나라도 보유(OR).
/// query가 함께 있으면 그 파일들 안에서만 본문 전문 검색을 수행한다.
pub fn search_content(
    query: &str,
    tags: &[String],
    match_all: bool,
) -> Result<Vec<WorkspaceMatch>> {
    let query = query.trim();
    let tags: Vec<&str> = tags
        .iter()
        .map(|t| t.trim())
        .filter(|t| !t.is_empty())
        .collect();
    if query.is_empty() && tags.is_empty() {
        return Ok(Vec::new());
    }

    let hugo = get_hugo_config()?;
    let mut channel = get_channel_session()?;

    let content_dir = shell_escape(&format!("{}/content", hugo.base_path));
    let cmd = if tags.is_empty() {
        format!(
            "grep -rn --include='*.md' -F -- {} {} 2>/dev/null || true",
            shell_escape(query),
            content_dir
        )
    } else {
        // front matter 블록의 tags 줄만 추출 후, 태그별 grep 체인으로 AND 필터
        let mut tag_filter = format!(
            "find {} -name '*.md' -exec awk 'FNR==1{{fm=0}} FNR==1&&/^(---|\\+\\+\\+)/{{fm=1;next}} fm&&/^(---|\\+\\+\\+)/{{fm=0;nextfile}} fm&&/^tags[[:space:]]*[:=]/{{print FILENAME\":\"FNR\":\"$0}}' {{}} + 2>/dev/null",
            content_dir
        );
        // 매칭은 "경로:줄번호:tags키"를 제거한 태그 내용에만 수행한다 —
        // 라인 전체에 grep을 걸면 경로에 태그 문자열이 포함된 파일이 오탐된다.
        let joined = tags.join("\n");
        let mode = if match_all { "and" } else { "or" };
        tag_filter.push_str(&format!(
            " | awk -v ts={} -v mode={} 'BEGIN{{n=split(ts,T,\"\\n\")}} {{ line=$0; sub(/^[^:]*:[0-9]*:/,\"\",line); sub(/^[[:space:]]*tags[[:space:]]*[:=]/,\"\",line); l=tolower(line); if(mode==\"and\"){{ok=1; for(i=1;i<=n;i++) if(!index(l,tolower(T[i]))){{ok=0;break}}}} else {{ok=0; for(i=1;i<=n;i++) if(index(l,tolower(T[i]))){{ok=1;break}}}} if(ok) print }}'",
            shell_escape(&joined),
            mode
        ));
        if query.is_empty() {
            // 태그만: tags 줄 자체를 결과로 반환
            format!("{} || true", tag_filter)
        } else {
            // 태그로 파일을 좁힌 뒤 그 안에서 본문 검색
            format!(
                "{} | cut -d: -f1 | sort -u | xargs -r -d '\\n' grep -Hn -F -- {} 2>/dev/null || true",
                tag_filter,
                shell_escape(query)
            )
        }
    };

    let output = execute_ssh_command(&mut channel, &cmd)?;
    let prefix = format!("{}/content", hugo.base_path);
    let hidden_prefix = format!("/{}", hugo.hidden_path);
    let results = parse_grep_output(&output, &prefix, &hidden_prefix);
    Ok(results)
}

/// Parse grep -rn output lines into WorkspaceMatch vec.
/// Each line: `/abs/path/content/blog/post/_index.md:12:matched text`
fn parse_grep_output(output: &str, prefix: &str, hidden_prefix: &str) -> Vec<WorkspaceMatch> {
    let mut results = Vec::new();
    for line in output.lines() {
        // Split at first two colons: path:linenum:text
        let Some((path, rest)) = line.split_once(':') else {
            continue;
        };
        let Some((num_str, text)) = rest.split_once(':') else {
            continue;
        };
        let Ok(line_num) = num_str.parse::<u32>() else {
            continue;
        };

        // Strip base prefix to get relative path like "/blog/post/_index.md"
        // or "/{hidden_path}/blog/post/_index.md" for hidden files
        let rel = if let Some(stripped) = path.strip_prefix(prefix) {
            stripped.to_string()
        } else {
            path.to_string()
        };

        // Detect hidden files and strip hidden_path prefix
        // B46. An empty hidden path must not mark every public result as hidden.
        let hidden = rel
            .strip_prefix(hidden_prefix)
            .and_then(|path| path.strip_prefix('/'));
        let file_path = hidden
            .unwrap_or_else(|| rel.trim_start_matches('/'))
            .to_owned();
        let is_hidden = hidden.is_some();

        results.push(WorkspaceMatch {
            file_path,
            line_num,
            line_text: text.trim().to_string(),
            is_hidden,
            is_draft: false,
            lock: None, // B83. This legacy search path is Hugo only.
        });
    }
    results
}

// B70. Fixed, bundled programs receive a single serialized argument. No remote
// script files or editor configuration are written by this transport.
pub(super) fn run_python(
    script: &'static str,
    args: &serde_json::Value,
    timeout_ms: u32,
) -> Result<String> {
    use crate::utils::shell::quote;
    let cmd = format!(
        "python3 -I -c {} {}",
        quote(script),
        quote(&args.to_string())
    );
    run_channel(timeout_ms, |channel| {
        execute_ssh_command_checked(channel, &cmd)
    })
}

// B74. Keep IP filters and workspace details off the process command line.
pub(super) fn run_python_input(
    script: &'static str,
    args: &serde_json::Value,
    timeout_ms: u32,
) -> Result<String> {
    let cmd = format!(
        "python3 -I -X utf8 -c {}",
        crate::utils::shell::quote(script)
    );
    run_channel(timeout_ms, |channel| {
        channel.exec(&cmd)?;
        channel.write_all(&serde_json::to_vec(args)?)?;
        channel.send_eof()?;
        read_checked(channel)
    })
}

fn run_channel(
    timeout_ms: u32,
    action: impl FnOnce(&mut Channel) -> Result<String>,
) -> Result<String> {
    let session = workspace_session()?;
    let previous = session.timeout();
    session.set_timeout(timeout_ms);
    let result = session
        .channel_session()
        .map_err(anyhow::Error::from)
        .and_then(|mut channel| action(&mut channel));
    session.set_timeout(previous);
    result
}

#[cfg(test)]
mod tests {
    use super::parse_grep_output;

    // B85. The shipped Windows client must work with an SSH server offering
    // only modern elliptic-curve key exchange and hybrid algorithms.
    #[cfg(all(windows, target_env = "msvc"))]
    #[test]
    fn b85_windows_ssh_supports_ecdh() {
        let session = ssh2::Session::new().unwrap();
        let methods = session.supported_algs(ssh2::MethodType::Kex).unwrap();
        assert!(methods.contains(&"ecdh-sha2-nistp256"), "{methods:?}");
    }

    // B46. Hidden folders match whole path components. Legacy servers may have none.
    #[test]
    fn search_paths_are_relative_and_keep_their_visibility() {
        let input = "/site/content/blog/a.md:1:A\n/site/content/private/blog/b.md:3:B\n/site/content/private-notes/a.md:4:C";
        let all_public = parse_grep_output(input, "/site/content", "/");
        assert_eq!(all_public.len(), 3);
        assert!(all_public.iter().all(|m| !m.is_hidden));
        let results = parse_grep_output(input, "/site/content", "/private");
        assert_eq!(results[0].file_path, "blog/a.md");
        assert_eq!(results[1].file_path, "blog/b.md");
        assert!(results[1].is_hidden);
        assert_eq!(results[1].line_num, 3);
        assert!(!results[2].is_hidden);
        assert_eq!(results[2].file_path, "private-notes/a.md");
    }
}
