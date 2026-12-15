<script lang="ts">
  import { Copy, FolderOpen, Trash2 } from "@lucide/svelte";
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import { openPath } from "@tauri-apps/plugin-opener";
  import { api, errorText, type EnvDetails, type EnvMeta, type Package, type PythonEnv } from "../api";
  import { KIND_SINGULAR, humanSize, plural, relativeTime, shortDate, shortPath } from "../format";
  import { app } from "../state.svelte";
  import ActivateTab from "./ActivateTab.svelte";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import LogTab from "./LogTab.svelte";
  import PackagesTab from "./PackagesTab.svelte";

  let { env }: { env: PythonEnv } = $props();

  let details = $state<EnvDetails | null>(null);
  let meta = $state<EnvMeta | null>(null);
  let packages = $state<Package[] | null>(null);
  let packagesError = $state<string | null>(null);
  let checking = $state(false);
  let confirmDelete = $state(false);

  $effect(() => {
    api.details(env.python).then((d) => (details = d)).catch(() => {});
    api.meta(env.root, env.kind !== "system").then((m) => (meta = m)).catch(() => {});
  });

  $effect(() => {
    void app.packagesVersion;
    loadPackages();
  });

  async function loadPackages() {
    packagesError = null;
    try {
      packages = await api.packages(env.python);
    } catch (e) {
      packagesError = errorText(e);
      packages = null;
    }
  }

  async function checkUpdates() {
    if (!packages) return;
    checking = true;
    try {
      const out = await api.packages(env.python, true);
      const latest = new Map(out.map((p) => [p.name.toLowerCase(), p.latest]));
      packages = packages.map((p) => ({ ...p, latest: latest.get(p.name.toLowerCase()) ?? null }));
      if (!out.length) app.toast("success", "All packages are up to date");
    } catch (e) {
      app.toast("error", "Couldn't check for updates", errorText(e));
    } finally {
      checking = false;
    }
  }

  async function deleteEnv() {
    try {
      await api.deleteEnv(env.root);
      app.toast("success", `Deleted ${env.name}`, meta?.sizeBytes ? `${humanSize(meta.sizeBytes)} freed` : undefined);
      app.select(null);
      app.refresh();
    } catch (e) {
      app.toast("error", "Couldn't delete the environment", errorText(e));
    }
  }

  async function copyPath() {
    await writeText(env.python);
    app.toast("success", "Interpreter path copied");
  }

  const home = $derived(app.defaults?.home);
  const facts = $derived.by(() => {
    const out: { label: string; value: string; title?: string }[] = [];
    const runtime = [details?.implementation ?? "Python", details?.version ?? env.version, details?.architecture]
      .filter(Boolean)
      .join(" ");
    out.push({ label: "Runtime", value: runtime + (details?.freeThreaded ? ", free-threaded" : "") });
    if (details && details.basePrefix !== details.prefix)
      out.push({ label: "Based on", value: shortPath(details.basePrefix, home), title: details.basePrefix });
    out.push({ label: "Managed by", value: env.source === "project" ? "Project folder" : env.source });
    if (meta?.sizeBytes != null) out.push({ label: "Size", value: humanSize(meta.sizeBytes) });
    if (meta?.created)
      out.push({ label: "Created", value: shortDate(meta.created), title: relativeTime(meta.created) });
    return out;
  });

  const tabs = $derived([
    { id: "packages" as const, label: "Packages", count: packages?.length },
    { id: "activate" as const, label: "Activate" },
    { id: "log" as const, label: "Output", busy: !!app.job },
  ]);
</script>

<div class="flex h-full min-h-0 flex-col">
  <!-- view bar -->
  <div class="flex h-11 shrink-0 items-center gap-2 border-b border-line pr-2 pl-5">
    <h1 class="min-w-0 truncate text-[13px] font-semibold" title={env.name}>{env.name}</h1>
    <span class="shrink-0 text-[13px] text-subtle max-[700px]:hidden">{KIND_SINGULAR[env.kind]}</span>
    <div class="flex-1"></div>
    <button class="tool" onclick={() => openPath(env.root)} title="Open in file manager">
      <FolderOpen size={14} /><span class="max-[820px]:hidden">Show in folder</span>
    </button>
    <button class="tool" onclick={copyPath} title="Copy interpreter path">
      <Copy size={14} /><span class="max-[820px]:hidden">Copy path</span>
    </button>
    {#if env.deletable}
      <button
        class="tool hover:text-danger! hover:bg-danger-soft!"
        disabled={!!app.job}
        onclick={() => (confirmDelete = true)}
        title="Delete environment"
      >
        <Trash2 size={14} /><span class="max-[820px]:hidden">Delete</span>
      </button>
    {/if}
  </div>

  <!-- facts -->
  <div class="shrink-0 px-5 pt-4 pb-3">
    <div class="selectable truncate font-mono text-[12px] text-muted" title={env.root}>{shortPath(env.root, home)}</div>
    <dl class="mt-3 flex flex-wrap gap-x-8 gap-y-2">
      {#each facts as f (f.label)}
        <div class="min-w-0">
          <dt class="text-[11.5px] text-subtle">{f.label}</dt>
          <dd class="selectable m-0 max-w-[340px] truncate text-[13px]" title={f.title ?? f.value}>{f.value}</dd>
        </div>
      {/each}
    </dl>
  </div>

  <!-- tabs -->
  <div class="flex shrink-0 gap-4 border-b border-line px-5" role="tablist">
    {#each tabs as t (t.id)}
      <button
        role="tab"
        aria-selected={app.tab === t.id}
        onclick={() => (app.tab = t.id)}
        class="-mb-px flex h-8 items-center gap-1.5 border-b-[1.5px] text-[13px] transition-colors
          {app.tab === t.id ? 'border-fg text-fg' : 'border-transparent text-muted hover:text-fg'}"
      >
        {t.label}
        {#if t.count != null}<span class="text-subtle">{t.count}</span>{/if}
        {#if t.busy}<span class="size-1.5 rounded-full bg-accent"></span>{/if}
      </button>
    {/each}
  </div>

  <div class="min-h-0 flex-1">
    {#if app.tab === "packages"}
      <PackagesTab
        {env}
        bind:packages
        error={packagesError}
        {checking}
        onreload={() => app.packagesVersion++}
        oncheckupdates={checkUpdates}
      />
    {:else if app.tab === "activate"}
      <ActivateTab {env} />
    {:else}
      <LogTab />
    {/if}
  </div>
</div>

<ConfirmDialog bind:open={confirmDelete} title="Delete “{env.name}”?" confirmLabel="Delete" onconfirm={deleteEnv}>
  <p>
    This permanently removes the folder below{#if packages}, including {plural(packages.length, "installed package")}{/if}.
  </p>
  <p class="selectable mt-2 font-mono text-[12px] break-all text-fg">{env.root}</p>
</ConfirmDialog>
