import type { EnvKind } from "./api";

export const KIND_LABEL: Record<EnvKind, string> = {
  venv: "Virtual environments",
  conda: "Conda",
  uv: "uv-managed Python",
  pyenv: "pyenv",
  system: "System Python",
};

export const KIND_SINGULAR: Record<EnvKind, string> = {
  venv: "Virtual environment",
  conda: "Conda environment",
  uv: "uv-managed Python",
  pyenv: "pyenv Python",
  system: "System Python",
};

export const KIND_ORDER: EnvKind[] = ["venv", "conda", "uv", "pyenv", "system"];

export function plural(n: number, word: string): string {
  return `${n} ${word}${n === 1 ? "" : "s"}`;
}

export function humanSize(bytes: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let n = bytes;
  let i = 0;
  while (n >= 1024 && i < units.length - 1) {
    n /= 1024;
    i++;
  }
  return i === 0 ? `${n} B` : `${n < 10 ? n.toFixed(1) : Math.round(n)} ${units[i]}`;
}

export function relativeTime(unixSeconds: number): string {
  const delta = Math.max(0, Date.now() / 1000 - unixSeconds);
  const units: [string, number][] = [
    ["year", 31_536_000],
    ["month", 2_592_000],
    ["week", 604_800],
    ["day", 86_400],
    ["hour", 3600],
    ["minute", 60],
  ];
  for (const [unit, secs] of units) {
    if (delta >= secs) {
      const n = Math.floor(delta / secs);
      return `${n} ${unit}${n === 1 ? "" : "s"} ago`;
    }
  }
  return "just now";
}

export function shortDate(unixSeconds: number): string {
  return new Date(unixSeconds * 1000).toLocaleDateString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
  });
}

export function shortPath(path: string, home: string | undefined): string {
  if (home && path.startsWith(home)) return "~" + path.slice(home.length);
  return path;
}

export const isMac = navigator.userAgent.includes("Mac");
export const modKey = isMac ? "⌘" : "Ctrl";
