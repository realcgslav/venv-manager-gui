<script lang="ts">
  import type { Snippet } from "svelte";
  import Dialog from "./Dialog.svelte";

  let {
    open = $bindable(false),
    title,
    confirmLabel,
    onconfirm,
    children,
  }: {
    open: boolean;
    title: string;
    confirmLabel: string;
    onconfirm: () => void;
    children: Snippet;
  } = $props();
</script>

<Dialog bind:open {title} width={440}>
  {@render children()}
  {#snippet footer()}
    <button class="btn" onclick={() => (open = false)}>Cancel</button>
    <button
      class="btn btn-danger"
      data-autofocus
      onclick={() => {
        open = false;
        onconfirm();
      }}>{confirmLabel}</button
    >
  {/snippet}
</Dialog>
