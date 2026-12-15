<script lang="ts">
  import { onMount } from "svelte";
    import Sidebar from "./lib/components/Sidebar.svelte";
  import Toasts from "./lib/components/Toasts.svelte";
  import ContextMenu from "./lib/components/ContextMenu.svelte";
  import EnvDetail from "./lib/components/EnvDetail.svelte";
  import CreateDialog from "./lib/components/CreateDialog.svelte";
  import SettingsDialog from "./lib/components/SettingsDialog.svelte";
  import { app } from "./lib/state.svelte";
  import { modKey } from "./lib/format";
  import { installContextMenuFallback } from "./lib/contextMenu.svelte";

  let sidebar: Sidebar | undefined = $state();
  let systemDark = $state(window.matchMedia("(prefers-color-scheme: dark)").matches);

  const theme = $derived(app.settings.theme === "system" ? (systemDark ? "dark" : "light") : app.settings.theme);
  $effect(() => {
    document.documentElement.dataset.theme = theme;
  });

  onMount(() => {
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = (e: MediaQueryListEvent) => (systemDark = e.matches);
    mq.addEventListener("change", onChange);
    app.init();
    const removeMenu = installContextMenuFallback();
    return () => (mq.removeEventListener("change", onChange), removeMenu());
  });

  // ---- sidebar resizing
  let dragging = $state(false);
  function startResize(e: PointerEvent) {
    dragging = true;
    const startX = e.clientX;
    const startW = app.settings.sidebarWidth;
    const onMove = (ev: PointerEvent) => {
      app.settings.sidebarWidth = Math.min(420, Math.max(200, startW + ev.clientX - startX));
    };
    const onUp = () => {
      dragging = false;
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  }

  // ---- shortcuts
  function onKey(e: KeyboardEvent) {
    const mod = e.ctrlKey || e.metaKey;
    if (e.key === "F5" || (mod && e.key.toLowerCase() === "r")) {
      e.preventDefault();
      app.refresh();
    } else if (mod && (e.key.toLowerCase() === "k" || e.key.toLowerCase() === "f") && !e.shiftKey) {
      e.preventDefault();
      sidebar?.focusSearch();
    } else if (mod && e.key.toLowerCase() === "n") {
      e.preventDefault();
      if (!app.job) app.dialog = "create";
    } else if (mod && e.key === ",") {
      e.preventDefault();
      app.dialog = "settings";
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div
  class="grid h-full min-h-0"
  class:select-none={dragging}
  style="grid-template-columns: {app.settings.sidebarWidth}px 1fr"
>
  <Sidebar bind:this={sidebar} />

  <main class="relative min-h-0 min-w-0 border-l border-line">
    <!-- resize handle -->
    <div
      class="absolute top-0 bottom-0 -left-[3px] z-10 w-[6px] cursor-col-resize transition-colors hover:bg-line-strong {dragging ? 'bg-line-strong' : ''}"
      role="separator"
      aria-orientation="vertical"
      onpointerdown={startResize}
    ></div>

    {#if app.selected}
      {#key app.selected.id}
        <EnvDetail env={app.selected} />
      {/key}
    {:else}
      <div class="grid h-full place-items-center">
        <div class="text-center text-[13px] text-subtle">
          <p>Select an environment</p>
          <p class="mt-1">or press <span class="text-muted">{modKey}+N</span> to create one</p>
        </div>
      </div>
    {/if}
  </main>
</div>

<CreateDialog bind:open={() => app.dialog === "create", (v) => (app.dialog = v ? "create" : null)} />
<SettingsDialog bind:open={() => app.dialog === "settings", (v) => (app.dialog = v ? "settings" : null)} />
<Toasts />
<ContextMenu />
