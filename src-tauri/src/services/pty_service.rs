use crate::types::config::SshConfig;
use anyhow::{Context, Result};
use once_cell::sync::Lazy;
use ssh2::Session;
use std::io::{Read, Write};
use std::sync::mpsc;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

const TCP_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const IO_LOOP_SLEEP: Duration = Duration::from_millis(1);

/// I/O 스레드로 보내는 메시지
enum PtyMsg {
    Write(Vec<u8>),
    Resize { cols: u32, rows: u32 },
    Stop,
}

/// 외부에서 I/O 스레드를 제어하는 핸들
struct PtyHandle {
    owner: String,
    tx: mpsc::Sender<PtyMsg>,
    io_thread: Option<thread::JoinHandle<()>>,
}

static PTY_HANDLE: Lazy<Mutex<Option<PtyHandle>>> = Lazy::new(|| Mutex::new(None));

/// PTY 세션 시작
/// on_output: I/O 스레드에서 읽은 데이터를 전달하는 콜백. false 반환 시 루프 종료.
pub fn start_pty(
    owner: String,
    ssh: &SshConfig,
    cols: u32,
    rows: u32,
    on_output: Box<dyn Fn(String) -> bool + Send>,
) -> Result<()> {
    // 기존 PTY가 있으면 먼저 정리
    stop_pty(None)?;

    let session = super::ssh_service::open_session(ssh, TCP_CONNECT_TIMEOUT)?;

    // PTY 할당 + 쉘 시작
    let mut channel = session
        .channel_session()
        .context("Failed to open PTY channel")?;
    channel
        .request_pty("xterm-256color", None, Some((cols, rows, 0, 0)))
        .context("Failed to request PTY")?;
    channel.shell().context("Failed to start shell")?;

    // 비블로킹 전환
    session.set_blocking(false);

    // mpsc 채널 생성
    let (tx, rx) = mpsc::channel::<PtyMsg>();

    // 단일 I/O 스레드 — SSH 채널을 독점 소유
    let io_thread = thread::spawn(move || {
        io_loop(session, channel, rx, on_output);
    });

    *PTY_HANDLE.lock().unwrap_or_else(|p| p.into_inner()) = Some(PtyHandle {
        owner,
        tx,
        io_thread: Some(io_thread),
    });

    Ok(())
}

/// 단일 I/O 이벤트 루프 — SSH 채널을 이 스레드만 접근
fn io_loop(
    session: Session,
    mut channel: ssh2::Channel,
    rx: mpsc::Receiver<PtyMsg>,
    on_output: Box<dyn Fn(String) -> bool + Send>,
) {
    let mut read_buf = [0u8; 16384];
    let mut utf8_leftover = Vec::with_capacity(4);
    let mut pending_write: Vec<u8> = Vec::new();

    loop {
        let mut had_activity = false;

        // 1) 메시지 drain — 큐의 모든 메시지를 한 번에 소비
        let mut should_stop = false;
        loop {
            match rx.try_recv() {
                Ok(PtyMsg::Write(data)) => {
                    pending_write.extend_from_slice(&data);
                    had_activity = true;
                }
                Ok(PtyMsg::Resize { cols, rows }) => {
                    if let Err(e) = channel.request_pty_size(cols, rows, None, None) {
                        if e.code() == ssh2::ErrorCode::Session(-37) {
                            thread::sleep(Duration::from_millis(5));
                            let _ = channel.request_pty_size(cols, rows, None, None);
                        }
                    }
                    had_activity = true;
                }
                Ok(PtyMsg::Stop) => {
                    should_stop = true;
                    break;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    should_stop = true;
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => break,
            }
        }
        if should_stop {
            break;
        }

        // 2) 쓰기 — pending 데이터를 non-blocking으로 한 번만 시도
        if !pending_write.is_empty() {
            match channel.write(&pending_write) {
                Ok(n) => {
                    pending_write.drain(..n);
                    let _ = channel.flush();
                    had_activity = true;
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    // 다음 루프에서 재시도 — 블록하지 않음
                }
                Err(_) => break, // fatal error
            }
        }

        // 3) 읽기 (non-blocking)
        if channel.eof() {
            break;
        }

        match channel.read(&mut read_buf) {
            Ok(n) if n > 0 => {
                had_activity = true;

                // UTF-8 경계 처리
                let mut combined;
                let data: &[u8] = if utf8_leftover.is_empty() {
                    &read_buf[..n]
                } else {
                    combined = std::mem::take(&mut utf8_leftover);
                    combined.extend_from_slice(&read_buf[..n]);
                    &combined
                };

                let (valid_end, trail_start) = find_utf8_boundary(data);

                if valid_end > 0 {
                    let text = String::from_utf8_lossy(&data[..valid_end]).to_string();
                    if !on_output(text) {
                        break; // 프론트엔드 채널 닫힘
                    }
                }

                // 남은 불완전 바이트 보관
                if trail_start < data.len() {
                    utf8_leftover.extend_from_slice(&data[trail_start..]);
                }
            }
            Ok(_) => {} // 0바이트 — 데이터 없음
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {} // 대기 중
            Err(_) => break, // fatal error
        }

        // 4) idle일 때만 sleep — 활동이 있으면 즉시 다음 루프
        // (쓰기가 WouldBlock으로 막힌 상태도 idle로 취급해야 한다 —
        //  pending_write만 보면 원격 윈도우가 풀릴 때까지 busy-spin이 된다)
        if !had_activity {
            thread::sleep(IO_LOOP_SLEEP);
        }
    }

    // 셸 종료 시그널을 프론트엔드에 전송
    let _ = on_output("\x00__PTY_CLOSED__".to_string());

    // 정리
    session.set_timeout(2_000);
    session.set_blocking(true);
    let _ = channel.close();
    let _ = session.disconnect(None, "PTY closed", None);
}

/// UTF-8 멀티바이트 경계를 찾아서 (유효한 끝 위치, trailing 시작 위치) 반환
fn find_utf8_boundary(data: &[u8]) -> (usize, usize) {
    if data.is_empty() {
        return (0, 0);
    }

    let len = data.len();

    for i in 1..=3.min(len) {
        let pos = len - i;
        let byte = data[pos];

        if byte < 0x80 {
            return (len, len);
        }

        let expected_len = if byte & 0xE0 == 0xC0 {
            2
        } else if byte & 0xF0 == 0xE0 {
            3
        } else if byte & 0xF8 == 0xF0 {
            4
        } else {
            continue;
        };

        let available = len - pos;
        if available < expected_len {
            return (pos, pos);
        } else {
            return (len, len);
        }
    }

    (len, len)
}

// B54. Never let input from an old window reach a replacement connection.
fn send(owner: &str, message: PtyMsg) -> Result<()> {
    let guard = PTY_HANDLE.lock().unwrap_or_else(|p| p.into_inner());
    let handle = guard
        .as_ref()
        .filter(|h| h.owner == owner)
        .context("PTY not started")?;
    handle
        .tx
        .send(message)
        .map_err(|_| anyhow::anyhow!("PTY I/O thread closed"))
}

pub fn write_pty(owner: &str, data: &[u8]) -> Result<()> {
    send(owner, PtyMsg::Write(data.to_vec()))
}

pub fn resize_pty(owner: &str, cols: u32, rows: u32) -> Result<()> {
    send(owner, PtyMsg::Resize { cols, rows })
}

/// PTY 세션 종료
pub fn stop_pty(owner: Option<&str>) -> Result<()> {
    let mut guard = PTY_HANDLE.lock().unwrap_or_else(|p| p.into_inner());
    if let (Some(id), Some(handle)) = (owner, guard.as_ref()) {
        if handle.owner != id {
            return Ok(());
        }
    }
    if let Some(mut handle) = guard.take() {
        // Stop 메시지 전송 (이미 닫혔을 수 있으므로 에러 무시)
        let _ = handle.tx.send(PtyMsg::Stop);
        // I/O 스레드 종료 대기
        if let Some(thread) = handle.io_thread.take() {
            drop(guard); // 락 해제 후 join
            let _ = thread.join();
            return Ok(());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b54_old_terminal_callbacks_cannot_reach_the_next_workspace() -> Result<()> {
        let (tx, rx) = mpsc::channel();
        *PTY_HANDLE.lock().unwrap() = Some(PtyHandle {
            owner: "current".into(),
            tx,
            io_thread: None,
        });
        assert!(write_pty("old", b"a").is_err());
        assert!(resize_pty("old", 100, 40).is_err());
        stop_pty(Some("old"))?;
        assert!(rx.try_recv().is_err());
        write_pty("current", b"b")?;
        resize_pty("current", 90, 50)?;
        stop_pty(Some("current"))?;
        assert!(matches!(rx.try_recv(), Ok(PtyMsg::Write(text)) if text == b"b"));
        assert!(matches!(
            rx.try_recv(),
            Ok(PtyMsg::Resize { cols: 90, rows: 50 })
        ));
        assert!(matches!(rx.try_recv(), Ok(PtyMsg::Stop)));
        assert!(write_pty("current", b"c").is_err());
        Ok(())
    }
}
