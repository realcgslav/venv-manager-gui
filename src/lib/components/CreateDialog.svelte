<script lang="ts">
    import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import { api, errorText } from "../api";
  import { app } from "../state.svelte";
  import Dialog from "./Dialog.svelte";

  let { open = $bindable(false) }: { open: boolean } = $props();

  let name = $state("");
  let location = $state("");
  let interpreter = $state("");
  let custom = $state("");
  let seedPip = $state(true);
  let systemSite = $state(false);
  let packages = $state("");
  let error = $state<string | null>(null);
  let submitting = $state(false);

  const UV_VERSIONS = ["3.14", "3.13", "3.12", "3.11", "3.14t", "pypy@3.11"];

  const installed = $derived(
    app.envs
      .filter((e) => !e.isVenv && e.kind !== "conda" && e.version)
      .sort((a, b) => (b.version ?? "").localeCompare(a.version ?? "", undefined, { numeric: true })),
  );

  $effect(() => {
    if (!open) return;
    name = "";
    packages = "";
    error = null;
    custom = "";
    location = app.settings.defaultLocation;
    interpreter = installed[0]?.python ?? (app.tools.uv ? "3.13" : "");
  });

  const chosen = $derived(interpreter === "__custom" ? custom.trim() : interpreter);

  async function browse() {
    const dir = await openDialog({ directory: true, defaultPath: location || undefined });
    if (typeof dir === "string") location = dir;
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    error = null;
    submitting = true;
    try {
      const plan = await api.planCreate({
        name,
        location,
        interpreter: chosen,
        seedPip,
        systemSitePackages: systemSite,
        packages: packages.split(/\s+/).filter(Boolean),
      });
      open = false;
      const envName = name.trim();
      await app.runJob(plan.commands, `Create ${envName}`, async (ok) => {
        if (!ok) return;
        const parent = plan.target.slice(0, plan.target.length - envName.length - 1);
        if (parent !== app.defaults?.venvHome && !app.settings.scanDirs.includes(parent)) {
          app.settings.scanDirs = [...app.settings.scanDirs, parent];
        }
        await app.refresh();
        const created = app.envs.find((x) => x.root === plan.target);
        if (created) app.select(created.id);
        app.tab = "packages";
      });
    } catch (err) {
      error = errorText(err);
    } finally {
      submitting = false;
    }
  }
</script>

<Dialog bind:open title="New Environment" width={520}>
  <form id="create-env" class="grid grid-cols-[96px_minmax(0,1fr)] items-center gap-x-3 gap-y-2.5 text-fg" onsubmit={submit}>
    <label for="ce-name" class="field-label text-right">Name</label>
    <input id="ce-name" class="input" bind:value={name} placeholder="my-project" spellcheck="false" data-autofocus />

    <label for="ce-loc" class="field-label text-right">Location</label>
    <div class="flex gap-1.5">
      <input id="ce-loc" class="input" bind:value={location} spellcheck="false" />
      <button type="button" class="btn" onclick={browse}>Choose…</button>
    </div>

    <label for="ce-py" class="field-label text-right">Python</label>
    <select id="ce-py" class="input pr-6" bind:value={interpreter}>
      {#if installed.length}
        <optgroup label="Installed">
          {#each installed as py (py.id)}
            <option value={py.python}>{py.version} — {py.name}</option>
          {/each}
        </optgroup>
      {/if}
      {#if app.tools.uv}
        <optgroup label="Download with uv">
          {#each UV_VERSIONS as v (v)}<option value={v}>{v}</option>{/each}
        </optgroup>
      {/if}
      <option value="__custom">Other…</option>
    </select>

    {#if interpreter === "__custom"}
      <span></span>
      <input class="input" bind:value={custom} placeholder="Interpreter path or version, e.g. 3.12" spellcheck="false" />
    {/if}

    <label for="ce-pkgs" class="field-label text-right">Packages</label>
    <input id="ce-pkgs" class="input" bind:value={packages} placeholder="Optional, e.g. requests rich" spellcheck="false" />

    <span></span>
    <div class="flex flex-col gap-1.5 pt-1">
      <label class="flex items-center gap-2 text-[13px]"><input type="checkbox" class="accent-[var(--accent)]" bind:checked={seedPip} /> Include pip</label>
      <label class="flex items-center gap-2 text-[13px]"><input type="checkbox" class="accent-[var(--accent)]" bind:checked={systemSite} /> Give access to system site-packages</label>
    </div>

    {#if !app.tools.uv}
      <span></span>
      <p class="text-[12px] text-subtle">Install uv to create environments with Python versions that aren't on this machine.</p>
    {/if}

    {#if error}
      <span></span>
      <p class="selectable text-[12px] whitespace-pre-line text-danger">{error}</p>
    {/if}
  </form>

  {#snippet footer()}
    <button class="btn" onclick={() => (open = false)}>Cancel</button>
    <button class="btn btn-primary" type="submit" form="create-env" disabled={submitting || !name.trim() || !chosen}>Create</button>
  {/snippet}
</Dialog>
