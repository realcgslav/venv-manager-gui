<script lang="ts">
  import { X } from "@lucide/svelte";
  import { fade } from "svelte/transition";
  import { flip } from "svelte/animate";
  import { app } from "../state.svelte";
</script>

<div class="pointer-events-none fixed bottom-4 left-1/2 z-50 flex w-[420px] max-w-[calc(100vw-2rem)] -translate-x-1/2 flex-col items-center gap-1.5">
  {#each app.toasts as toast (toast.id)}
    <div
      animate:flip={{ duration: 150 }}
      transition:fade={{ duration: 120 }}
      class="pointer-events-auto flex max-w-full items-start gap-3 rounded-lg bg-float py-2 pr-2 pl-3.5 shadow-float"
      role="status"
    >
      <div class="min-w-0 flex-1 py-px text-[13px]">
        <span class={toast.kind === "error" ? "text-danger" : ""}>{toast.title}</span>
        {#if toast.text}<span class="selectable break-words text-muted"> · {toast.text}</span>{/if}
      </div>
      <button class="tool tool-icon h-5! w-5!" aria-label="Dismiss" onclick={() => app.dismiss(toast.id)}><X size={13} /></button>
    </div>
  {/each}
</div>
