<script lang="ts">
  import { Channel } from "@tauri-apps/api/core";
  import { session } from "../workspace/session";
  import { onDestroy, onMount, tick } from "svelte";
  import { addToast } from "../stores";
  import { darkTheme } from "../theme";
  import { Terminal } from "@xterm/xterm";
  import { FitAddon } from "@xterm/addon-fit";
  import { TerminalInputController } from "./terminal/TerminalInputController";
  import "@xterm/xterm/css/xterm.css";

  export let active: boolean;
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
    if (!active || !started || !termContainer.contains(e.target as Node)) return;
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
    if (!termContainer || !active || terminal) return;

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
        closeTerminal();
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
      addToast("터미널에 연결하지 못했습니다.");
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

  // B67. Switching tabs only hides the terminal. Closing the tab releases the PTY.
  $: if (active) {
    tick().then(() => {
      if (!active || !termContainer?.isConnected) return;
      if (!terminal) startTerminal();
      else { fitAddon?.fit(); terminal.focus(); }
    });
  }

  onMount(() => {
    const observer = new ResizeObserver(() => {
      if (active && termContainer.clientWidth && termContainer.clientHeight) fitAddon?.fit();
    });
    observer.observe(termContainer);
    return () => observer.disconnect();
  });

  onDestroy(stopTerminal);
</script>

<svelte:window on:keydown={handleTerminalKey} />

<div bind:this={termContainer} class="terminal-container"></div>

<style>
  .terminal-container { min-height:0; flex:1; padding:9px 4px 6px 12px; background:var(--terminal-bg); }
  .terminal-container :global(.xterm) { height:100%; }
</style>
