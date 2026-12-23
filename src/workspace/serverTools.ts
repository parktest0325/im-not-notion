// B54. The command ID always comes from the opened workspace. A delayed
// callback keeps its own ID even after the editor switches connections.
import { invoke, type Channel } from "@tauri-apps/api/core";
import type { ConflictItem, ConflictPolicy, FsEntry } from "../types/explorer";
import type { PluginInfo, PluginResult, VisitQuery, VisitReport } from "../types/generated";
import type { CommunityReport, CommunityAction } from "../community/types";
import type { Action as NotificationAction, Report as NotificationReport } from "../notifications/model";
import { describe } from "./api";

export function serverTools(id: string) {
  async function call<T = void>(name: string, args: Record<string, unknown> = {}): Promise<T> {
    try {
      return await invoke<T>(name, { ...args, id });
    } catch (error) {
      throw new Error(describe(error));
    }
  }

  // A user can close the window while SSH is still connecting, then immediately
  // open it again. Finish each start/stop in order, including failed starts.
  let lifecycle = Promise.resolve();
  function terminalChange(change: () => Promise<void>) {
    const result = lifecycle.then(change);
    lifecycle = result.catch(() => {});
    return result;
  }

  return {
    // B153. The server receives only a local pathname, never the browser address.
    prepareVisit: (path: string) => call<string>("prepare_site_visit", { path }),
    // B151. Fields containing secrets are write-only and belong to the current server.
    notifications: (action: NotificationAction) => call<NotificationReport | {sent: true}>("notification_settings", { action }),
    community: (action: CommunityAction) => call<CommunityReport>("community", { action }),
    // B74/B169. Map navigation never changes the table's filters.
    visitors: (query: VisitQuery, mapCountry?: string) => call<VisitReport>("visitor_report", { query, mapCountry }),
    visitFilters: (query?: VisitQuery) => call<VisitQuery | null>("visitor_filters", { query }),
    visitPost: (path: string, postId?: string) => call<string>("visitor_post", { path, postId }),
    terminal: {
      start: (cols: number, rows: number, onEvent: Channel<string>) =>
        terminalChange(() => call("start_pty_cmd", { cols, rows, onEvent })),
      write: (data: string) => call("write_pty_cmd", { data }),
      resize: (cols: number, rows: number) => call("resize_pty_cmd", { cols, rows }),
      stop: () => terminalChange(() => call("stop_pty_cmd")),
    },
    explorer: {
      home: () => call<string>("remote_home_dir"),
      list: (path: string) => call<FsEntry[]>("list_remote_dir", { path }),
      mkdir: (path: string) => call("mkdir_remote_path", { path }),
      move: (src: string, dst: string) => call("move_remote_path", { src, dst }),
      remove: (paths: string[]) => call("delete_remote_paths", { paths }),
      checkUpload: (localPaths: string[], remoteDir: string) =>
        call<ConflictItem[]>("check_upload_conflicts", { localPaths, remoteDir }),
      checkDownload: (remotePaths: string[], localDir: string) =>
        call<ConflictItem[]>("check_download_conflicts", { remotePaths, localDir }),
      upload: (localPaths: string[], remoteDir: string, policy: ConflictPolicy) =>
        call<string>("upload_to_remote", { localPaths, remoteDir, policy }),
      download: (remotePaths: string[], localDir: string, policy: ConflictPolicy) =>
        call<string>("download_to_local", { remotePaths, localDir, policy }),
    },
    plugins: {
      list: (localPath: string, compare: boolean) => call<PluginInfo[]>("list_plugins", { localPath, compare }),
      install: (localPath: string, name: string, syncKey: string) => call("install_plugin", { localPath, name, syncKey }),
      uninstall: (name: string) => call("uninstall_plugin", { name }),
      enable: (name: string) => call("enable_plugin", { name }),
      disable: (name: string) => call("disable_plugin", { name }),
      run: (name: string, input: string) => call<PluginResult>("run_plugin", { name, input }),
      pull: (localPath: string, name: string, syncKey: string) => call("pull_plugin", { localPath, name, syncKey }),
      crons: () => call<string[]>("list_registered_crons"),
      // B55. Read the schedule and entry from the installed manifest.
      register: (name: string, triggerId: string) => call("register_plugin_cron", { name, triggerId }),
      unregister: (name: string, triggerId: string) => call("unregister_plugin_cron", { name, triggerId }),
      download: (items: [string, string][]) =>
        call<({ Ok: null } | { Err: string })[]>("download_remote_files", { items }),
    },
    restart: () => call("restart_server"),
    checkServer: () => call<string>("check_server"),
  };
}
