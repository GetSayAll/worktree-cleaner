// The single place that knows whether the app is running in the desktop shell
// or in a browser preview.
//
// Everything the desktop offers sits behind an IPC call, and the browser has no
// counterpart: a preview can render every page, but it cannot pick a folder,
// read a repository, or move anything to the Trash. Declaring that difference
// once here keeps every view from probing for it, and keeps `invoke` out of the
// components.
//
// The Tauri packages are imported normally rather than lazily. Their module
// bodies only define functions — the host is not touched until one is called, and
// every entry point below checks `isDesktop()` first — so importing them in a
// browser is harmless. It is also required: the browser preview inlines the build
// into a single classic script, and a lazy import makes Vite emit a second chunk
// that such a page cannot load.

import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { homeDir as resolveHomeDir } from "@tauri-apps/api/path";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { openPath as openWithSystem, revealItemInDir } from "@tauri-apps/plugin-opener";

import type {
  ActivityAction,
  ActivityEvent,
  CleanupPlan,
  DetailArg,
  ExecutionOutcome,
  HistoryEntry,
  CacheSnapshot,
  ContainerPlan,
  ContainerSnapshot,
  GeneratedCacheSnapshot,
  ProjectSnapshot,
  ResultEntry,
  ScanOptions,
  SimulatorPlan,
  SimulatorSnapshot,
  ToolDataPlan,
  ToolDataSnapshot,
  VirtualMachinePlan,
  VirtualMachineSnapshot,
  WorkspaceSnapshot
} from "./types";

/** Whether a Tauri backend is reachable at all. */
export function isDesktop(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/**
 * The operating system the app is running on.
 *
 * The words for it are not the same on either one: the place a deleted directory
 * goes is the Trash on macOS and the Recycle Bin on Windows, and in Chinese 废纸篓
 * against 回收站. Saying both at once — "System Trash (macOS Trash / Windows Recycle
 * Bin)" — describes a feature rather than telling the reader where their own
 * directories go, so the interface says one thing, the right one.
 *
 * `other` covers a browser preview on a third system, and reads as the generic
 * noun rather than guessing.
 */
export type HostOs = "macos" | "windows" | "other";

/**
 * Read from the user agent rather than asked of the host.
 *
 * `navigator.userAgent` is deprecated in browsers, and `userAgentData` is not in
 * every engine a Tauri webview runs on, but the user agent is present in all of
 * them and this is a two-way choice, not a version. Reading it costs nothing and
 * fails to a safe answer: an unrecognised agent is `other`, which shows the
 * generic wording.
 */
export function hostOs(): HostOs {
  if (typeof navigator === "undefined") return "other";
  const agent = `${navigator.userAgent ?? ""} ${(navigator as { platform?: string }).platform ?? ""}`;
  if (/mac|iphone|ipad|darwin/i.test(agent)) return "macos";
  if (/win/i.test(agent)) return "windows";
  return "other";
}

/** Raised when a desktop-only action is attempted in a browser preview. */
export class DesktopOnlyError extends Error {
  constructor() {
    super("this action needs the desktop app");
    this.name = "DesktopOnlyError";
  }
}

async function invoke<T>(command: string, args: Record<string, unknown>): Promise<T> {
  if (!isDesktop()) throw new DesktopOnlyError();
  return tauriInvoke<T>(command, args);
}

// ---- scanning and executing -------------------------------------------------

/** Runs the real scan. */
export async function scanProject(
  path: string,
  options: ScanOptions
): Promise<ProjectSnapshot> {
  return invoke<ProjectSnapshot>("scan_project", { path, options });
}

/** Finds Git repositories below a selected developer root. */
export async function scanWorkspace(path: string): Promise<WorkspaceSnapshot> {
  return invoke<WorkspaceSnapshot>("scan_workspace", { path });
}

/** Runs the read-only system-cache inventory. */
export async function scanCaches(options: {
  per_dir_timeout_ms: number;
  recent_activity_days: number;
  whitelist: string[];
}): Promise<CacheSnapshot> {
  return invoke<CacheSnapshot>("scan_caches", {
    request: {
      per_dir_timeout_ms: options.per_dir_timeout_ms,
      recent_activity_days: options.recent_activity_days,
      whitelist: options.whitelist
    }
  });
}

/** Inventories `CACHEDIR.TAG` build roots below one selected folder. */
export async function scanGeneratedCaches(
  path: string,
  options: {
    per_dir_timeout_ms: number;
    recent_activity_days: number;
    whitelist: string[];
  }
): Promise<GeneratedCacheSnapshot> {
  return invoke<GeneratedCacheSnapshot>("scan_generated_caches", {
    path,
    request: {
      per_dir_timeout_ms: options.per_dir_timeout_ms,
      recent_activity_days: options.recent_activity_days,
      whitelist: options.whitelist
    }
  });
}

/** Runs the read-only macOS simulator inventory. */
export async function scanSimulators(options: {
  per_dir_timeout_ms: number;
  whitelist: string[];
}): Promise<SimulatorSnapshot> {
  return invoke<SimulatorSnapshot>("scan_simulators", {
    request: {
      per_dir_timeout_ms: options.per_dir_timeout_ms,
      whitelist: options.whitelist
    }
  });
}

/** Inventories one user-selected VM folder; the executor moves selected items to the Trash. */
export async function scanVirtualMachines(
  path: string,
  options: { per_dir_timeout_ms: number }
): Promise<VirtualMachineSnapshot> {
  return invoke<VirtualMachineSnapshot>("scan_virtual_machines", {
    path,
    request: { per_dir_timeout_ms: options.per_dir_timeout_ms }
  });
}

/** Moves explicitly selected VM items to the system Trash. */
export async function executeVirtualMachinePlan(
  plan: VirtualMachinePlan,
  snapshot: VirtualMachineSnapshot,
  options: ExecuteKnobs
): Promise<ExecutionOutcome> {
  return invoke<ExecutionOutcome>("execute_virtual_machine_plan", {
    request: {
      plan,
      snapshot,
      per_dir_timeout_ms: options.per_dir_timeout_ms,
      whitelist: options.whitelist,
      log_path: options.log_path
    }
  });
}

/** Removes explicitly selected stopped containers with docker rm. */
export async function executeContainerPlan(
  plan: ContainerPlan,
  options: { log_path: string | null }
): Promise<ExecutionOutcome> {
  return invoke<ExecutionOutcome>("execute_container_plan", {
    request: { plan, log_path: options.log_path }
  });
}

/** Reads Docker's aggregate report and individual container list. */
export async function scanContainers(): Promise<ContainerSnapshot> {
  return invoke<ContainerSnapshot>("scan_containers", {});
}

/** Inventories one user-selected tool data directory; the executor moves Safe tagged caches to the Trash. */
export async function scanToolData(
  path: string,
  options: { per_dir_timeout_ms: number; recent_activity_days: number; whitelist: string[] }
): Promise<ToolDataSnapshot> {
  return invoke<ToolDataSnapshot>("scan_tool_data", {
    path,
    request: {
      per_dir_timeout_ms: options.per_dir_timeout_ms,
      recent_activity_days: options.recent_activity_days,
      whitelist: options.whitelist
    }
  });
}

/** Moves explicitly selected tagged tool-data caches to the system Trash. */
export async function executeToolDataPlan(
  plan: ToolDataPlan,
  snapshot: ToolDataSnapshot,
  options: ExecuteKnobs
): Promise<ExecutionOutcome> {
  return invoke<ExecutionOutcome>("execute_tool_data_plan", {
    request: {
      plan,
      snapshot,
      per_dir_timeout_ms: options.per_dir_timeout_ms,
      recent_activity_days: options.recent_activity_days,
      whitelist: options.whitelist,
      log_path: options.log_path
    }
  });
}

/** Runs a confirmed simctl plan. This is permanent, not a Trash move. */
export async function executeSimulatorPlan(
  plan: SimulatorPlan,
  snapshot: SimulatorSnapshot,
  options: ExecuteKnobs
): Promise<ExecutionOutcome> {
  return invoke<ExecutionOutcome>("execute_simulator_plan", {
    request: {
      plan,
      snapshot,
      per_dir_timeout_ms: options.per_dir_timeout_ms,
      whitelist: options.whitelist,
      log_path: options.log_path
    }
  });
}

/** The executor's knobs, as the settings page holds them. */
export interface ExecuteKnobs {
  recent_activity_days: number;
  untracked_as_unsafe: boolean;
  whitelist: string[];
  /** Budget for one size measurement during the re-check, in milliseconds. */
  per_dir_timeout_ms: number;
  /** Budget for one Git command during the re-check, in milliseconds. */
  git_timeout_ms: number;
  /** `null` disables the audit log. */
  log_path: string | null;
}

/**
 * Runs a confirmed plan.
 *
 * The snapshot travels with the plan because the executor re-checks against it:
 * a plan that arrives without its scan result is refused rather than executed
 * blind (D11).
 */
export async function executePlan(
  plan: CleanupPlan,
  snapshot: ProjectSnapshot,
  options: ExecuteKnobs
): Promise<ExecutionOutcome> {
  return invoke<ExecutionOutcome>("execute_plan", {
    request: { plan, snapshot, ...options }
  });
}

/** Runs the separate system-cache plan. It never touches a project snapshot. */
export async function executeCachePlan(
  plan: CleanupPlan,
  snapshot: CacheSnapshot,
  options: ExecuteKnobs
): Promise<ExecutionOutcome> {
  return invoke<ExecutionOutcome>("execute_cache_plan", {
    request: { plan, snapshot, ...options }
  });
}

/** Runs the separate generated-build-cache plan. */
export async function executeGeneratedCachePlan(
  plan: CleanupPlan,
  snapshot: GeneratedCacheSnapshot,
  options: ExecuteKnobs
): Promise<ExecutionOutcome> {
  return invoke<ExecutionOutcome>("execute_generated_cache_plan", {
    request: { plan, snapshot, ...options }
  });
}

/**
 * Retires one whole clone.
 *
 * The snapshot is the eligibility evidence and the main-worktree “before” state.
 * The core removes any linked worktrees through Git, re-checks the main worktree,
 * and only then moves the clone to the system Trash.
 */
export async function retireClone(
  snapshot: ProjectSnapshot,
  options: ExecuteKnobs
): Promise<ExecutionOutcome> {
  return invoke<ExecutionOutcome>("retire_clone", {
    request: { snapshot, ...options }
  });
}

/**
 * Listens for one per-item result while the executor is still running.
 *
 * The listener is advisory: the final `execute_plan` answer still carries every
 * row, so a missed event changes an animation, not the result. The browser
 * preview has no executor and returns `null`.
 */
export async function onExecutionProgress(
  handler: (entry: ResultEntry) => void
): Promise<(() => void) | null> {
  if (!isDesktop()) return null;
  return listen<ResultEntry>("cleanup-progress", (event) => handler(event.payload));
}

// ---- the audit log ----------------------------------------------------------

/** Where the operation log lives, or `null` when the platform has no answer. */
export async function logPath(): Promise<string | null> {
  return invoke<string | null>("log_path", {});
}

/** The audit trail, oldest first. An unreadable or missing log is empty. */
export async function readHistory(): Promise<HistoryEntry[]> {
  return invoke<HistoryEntry[]>("read_history", {});
}

/** Empties the log, keeping the file itself. */
export async function clearLog(): Promise<void> {
  await invoke<void>("clear_log", {});
}

/**
 * Records one user action.
 *
 * Deliberately fire-and-forget: an activity log records what happened
 * afterwards and decides nothing, so a failure here must not surface as an error
 * on a page the reader was in the middle of. The file and its location are the
 * core's business, which is why this goes over IPC rather than to a file.
 */
export async function logActivity(
  action: ActivityAction,
  target: string,
  args: Record<string, DetailArg> = {}
): Promise<void> {
  if (!isDesktop()) return;
  await invoke<void>("log_activity", { action, target, args });
}

/** Reads the user-action log back, oldest first. */
export async function readActivity(): Promise<ActivityEvent[]> {
  if (!isDesktop()) return [];
  return invoke<ActivityEvent[]>("read_activity", {});
}

// ---- the CLI and agent skill ------------------------------------------------

/** Where the desktop app installed the `wtc` command. */
export interface CliInstallOutcome {
  path: string;
  directory: string;
  on_path: boolean;
}

/**
 * A stable code for a failed CLI install, plus the path the reason belongs to.
 * The copy lives in the message table, not in the host error.
 */
export type CliInstallFailure =
  | { code: "no_home" }
  | { code: "missing_binary"; path: string }
  | { code: "file_conflict"; path: string }
  | { code: "unavailable" }
  | { code: "io"; detail: string };

/** Installs the `wtc` command from the CLI bundled with the desktop app. */
export async function installCli(): Promise<CliInstallOutcome> {
  return invoke<CliInstallOutcome>("install_cli", {});
}

// ---- the operating system ---------------------------------------------------

/**
 * Opens the native folder picker.
 *
 * Returns the chosen path, or `null` when the user cancels — and also `null` in
 * a browser preview, where there is no picker to open; the caller is expected to
 * offer the text field as the other way in.
 */
export async function pickDirectory(title: string): Promise<string | null> {
  if (!isDesktop()) return null;
  const picked = await openDialog({ directory: true, multiple: false, title });
  return typeof picked === "string" ? picked : null;
}

/** Shows a path in Finder / Explorer, selecting it. */
export async function revealInFileManager(path: string): Promise<void> {
  if (!isDesktop()) return;
  await revealItemInDir(path);
}

/** Opens a file with whatever the system associates with it. */
export async function openPath(path: string): Promise<void> {
  if (!isDesktop()) return;
  await openWithSystem(path);
}

/**
 * Opens the system Trash / Recycle Bin.
 *
 * Each platform keeps it somewhere different, and there is no shared API for
 * "show me the Trash", so the location is derived from the user agent the webview
 * reports. A failure is swallowed: the caller has nothing better to offer than
 * the path it already shows.
 */
export async function openTrash(): Promise<void> {
  if (!isDesktop()) return;
  const agent = typeof navigator === "undefined" ? "" : navigator.userAgent;
  if (agent.includes("Windows")) {
    // The shell namespace, which Explorer resolves to the Recycle Bin.
    await openPath("shell:RecycleBinFolder");
    return;
  }
  const home = await homeDir();
  if (!home) return;
  const trash = agent.includes("Macintosh")
    ? `${home}/.Trash`
    : `${home}/.local/share/Trash/files`;
  await openPath(trash);
}

/**
 * The accent colour the operating system is using, as `#rrggbb`, or `null` where
 * there is nothing to ask.
 *
 * Only macOS answers: WebKit resolves both system-colour keywords to its default
 * blue whatever the user picked, so the host reads `NSColor.controlAccentColor`
 * and hands the value over. Windows needs no counterpart — Chromium honours the
 * `AccentColor` keyword in the stylesheet — and a browser preview has no host at
 * all, which keeps the accent the stylesheet declares.
 */
export async function systemAccent(): Promise<string | null> {
  if (!isDesktop()) return null;
  try {
    return await invoke<string | null>("system_accent", {});
  } catch {
    return null;
  }
}

/** The user's home directory, used to show `~` in paths. */
export async function homeDir(): Promise<string | null> {
  if (!isDesktop()) return null;
  try {
    return await resolveHomeDir();
  } catch {
    return null;
  }
}

/**
 * Calls `handler` with the paths of anything dropped on the window.
 *
 * Returns the unsubscribe function, or `null` in a browser preview, where the
 * page's own drag-and-drop handling is the only option.
 */
export async function onPathsDropped(
  handler: (paths: string[]) => void
): Promise<(() => void) | null> {
  if (!isDesktop()) return null;
  const unlisten = await getCurrentWebview().onDragDropEvent((event) => {
    if (event.payload.type === "drop" && event.payload.paths.length > 0) {
      handler(event.payload.paths);
    }
  });
  return unlisten;
}

/**
 * Replaces a leading home directory with `~`, for display only.
 *
 * The path that reaches the core is always the full one: the shell is the only
 * place that expands `~` back, and it does so before anything touches the file
 * system.
 */
export function withTilde(path: string, home: string | null): string {
  if (!home || !path.startsWith(home)) return path;
  return `~${path.slice(home.length)}`;
}
