import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { api, errorText, onJobDone, onJobOutput, type Cmd, type Defaults, type PythonEnv, type Tools } from "./api";

export type Theme = "system" | "dark" | "light";

export interface Settings {
  scanDirs: string[];
  scanHome: boolean;
  theme: Theme;
  defaultLocation: string;
  lastEnv: string | null;
  sidebarWidth: number;
}

const SETTINGS_KEY = "venv-manager.settings.v1";

function loadSettings(): Settings {
  const fallback: Settings = {
    scanDirs: [],
    scanHome: true,
    theme: "system",
    defaultLocation: "",
    lastEnv: null,
    sidebarWidth: 248,
  };
  try {
    return { ...fallback, ...JSON.parse(localStorage.getItem(SETTINGS_KEY) ?? "{}") };
  } catch {
    return fallback;
  }
}

export interface Toast {
  id: number;
  kind: "success" | "error" | "info";
  title: string;
  text?: string;
}

export interface LogEntry {
  id: number;
  kind: "title" | "stdout" | "stderr" | "cmd" | "error" | "ok" | "fail";
  text: string;
}

interface RunningJob {
  id: number;
  title: string;
  started: number;
  onDone?: (ok: boolean) => void;
}

let seq = 0;

class AppState {
  envs = $state<PythonEnv[]>([]);
  selectedId = $state<string | null>(null);
  selected = $derived(this.envs.find((e) => e.id === this.selectedId) ?? null);
  scanning = $state(false);
  scannedOnce = $state(false);
  tools = $state<Tools>({ uv: null, pyenv: null, conda: null });
  defaults = $state<Defaults | null>(null);
  settings = $state<Settings>(loadSettings());
  toasts = $state<Toast[]>([]);
  job = $state<RunningJob | null>(null);
  lastJob = $state<{ title: string; ok: boolean; cancelled: boolean; seconds: number } | null>(null);
  log = $state<LogEntry[]>([]);
  /** Bumped when packages of the selected env changed and should be reloaded. */
  packagesVersion = $state(0);
  /** Requested detail tab, so jobs can switch to the log. */
  tab = $state<"packages" | "activate" | "log">("packages");
  paletteOpen = $state(false);
  dialog = $state<null | "create" | "settings">(null);
  /** Set by context menus; EnvDetail opens its delete confirmation for this env id. */
  pendingDelete = $state<string | null>(null);

  async showInFolder(path: string) {
    try {
      await api.showInFolder(path);
    } catch (e) {
      this.toast("error", "Couldn't open the folder", errorText(e));
    }
  }

  async copy(text: string, what: string) {
    try {
      await writeText(text);
      this.toast("success", `${what} copied`);
    } catch (e) {
      this.toast("error", "Couldn't copy", errorText(e));
    }
  }

  async init() {
    $effect.root(() => {
      $effect(() => {
        localStorage.setItem(SETTINGS_KEY, JSON.stringify(this.settings));
      });
    });
    await onJobOutput((e) => {
      if (this.job?.id !== e.jobId) return;
      this.appendLog(e.stream, e.text);
    });
    await onJobDone((e) => {
      const job = this.job;
      if (job?.id !== e.jobId) return;
      const seconds = e.elapsedMs / 1000;
      this.log.push({
        id: ++seq,
        kind: e.ok ? "ok" : "fail",
        text: e.ok ? `Done in ${seconds.toFixed(1)} s` : e.cancelled ? "Cancelled" : `Failed after ${seconds.toFixed(1)} s`,
      });
      this.lastJob = { title: job.title, ok: e.ok, cancelled: e.cancelled, seconds };
      this.job = null;
      if (e.ok) this.toast("success", job.title, `Finished in ${seconds.toFixed(1)} s`);
      else if (!e.cancelled) this.toast("error", `${job.title} failed`, "Open the Log tab for details.");
      job.onDone?.(e.ok);
    });
    const [defaults, tools] = await Promise.all([api.defaults(), api.tools()]);
    this.defaults = defaults;
    this.tools = tools;
    if (!this.settings.defaultLocation) this.settings.defaultLocation = defaults.venvHome;
    if (this.settings.lastEnv) this.selectedId = this.settings.lastEnv;
    await this.refresh();
  }

  select(id: string | null) {
    this.selectedId = id;
    this.settings.lastEnv = id;
  }

  async refresh() {
    if (this.scanning) return;
    this.scanning = true;
    try {
      const [envs, tools] = await Promise.all([
        api.discover(this.settings.scanDirs, this.settings.scanHome),
        api.tools(true),
      ]);
      this.envs = envs;
      this.tools = tools;
      if (this.selectedId && !envs.some((e) => e.id === this.selectedId)) this.selectedId = null;
    } catch (e) {
      this.toast("error", "Discovery failed", errorText(e));
    } finally {
      this.scanning = false;
      this.scannedOnce = true;
    }
  }

  toast(kind: Toast["kind"], title: string, text?: string) {
    const id = ++seq;
    this.toasts.push({ id, kind, title, text });
    setTimeout(() => this.dismiss(id), kind === "error" ? 6500 : 3200);
  }

  dismiss(id: number) {
    this.toasts = this.toasts.filter((t) => t.id !== id);
  }

  appendLog(kind: LogEntry["kind"], text: string) {
    const last = this.log.at(-1);
    if (last && last.kind === kind && (kind === "stdout" || kind === "stderr")) last.text += text;
    else this.log.push({ id: ++seq, kind, text });
    if (this.log.length > 4000) this.log.splice(0, this.log.length - 4000);
  }

  async runJob(commands: Cmd[], title: string, onDone?: (ok: boolean) => void) {
    if (this.job) return;
    this.tab = "log";
    this.log.push({ id: ++seq, kind: "title", text: title });
    const id = await api.runJob(commands);
    this.job = { id, title, started: Date.now(), onDone };
  }

  cancelJob() {
    if (this.job) api.cancelJob(this.job.id);
  }
}

export const app = new AppState();
