<script lang="ts">
  import type { Snippet } from "svelte";
  import { fade } from "svelte/transition";

  let {
    open = $bindable(false),
    title,
    description,
    width = 460,
    children,
    footer,
    onclose,
  }: {
    open: boolean;
    title: string;
    description?: string;
    width?: number;
    children: Snippet;
    footer?: Snippet;
    onclose?: () => void;
  } = $props();

  function close() {
    open = false;
    onclose?.();
  }

  function onKey(e: KeyboardEvent) {
    if (open && e.key === "Escape") {
      e.stopPropagation();
      close();
    }
  }

  function autofocus(node: HTMLElement) {
    queueMicrotask(() => {
      const target = node.querySelector<HTMLElement>("[data-autofocus], input, select, textarea, button.btn-primary");
      target?.focus();
    });
  }
</script>

<svelte:window onkeydown={onKey} />

{#if open}
  <div class="fixed inset-0 z-40 grid place-items-center p-6" transition:fade={{ duration: 100 }}>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="absolute inset-0 bg-black/25 dark:bg-black/45" onclick={close}></div>
    <div
      role="dialog"
      aria-modal="true"
      aria-label={title}
      use:autofocus
      class="relative flex max-h-full w-full flex-col overflow-hidden rounded-lg bg-float shadow-float"
      style="max-width: {width}px"
    >
      <div class="px-5 pt-4">
        <h2 class="text-[14px] font-semibold">{title}</h2>
        {#if description}<p class="mt-1 text-[13px] text-muted">{description}</p>{/if}
      </div>
      <div class="min-h-0 overflow-y-auto px-5 pt-3 pb-4 text-[13px] text-muted">
        {@render children()}
      </div>
      {#if footer}
        <div class="flex items-center justify-end gap-2 px-5 pb-4">
          {@render footer()}
        </div>
      {/if}
    </div>
  </div>
{/if}
