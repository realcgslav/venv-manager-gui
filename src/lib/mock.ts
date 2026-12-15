// Browser-only preview data (dev builds), so the UI can be reviewed in a
// normal browser where the Tauri backend is not available.
import type { Cmd, CreatePlan, Defaults, EnvDetails, EnvMeta, Package, PythonEnv, ShellCommand, Tools } from "./api";

const home = "/home/dev";
const env = (p: Partial<PythonEnv> & Pick<PythonEnv, "name" | "root" | "kind">): PythonEnv => ({
  id: p.root,
  python: `${p.root}/bin/python`,
  source: "project",
  version: "3.13.1",
  isVenv: p.kind === "venv",
  deletable: p.kind === "venv",
  ...p,
});

const envs: PythonEnv[] = [
  env({ name: "billing-api", root: `${home}/work/billing-api/.venv`, kind: "venv", version: "3.13.1" }),
  env({ name: "data-pipeline", root: `${home}/work/data-pipeline/.venv`, kind: "venv", version: "3.12.8" }),
  env({ name: "docs-site", root: `${home}/work/docs-site/.venv`, kind: "venv", version: "3.13.1" }),
  env({ name: "scraper", root: `${home}/.cache/pypoetry/virtualenvs/scraper-Qm2x9k-py3.11`, kind: "venv", source: "Poetry", version: "3.11.11" }),
  env({ name: "ml-notebooks", root: `${home}/.virtualenvs/ml-notebooks`, kind: "venv", source: "virtualenvwrapper", version: "3.12.8" }),
  env({ name: "torch", root: `${home}/miniforge3/envs/torch`, kind: "conda", source: "conda", version: "3.11.10", deletable: true }),
  env({ name: "miniforge3 (base)", root: `${home}/miniforge3`, kind: "conda", source: "conda", version: "3.12.7" }),
  env({ name: "cpython 3.14.0", root: `${home}/.local/share/uv/python/cpython-3.14.0-linux-x86_64-gnu`, kind: "uv", source: "uv", version: "3.14.0" }),
  env({ name: "cpython 3.13.1", root: `${home}/.local/share/uv/python/cpython-3.13.1-linux-x86_64-gnu`, kind: "uv", source: "uv", version: "3.13.1" }),
  env({ name: "/usr/bin/python3", root: "/usr", python: "/usr/bin/python3", kind: "system", source: "PATH", version: "3.12.3" }),
];

const pkgs: Package[] = [
  ["alembic", "1.14.0", "1.14.1"], ["anyio", "4.7.0", null], ["certifi", "2024.12.14", null],
  ["fastapi", "0.115.6", "0.116.0"], ["h11", "0.14.0", null], ["httpcore", "1.0.7", null],
  ["httpx", "0.28.1", null], ["idna", "3.10", null], ["pydantic", "2.10.4", "2.11.0"],
  ["pydantic-core", "2.27.2", "2.28.0"], ["python-dotenv", "1.0.1", null], ["sniffio", "1.3.1", null],
  ["sqlalchemy", "2.0.36", "2.0.37"], ["starlette", "0.41.3", "0.45.2"], ["stripe", "11.4.1", null],
  ["typing-extensions", "4.12.2", null], ["uvicorn", "0.34.0", null],
].map(([name, version, latest]) => ({ name: name!, version: version!, latest: latest ?? null }));

const delay = <T>(v: T, ms = 250) => new Promise<T>((r) => setTimeout(() => r(v), ms));

export const mock = {
  defaults: () => delay<Defaults>({ home, venvHome: `${home}/.virtualenvs`, platform: "linux", scriptsDir: "bin", exeSuffix: "", pathSeparator: "/" }, 0),
  tools: () => delay<Tools>({ uv: "/usr/bin/uv", pyenv: null, conda: `${home}/miniforge3/bin/conda` }, 0),
  discover: () => delay(envs, 500),
  details: (python: string) =>
    delay<EnvDetails>({
      version: envs.find((e) => e.python === python)?.version ?? "3.13.1",
      implementation: "CPython",
      architecture: "x86_64",
      prefix: python.replace(/\/bin\/python3?$/, ""),
      basePrefix: python.startsWith("/usr") ? "/usr" : `${home}/.local/share/uv/python/cpython-3.13.1-linux-x86_64-gnu`,
      freeThreaded: false,
    }),
  meta: () => delay<EnvMeta>({ sizeBytes: 187_400_000, created: Date.now() / 1000 - 86400 * 23 }, 600),
  packages: (_: string, outdated = false) => delay(outdated ? pkgs.filter((p) => p.latest) : pkgs.map((p) => ({ ...p, latest: null })), outdated ? 1200 : 400),
  activation: (e: PythonEnv) =>
    delay<ShellCommand[]>([
      { shell: "bash / zsh", command: `source "${e.root}/bin/activate"` },
      { shell: "fish", command: `source "${e.root}/bin/activate.fish"` },
      { shell: "uv run", command: `uv run --python "${e.python}" python` },
    ], 0),
  planCreate: () => delay<CreatePlan>({ target: `${home}/.virtualenvs/new`, commands: [] }),
  packageCommand: (action: string, _p: string, names: string[]) => delay<Cmd>({ argv: [], title: `${action} ${names.join(", ")}` }),
  runJob: () => delay(1),
  cancelJob: () => delay(undefined),
  deleteEnv: () => delay(undefined),
  showInFolder: () => delay(undefined),
  exportRequirements: () => delay(undefined),
};
