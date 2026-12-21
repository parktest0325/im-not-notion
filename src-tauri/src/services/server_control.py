"""B70. SSH side of the two fixed server controls. No files are installed."""
import json
import os
from pathlib import Path
import re
import signal
import socket
import stat
import subprocess
import sys
import time


def preview(control, engine, operation):
    with socket.socket(socket.AF_UNIX) as client:
        client.settimeout(45)
        client.connect(str(control))
        client.sendall(f"{operation} {engine}".encode("ascii"))
        message = client.recv(96).decode("ascii").strip()
    if message == "validation_failed":
        raise ValueError("사이트 검증에 실패했습니다. 기존 서버는 유지됩니다.")
    if not message:
        raise ValueError("미리보기 실행기에서 재시작을 지원하지 않습니다. preview.py를 업데이트하세요.")
    if not re.fullmatch(r"running [0-9]+", message):
        raise ValueError("미리보기 서버를 시작하지 못했습니다. 설정과 포트를 확인하세요.")
    return message


def managed(root, unit, operation):
    if not re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9_@.-]{0,190}\.service", unit):
        raise ValueError("사용자 서비스 이름을 확인하세요.")
    def systemctl(*args):
        result = subprocess.run(["systemctl", "--user", *args, "--", unit],
                                capture_output=True, text=True, timeout=35)
        if result.returncode:
            raise ValueError("systemd 사용자 서비스를 확인하세요. " + unit)
        return result.stdout.strip()
    working = systemctl("show", "--property=WorkingDirectory", "--value")
    if not working or not os.path.isabs(working) or Path(working).resolve() != root:
        raise ValueError("서비스의 WorkingDirectory와 서버 실행 폴더가 다릅니다.")
    if operation == "restart":
        systemctl("restart")
    systemctl("is-active", "--quiet")
    return "running " + unit


def active_command(proc, root, engine, binary, config):
    # Legacy, unmanaged Linux servers must match the owner, executable, working
    # directory and engine subcommand. A Hugo build or an innk check never matches.
    try:
        if proc.stat().st_uid != os.getuid() or (proc / "cwd").resolve(strict=True) != root:
            return None
        exe = (proc / "exe").resolve(strict=True)
        if binary and "/" in binary:
            if (root / binary).resolve(strict=True) != exe:
                return None
        elif exe.name != (binary or engine):
            return None
        raw = (proc / "cmdline").read_bytes().rstrip(b"\0").split(b"\0")
        argv = [os.fsdecode(arg) for arg in raw]
        if engine == "hugo":
            if argv[1:2] != ["server"] or any(a in ("--source", "-s") or a.startswith("--source=") for a in argv):
                return None
        else:
            args = argv[2:] if argv[1:2] == ["serve"] else argv[1:]
            if args and (len(args) != 2 or args[0] != "--config"):
                return None
            if (root / (args[1] if args else "config.toml")).resolve() != (root / config).resolve():
                return None
        return [str(exe), *argv[1:]]
    except (OSError, RuntimeError, ValueError):
        return None


def unmanaged(root, engine, binary, config, operation):
    if not Path("/proc/self").is_dir():
        raise ValueError("서비스 이름 또는 INN 미리보기 실행기를 설정하세요.")
    found = []
    for proc in Path("/proc").iterdir():
        if proc.name.isdecimal():
            args = active_command(proc, root, engine, binary, config)
            if args:
                found.append((proc, args))
    if len(found) != 1:
        raise ValueError("실행 중인 서버를 하나로 확인할 수 없습니다. 서버 폴더와 사용자 서비스를 확인하세요.")
    proc, args = found[0]
    if operation == "status":
        return "running " + proc.name
    if ".service" in (proc / "cgroup").read_text(errors="ignore").split("/")[-1]:
        raise ValueError("서비스로 실행 중입니다. 사이트에서 사용자 서비스 이름을 지정하세요.")
    check = ([args[0], "check", "--config", config] if engine == "innk"
             else [args[0], "--renderToMemory", "--noBuildLock"])
    if subprocess.run(check, cwd=root, timeout=20, stdin=subprocess.DEVNULL,
                      stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode:
        raise ValueError("사이트 검증에 실패했습니다. 기존 서버는 유지됩니다.")
    # An exact process handle avoids signalling a reused pid while validating content.
    if not hasattr(os, "pidfd_open") or not hasattr(signal, "pidfd_send_signal"):
        raise ValueError("이 환경에서는 사용자 서비스 또는 미리보기 실행기를 사용하세요.")
    import select
    fd = os.pidfd_open(int(proc.name))
    try:
        if active_command(proc, root, engine, binary, config) != args:
            raise ValueError("실행 중인 서버가 변경되었습니다.")
        signal.pidfd_send_signal(fd, signal.SIGTERM)
        if not select.select([fd], [], [], 10)[0]:
            raise ValueError("서버 종료를 기다리는 중입니다. 잠시 후 상태를 확인하세요.")
    finally:
        os.close(fd)
    child = subprocess.Popen(args, cwd=root, start_new_session=True, stdin=subprocess.DEVNULL,
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(0.35)
    if child.poll() is not None:
        raise ValueError("다시 실행하지 못했습니다. 서버 폴더와 포트를 확인하세요.")
    return "running " + str(child.pid)


def control(options):
    engine, operation = options["engine"], options["operation"]
    if engine not in ("hugo", "innk") or operation not in ("status", "restart"):
        raise ValueError("서버 종류와 작업을 확인하세요.")
    root = Path(options["root"]).resolve(strict=True)
    if root == Path("/") or not root.is_dir():
        raise ValueError("서버 실행 폴더를 확인하세요.")
    if options["unit"]:
        return managed(root, options["unit"], operation)
    # B91. A native innk supervisor belongs to this site even when its folder
    # has a custom name. B70 preview launchers can still manage both engines.
    native = root / ".innk.sock"
    if engine == "innk" and native.is_socket():
        sock = native
    elif root.name == engine and (root.parent / ".preview.sock").is_socket():
        sock = root.parent / ".preview.sock"
    else:
        return unmanaged(root, engine, options["binary"], options["config"], operation)
    info = sock.lstat()
    if info.st_uid != os.getuid() or not stat.S_ISSOCK(info.st_mode):
        raise ValueError("서버 실행기의 소유자를 확인하세요.")
    return preview(sock, engine, operation)


if __name__ == "__main__":
    try:
        print(control(json.loads(sys.argv[1])))
    except ValueError as error:
        sys.exit(str(error))
    except (OSError, subprocess.SubprocessError):
        sys.exit("서버 실행 경로, 권한 또는 제어 응답을 확인하세요.")
