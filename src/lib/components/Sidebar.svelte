<script lang="ts">
  import { ChevronRight, Plus, RotateCw, Search, Settings, X } from "@lucide/svelte";
  import type { EnvKind } from "../api";
  import { KIND_LABEL, KIND_ORDER, modKey } from "../format";
  import { app } from "../state.svelte";
  import { api, type PythonEnv } from "../api";
  import { contextMenu } from "../contextMenu.svelte";

  function envMenu(e: MouseEvent, env: PythonEnv) {
    app.select(env.id);
    contextMenu(e, [
      { label: "Show in Folder", action: () => app.showInFolder(env.root) },
      { label: "Copy Interpreter Path", action: () => app.copy(env.python, "Interpreter path") },
      {
        label: "Copy Activation Command",
        action: async () => {
          const [first] = await api.activation(env);
          if (first) app.copy(first.command, "Activation command");
        },
      },
      "separator",
      { label: "Rescan", action: () => app.refresh(), shortcut: "F5" },
      env.deletable && "separator",
      env.deletable && { label: "Delete…", danger: true, enabled: !app.job, action: () => (app.pendingDelete = env.id) },
    ]);
  }

  let query = $state("");
  let collapsed = $state<Record<string, boolean>>({});
  let searchEl: HTMLInputElement | undefined = $state();
  let listEl: HTMLDivElement | undefined = $state();

  export function focusSearch() {
    searchEl?.focus();
    searchEl?.select();
  }

  const filtered = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return app.envs;
    return app.envs.filter((e) =>
      `${e.name} ${e.version ?? ""} ${e.root} ${e.source} ${KIND_LABEL[e.kind]}`.toLowerCase().includes(q),
    );
  });

  const groups = $derived(
    KIND_ORDER.map((kind) => ({ kind, items: filtered.filter((e) => e.kind === kind) })).filter((g) => g.items.length),
  );

  const visible = $derived(groups.flatMap((g) => (collapsed[g.kind] && !query ? [] : g.items)));

  function move(delta: number) {
    if (!visible.length) return;
    const i = visible.findIndex((e) => e.id === app.selectedId);
    const next = visible[Math.min(visible.length - 1, Math.max(0, i < 0 ? 0 : i + delta))];
    app.select(next.id);
    queueMicrotask(() =>
      listEl?.querySelector(`[data-id="${CSS.escape(next.id)}"]`)?.scrollIntoView({ block: "nearest" }),
    );
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "ArrowDown") (e.preventDefault(), move(1));
    else if (e.key === "ArrowUp") (e.preventDefault(), move(-1));
    else if (e.key === "Escape" && query) query = "";
  }

  const toggle = (kind: EnvKind) => (collapsed[kind] = !collapsed[kind]);
</script>

<aside class="flex h-full min-h-0 flex-col bg-sidebar">
  <div class="flex h-11 shrink-0 items-center gap-1 pr-2 pl-4">
    <span class="flex-1 truncate text-[13px] font-semibold">Environments</span>
    <button class="tool tool-icon" title="Rescan  (F5)" aria-label="Rescan" onclick={() => app.refresh()} disabled={app.scanning}>
      <RotateCw size={14} class={app.scanning ? "animate-spin" : ""} />
    </button>
    <button
      class="tool tool-icon"
      title="New environment  ({modKey}+N)"
      aria-label="New environment"
      onclick={() => (app.dialog = "create")}
      disabled={!!app.job}
    >
      <Plus size={16} />
    </button>
  </div>

  <div class="px-2 pb-2">
    <label class="flex h-7 items-center gap-1.5 rounded-[5px] bg-hover px-2 text-subtle focus-within:bg-bg focus-within:ring-1 focus-within:ring-line-strong">
      <Search size={13} class="shrink-0" />
      <input
        bind:this={searchEl}
        bind:value={query}
        onkeydown={onKey}
        class="min-w-0 flex-1 bg-transparent text-[13px] text-fg outline-none placeholder:text-subtle"
        placeholder="Filter"
        spellcheck="false"
      />
      {#if query}
        <button class="text-subtle hover:text-fg" aria-label="Clear" onclick={() => (query = "")}><X size={13} /></button>
      {:else}
        <span class="kbd">{modKey}+K</span>
      {/if}
    </label>
  </div>

  <div
    bind:this={listEl}
    class="min-h-0 flex-1 overflow-y-auto px-2 pb-3 outline-none"
    role="listbox"
    tabindex="0"
    aria-label="Environments"
    onkeydown={onKey}
  >
    {#if !app.scannedOnce}
      <p class="px-2 py-1 text-[12px] text-subtle">Scanning…</p>
    {:else if !groups.length}
      <p class="px-2 py-1 text-[12px] text-subtle">
        {query ? `No environment matches “${query}”.` : "No environments found. Add project folders in Preferences."}
      </p>
    {:else}
      {#each groups as group (group.kind)}
        {@const isCollapsed = collapsed[group.kind] && !query}
        <button
          class="mt-2 flex h-6 w-full items-center gap-1 rounded-[5px] px-1.5 text-[12px] text-muted hover:text-fg first:mt-0"
          onclick={() => toggle(group.kind)}
          aria-expanded={!isCollapsed}
        >
          <ChevronRight size={12} class="shrink-0 transition-transform duration-100 {isCollapsed ? '' : 'rotate-90'}" />
          <span class="truncate">{KIND_LABEL[group.kind]}</span>
          <span class="ml-auto text-subtle">{group.items.length}</span>
        </button>
        {#if !isCollapsed}
          {#each group.items as env (env.id)}
            {@const active = env.id === app.selectedId}
            <button
              data-id={env.id}
              role="option"
              aria-selected={active}
              onclick={() => app.select(env.id)}
              oncontextmenu={(e) => envMenu(e, env)}
              title={env.root}
              class="flex h-7 w-full items-center gap-2 rounded-[5px] pr-2 pl-[22px] text-left text-[13px]
                {active ? 'bg-selected text-fg' : 'text-fg/90 hover:bg-hover'}"
            >
              <span class="min-w-0 flex-1 truncate">{env.name}</span>
              <span class="shrink-0 text-[12px] text-subtle">{env.version ?? ""}</span>
            </button>
          {/each}
        {/if}
      {/each}
    {/if}
  </div>

  <div class="flex h-11 shrink-0 items-center border-t border-line px-2">
    <button class="tool" onclick={() => (app.dialog = "settings")} title="Preferences  ({modKey}+,)">
      <Settings size={14} /> Preferences
    </button>
    <span class="ml-auto pr-1 text-[12px] text-subtle">
      {#if app.tools.uv}uv{:else}pip{/if}
    </span>
  </div>
</aside>
