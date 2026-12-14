<script lang="ts">
  import Popup from "../component/Popup.svelte";
  import { Channel } from "@tauri-apps/api/core";
  import { session } from "../workspace/session";
  import { onDestroy, tick } from "svelte";
  import { addToast } from "../stores";
  import { darkTheme } from "../theme";
  import { Terminal } from "@xterm/xterm";
  import { FitAddon } from "@xterm/addon-fit";
  import { TerminalInputController } from "./terminal/TerminalInputController";
  import "@xterm/xterm/css/xterm.css";

  export let show: boolean;
  export let closeTerminal: () => void;

  const pty = session().tools.terminal;
  let termContainer: HTMLDivElement;
  let terminal: Terminal | null = null;
  let fitAddon: FitAddon | null = null;
  let inputController: TerminalInputController | null = null;
  let started = false;
  let fontSize = 14;

  // B50. Refresh the xterm palette even if the OS changes while the terminal is open.
  function terminalColors() {
    const cs = getComputedStyle(document.documentElement);
    return {
      background: cs.getPropertyValue("--terminal-bg").trim(),
      foreground: cs.getPropertyValue("--terminal-fg").trim(),
      cursor: cs.getPropertyValue("--terminal-cursor").trim(),
      selectionBackground: cs.getPropertyValue("--selection").trim(),
    };
  }

  const stopTheme = darkTheme.subscribe(() => {
    if (terminal) terminal.options.theme = terminalColors();
  });
  onDestroy(stopTheme);

  function changeFontSize(delta: number) {
    fontSize = Math.max(8, Math.min(32, fontSize + delta));
    if (terminal) {
      terminal.options.fontSize = fontSize;
      fitAddon?.fit();
    }
  }

  function handleTerminalKey(e: KeyboardEvent) {
    if (!show || !started) return;
    if (e.ctrlKey && (e.key === "=" || e.key === "+")) {
      e.preventDefault();
      changeFontSize(1);
    } else if (e.ctrlKey && e.key === "-") {
      e.preventDefault();
      changeFontSize(-1);
    } else if (e.ctrlKey && e.key === "0") {
      e.preventDefault();
      changeFontSize(14 - fontSize);
    }
  }

  async function startTerminal() {
    if (started || terminal) return; // 이전 인스턴스가 남아있으면 중복 생성 금지
    await tick();
    if (!termContainer || !show || terminal) return;

    const screen = new Terminal({
      cursorBlink: true,
      fontSize: 14,
      fontFamily: "'D2Coding', 'Menlo', 'Monaco', 'Courier New', monospace",
      theme: terminalColors(),
    });

    terminal = screen;
    fitAddon = new FitAddon();
    terminal.loadAddon(fitAddon);
    terminal.open(termContainer);
    fitAddon.fit();
    terminal.focus();

    inputController = new TerminalInputController(terminal, (data: string) => {
      return started && screen === terminal ? pty.write(data) : Promise.resolve();
    });
    inputController.attach();

    const { cols, rows } = terminal;

    const onEvent = new Channel<string>();
    onEvent.onmessage = (data: string) => {
      if (terminal !== screen) return;
      if (data === "\x00__PTY_CLOSED__") {
        stopTerminal();
        if (show) closeTerminal();
        return;
      }
      inputController?.handleOutput(data);
      terminal?.write(data);
    };

    try {
      await pty.start(cols, rows, onEvent);
      if (terminal !== screen) return;
      started = true;
    } catch (e) {
      if (terminal !== screen) return;
      terminal.write(`\r\nError: ${e}\r\n`);
      addToast("Failed to connect terminal.");
      return;
    }

    terminal.onResize(({ cols, rows }: { cols: number; rows: number }) => {
      pty.resize(cols, rows).catch((e: unknown) => {
        console.error("resize_pty_cmd error:", e);
      });
    });
  }

  function stopTerminal() {
    if (terminal) {
      pty.stop().catch((e: unknown) => {
        console.error("stop_pty_cmd error:", e);
      });
    }
    inputController?.dispose();
    inputController = null;
    terminal?.dispose();
    terminal = null;
    fitAddon = null;
    started = false;
  }

  /** 닫기 버튼: Ctrl+D(EOF) 전송 → 정상 종료 시도 → 폴백으로 강제 종료 */
  function handleCloseBtn() {
    const closing = terminal;
    if (started) {
      pty.write("\x04").catch(() => {});
      // 셸이 EOF로 종료하면 __PTY_CLOSED__ 시그널이 와서 자동 정리됨.
      // 1초 안에 종료 안 되면 (vim 등) 강제 종료.
      setTimeout(() => {
        if (terminal !== closing) return;
        if (started) stopTerminal();
        if (show) closeTerminal();
      }, 1000);
    } else {
      closeTerminal();
    }
  }

  $: if (show) {
    startTerminal();
  } else {
    // started 여부와 무관하게 정리 — 시작 실패 시에도 xterm 인스턴스가
    // 컨테이너에 남아 재오픈 때 중첩 생성되는 것을 방지
    stopTerminal();
  }

  function handleResize() {
    fitAddon?.fit();
  }

  onDestroy(() => {
    stopTerminal();
  });
</script>

<svelte:window on:resize={handleResize} on:keydown={handleTerminalKey} />

<div class="terminal-popup">
  <Popup {show} closePopup={handleCloseBtn} showCloseBtn={true}>
    <h3>터미널</h3>
    <div bind:this={termContainer} class="terminal-container"></div>
  </Popup>
</div>

<style>
  h3 {
    padding: 6px 8px;
    font-size: 13px;
    font-weight: 600;
    border-bottom: 1px solid var(--border-color);
  }
  .terminal-container {
    width: 100%;
    height: 60vh;
    padding-left: 0.5rem;
  }

  :global(.terminal-popup .popup-content) {
    max-width: 56rem;
    max-height: 90vh;
    padding: 0.5rem !important;
  }
</style>
