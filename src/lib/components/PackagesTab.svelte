<script lang="ts">
  import {
    ArrowUp,
    ChevronDown,
    ChevronUp,
    Download,
    LoaderCircle,
    RefreshCw,
    Search,
    Trash2,
    TriangleAlert,
    X,
  } from "@lucide/svelte";
  import { save } from "@tauri-apps/plugin-dialog";
  import { api, errorText, type Package, type PythonEnv } from "../api";
  import { plural } from "../format";
  import { app } from "../state.svelte";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { contextMenu } from "../contextMenu.svelte";

  let {
    env,
    packages = $bindable(),
    error,
    checking = $bindable(false),
    onreload,
    oncheckupdates,
  }: {
    env: PythonEnv;
    packages: Package[] | null;
    error: string | null;
    checking?: boolean;
    onreload: () => void;
    oncheckupdates: () => void;
  } = $props();

  let filter = $state("");
  let install = $state("");
  let selected = $state(new Set<string>());
  let lastClicked = $state<string | null>(null);
  let sortKey = $state<"name" | "version" | "latest">("name");
  let sortAsc = $state(true);
  let confirmUninstall = $state(false);
  let width = $state(900);

  const compact = $derived(width < 640);
  const busy = $derived(!!app.job);

  const rows = $derived.by(() => {
    const q = filter.trim().toLowerCase();
    const list = (packages ?? []).filter((p) => !q || p.name.toLowerCase().includes(q));
    const dir = sortAsc ? 1 : -1;
    return [...list].sort((a, b) => {
      if (sortKey === "latest") {
        const ua = a.latest && a.latest !== a.version ? 0 : 1;
        const ub = b.latest && b.latest !== b.version ? 0 : 1;
        if (ua !== ub) return (ua - ub) * dir;
      } else if (sortKey === "version") {
        const c = a.version.localeCompare(b.version, undefined, { numeric: true });
        if (c) return c * dir;
      }
      return a.name.toLowerCase().localeCompare(b.name.toLowerCase()) * (sortKey === "name" ? dir : 1);
    });
  });

  const selectedNames = $derived(rows.filter((r) => selected.has(r.name)).map((r) => r.name));
  const outdated = $derived((packages ?? []).filter((p) => p.latest && p.latest !== p.version));

  function sortBy(key: typeof sortKey) {
    if (sortKey === key) sortAsc = !sortAsc;
    else (sortKey = key), (sortAsc = true);
  }

  function clickRow(e: MouseEvent, name: string) {
    const next = new Set(e.ctrlKey || e.metaKey || e.shiftKey ? selected : []);
    if (e.shiftKey && lastClicked) {
      const names = rows.map((r) => r.name);
      const [a, b] = [names.indexOf(lastClicked), names.indexOf(name)].sort((x, y) => x - y);
      names.slice(a, b + 1).forEach((n) => next.add(n));
    } else if (next.has(name) && (e.ctrlKey || e.metaKey)) {
      next.delete(name);
    } else {
      next.add(name);
    }
    lastClicked = name;
    selected = next;
  }

  function rowMenu(e: MouseEvent, pkg: Package) {
    if (!selected.has(pkg.name)) {
      selected = new Set([pkg.name]);
      lastClicked = pkg.name;
    }
    const names = rows.filter((r) => selected.has(r.name)).map((r) => r.name);
    const many = names.length > 1;
    const target = many ? `${names.length} Packages` : pkg.name;
    const withUpdate = rows.filter((r) => selected.has(r.name) && r.latest && r.latest !== r.version);
    contextMenu(e, [
      {
        label: withUpdate.length && !many ? `Upgrade to ${pkg.latest}` : `Upgrade ${many ? target : ""}`.trim(),
        enabled: !busy,
        action: () => run("upgrade", names),
      },
      { label: `Uninstall ${many ? target : ""}…`.replace(" …", "…"), danger: true, enabled: !busy, action: () => (confirmUninstall = true), shortcut: "Del" },
      "separator",
      !many && { label: "Copy Name", action: () => app.copy(pkg.name, "Package name") },
      {
        label: many ? "Copy as Requirements" : `Copy “${pkg.name}==${pkg.version}”`,
        action: () =>
          app.copy(
            rows.filter((r) => selected.has(r.name)).map((r) => `${r.name}==${r.version}`).join("\n"),
            many ? "Requirements" : "Requirement",
          ),
      },
      !many && "separator",
      !many && { label: "Open on PyPI", action: () => openUrl(`https://pypi.org/project/${encodeURIComponent(pkg.name)}/`) },
    ]);
  }

  function onTableKey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "a") {
      e.preventDefault();
      selected = new Set(rows.map((r) => r.name));
    } else if (e.key === "Escape") {
      selected = new Set();
    } else if (e.key === "Delete" && selectedNames.length) {
      confirmUninstall = true;
    }
  }

  async function run(action: "install" | "upgrade" | "uninstall", names: string[]) {
    try {
      const cmd = await api.packageCommand(action, env.python, names);
      await app.runJob([cmd], cmd.title, (ok) => {
        if (ok) {
          app.tab = "packages";
          if (action === "install") install = "";
          selected = new Set();
          onreload();
        }
      });
    } catch (e) {
      app.toast("info", errorText(e));
    }
  }

  function doInstall() {
    const specs = install.split(/\s+/).filter(Boolean);
    if (!specs.length) return;
    run("install", specs);
  }

  async function doExport() {
    const path = await save({ defaultPath: "requirements.txt", filters: [{ name: "Requirements", extensions: ["txt"] }] });
    if (!path) return;
    try {
      await api.exportRequirements(env.python, path);
      app.toast("success", "Requirements exported", path);
    } catch (e) {
      app.toast("error", "Export failed", errorText(e));
    }
  }
</script>

<div class="flex h-full min-h-0 flex-col" bind:clientWidth={width}>
  <!-- toolbar -->
  <div class="flex h-10 shrink-0 items-center gap-0.5 px-3">
    <label class="mr-1 flex h-7 w-[220px] min-w-0 items-center gap-1.5 rounded-[5px] px-2 text-subtle hover:bg-hover focus-within:bg-hover">
      <Search size={13} class="shrink-0" />
      <input
        bind:value={filter}
        class="min-w-0 flex-1 bg-transparent text-[13px] text-fg outline-none placeholder:text-subtle"
        placeholder="Filter packages"
        spellcheck="false"
      />
      {#if filter}
        <button class="hover:text-fg" aria-label="Clear filter" onclick={() => (filter = "")}><X size={13} /></button>
      {/if}
    </label>
    <div class="flex-1"></div>
    <button class="tool" class:tool-icon={compact} disabled={busy || checking || !packages} onclick={oncheckupdates} title="Check PyPI for newer versions">
      {#if checking}<LoaderCircle size={14} class="animate-spin" />{:else}<RefreshCw size={14} />{/if}
      {#if !compact}{checking ? "Checking…" : "Check for updates"}{/if}
    </button>
    {#if outdated.length && !selectedNames.length}
      <button class="tool" class:tool-icon={compact} disabled={busy} onclick={() => run("upgrade", outdated.map((p) => p.name))} title="Upgrade every outdated package">
        <ArrowUp size={14} />
        {#if !compact}Upgrade all ({outdated.length}){/if}
      </button>
    {:else}
      <button class="tool" class:tool-icon={compact} disabled={busy || !selectedNames.length} onclick={() => run("upgrade", selectedNames)} title="Upgrade selected">
        <ArrowUp size={14} />
        {#if !compact}Upgrade{/if}
      </button>
    {/if}
    <button class="tool hover:text-danger!" class:tool-icon={compact} disabled={busy || !selectedNames.length} onclick={() => (confirmUninstall = true)} title="Uninstall selected  (Del)">
      <Trash2 size={14} />
      {#if !compact}Uninstall{/if}
    </button>
    <button class="tool" class:tool-icon={compact} disabled={busy || !packages?.length} onclick={doExport} title="Save as requirements.txt">
      <Download size={14} />
      {#if !compact}Export…{/if}
    </button>
  </div>

  <!-- table -->
  <div class="grid shrink-0 grid-cols-[minmax(0,1fr)_120px_120px] border-y border-line text-[12px] text-muted">
    {#each [["name", "Name"], ["version", "Installed"], ["latest", "Latest"]] as [key, label] (key)}
      <button class="flex h-7 items-center gap-1 px-5 text-left hover:text-fg first:pl-5 [&:not(:first-child)]:px-3" onclick={() => sortBy(key as typeof sortKey)}>
        {label}
        {#if sortKey === key}
          {#if sortAsc}<ChevronUp size={12} />{:else}<ChevronDown size={12} />{/if}
        {/if}
      </button>
    {/each}
  </div>

  <div class="min-h-0 flex-1 overflow-y-auto outline-none" role="grid" tabindex="0" onkeydown={onTableKey} aria-label="Packages">
    {#if error}
      <div class="px-5 py-6">
        <div class="flex items-center gap-1.5 text-[13px] font-medium"><TriangleAlert size={14} class="text-danger" /> Couldn't list packages</div>
        <p class="selectable mt-1 max-w-xl font-mono text-[12px] text-muted">{error}</p>
      </div>
    {:else if !packages}
      <p class="px-5 py-3 text-[13px] text-subtle">Loading packages…</p>
    {:else if !rows.length}
      <p class="px-5 py-3 text-[13px] text-subtle">
        {filter ? `No package matches “${filter}”.` : "No packages installed. Add one below."}
      </p>
    {:else}
      {#each rows as pkg (pkg.name)}
        {@const isSel = selected.has(pkg.name)}
        {@const hasUpdate = pkg.latest && pkg.latest !== pkg.version}
        <div
          role="row"
          tabindex="-1"
          aria-selected={isSel}
          onclick={(e) => clickRow(e, pkg.name)}
          oncontextmenu={(e) => rowMenu(e, pkg)}
          onkeydown={() => {}}
          class="grid h-7 grid-cols-[minmax(0,1fr)_120px_120px] items-center text-[13px]
            {isSel ? 'bg-selected' : 'hover:bg-hover'}"
        >
          <div class="truncate pl-5 pr-3">{pkg.name}</div>
          <div class="selectable truncate px-3 text-muted">{pkg.version}</div>
          <div class="truncate px-3 {hasUpdate ? 'text-accent-fg' : 'text-subtle'}">{hasUpdate ? pkg.latest : ""}</div>
        </div>
      {/each}
    {/if}
  </div>

  <!-- install -->
  <form
    class="flex h-11 shrink-0 items-center gap-2 border-t border-line pr-3 pl-5"
    onsubmit={(e) => {
      e.preventDefault();
      doInstall();
    }}
  >
    <input
      bind:value={install}
      disabled={busy}
      class="min-w-0 flex-1 bg-transparent text-[13px] text-fg outline-none placeholder:text-subtle"
      placeholder="Install packages, e.g. rich httpx>=0.28"
      spellcheck="false"
      aria-label="Packages to install"
    />
    <span class="shrink-0 text-[12px] text-subtle max-[640px]:hidden">
      {#if selectedNames.length}{selectedNames.length} selected{:else if packages}{filter ? `${rows.length} of ${packages.length}` : plural(packages.length, "package")}{/if}
    </span>
    <button type="submit" class="btn btn-primary" disabled={busy || !install.trim()}>Install</button>
  </form>
</div>

<ConfirmDialog
  bind:open={confirmUninstall}
  title={`Uninstall ${plural(selectedNames.length, "package")}?`}
  confirmLabel="Uninstall"
  onconfirm={() => run("uninstall", selectedNames)}
>
  <p>
    {selectedNames.slice(0, 8).join(", ")}{selectedNames.length > 8 ? ` and ${selectedNames.length - 8} more` : ""}
    will be removed from <b class="text-fg">{env.name}</b>.
  </p>
</ConfirmDialog>
