<script lang="ts">
  import { X } from "@lucide/svelte";
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import { shortPath } from "../format";
  import { app, type Theme } from "../state.svelte";
  import Dialog from "./Dialog.svelte";

  let { open = $bindable(false) }: { open: boolean } = $props();

  let before = "";
  $effect(() => {
    if (open) before = JSON.stringify([app.settings.scanDirs, app.settings.scanHome]);
  });

  function close() {
    if (JSON.stringify([app.settings.scanDirs, app.settings.scanHome]) !== before) app.refresh();
  }

  async function addDir() {
    const dir = await openDialog({ directory: true, defaultPath: app.defaults?.home });
    if (typeof dir === "string" && !app.settings.scanDirs.includes(dir)) {
      app.settings.scanDirs = [...app.settings.scanDirs, dir];
    }
  }

  async function pickLocation() {
    const dir = await openDialog({ directory: true, defaultPath: app.settings.defaultLocation });
    if (typeof dir === "string") app.settings.defaultLocation = dir;
  }

  const themes: { id: Theme; label: string }[] = [
    { id: "system", label: "System" },
    { id: "light", label: "Light" },
    { id: "dark", label: "Dark" },
  ];
</script>

<Dialog bind:open title="Preferences" width={520} onclose={close}>
  <div class="grid grid-cols-[132px_minmax(0,1fr)] gap-x-4 gap-y-5 text-fg">
    <span class="field-label pt-1 text-right">Appearance</span>
    <div class="flex w-fit rounded-[5px] border border-line-strong p-px">
      {#each themes as t (t.id)}
        <button
          class="h-6 rounded-[4px] px-3 text-[13px] {app.settings.theme === t.id ? 'bg-selected text-fg' : 'text-muted hover:text-fg'}"
          onclick={() => (app.settings.theme = t.id)}
          aria-pressed={app.settings.theme === t.id}>{t.label}</button
        >
      {/each}
    </div>

    <span class="field-label pt-0.5 text-right">Search</span>
    <div>
      <label class="flex items-center gap-2 text-[13px]">
        <input type="checkbox" class="accent-[var(--accent)]" bind:checked={app.settings.scanHome} />
        Look for <span class="font-mono text-[12px]">.venv</span> folders in my home folder
      </label>
      <p class="mt-0.5 pl-[22px] text-[12px] text-subtle">Up to three levels deep.</p>
    </div>

    <span class="field-label pt-1.5 text-right">Project folders</span>
    <div>
      {#if app.settings.scanDirs.length}
        <ul class="mb-2 rounded-[5px] border border-line-strong">
          {#each app.settings.scanDirs as dir (dir)}
            <li class="group flex h-7 items-center gap-2 border-b border-line pr-1 pl-2 last:border-b-0">
              <span class="min-w-0 flex-1 truncate text-[13px]" title={dir}>{shortPath(dir, app.defaults?.home)}</span>
              <button
                class="tool tool-icon h-5! w-5! opacity-0 group-hover:opacity-100"
                aria-label="Remove {dir}"
                onclick={() => (app.settings.scanDirs = app.settings.scanDirs.filter((d) => d !== dir))}><X size={12} /></button
              >
            </li>
          {/each}
        </ul>
      {/if}
      <button class="btn" onclick={addDir}>Add Folder…</button>
      <p class="mt-1.5 text-[12px] text-subtle">Searched three levels deep, in addition to the usual tool locations.</p>
    </div>

    <span class="field-label pt-1.5 text-right">Create new in</span>
    <div class="flex gap-1.5">
      <input class="input" bind:value={app.settings.defaultLocation} spellcheck="false" aria-label="Default location" />
      <button class="btn" onclick={pickLocation}>Choose…</button>
    </div>
  </div>

  {#snippet footer()}
    <button class="btn btn-primary" onclick={() => ((open = false), close())}>Done</button>
  {/snippet}
</Dialog>
