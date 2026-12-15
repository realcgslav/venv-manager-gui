<script lang="ts">
  import { Check, Copy } from "@lucide/svelte";
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import { api, type PythonEnv, type ShellCommand } from "../api";

  let { env }: { env: PythonEnv } = $props();
  let commands = $state<ShellCommand[]>([]);
  let copied = $state<string | null>(null);

  $effect(() => {
    api.activation(env).then((c) => (commands = c));
  });

  async function copy(cmd: string) {
    await writeText(cmd);
    copied = cmd;
    setTimeout(() => copied === cmd && (copied = null), 1400);
  }
</script>

<div class="h-full overflow-y-auto px-5 py-4">
  <p class="text-[13px] text-muted">
    {env.isVenv || env.kind === "conda"
      ? "Run one of these in a terminal to activate the environment."
      : "This is a base interpreter. Call it directly, or create a virtual environment from it."}
  </p>
  <dl class="mt-3 border-t border-line">
    {#each commands as c (c.shell)}
      <div class="group flex items-center gap-4 border-b border-line py-2">
        <dt class="w-24 shrink-0 text-[13px] text-muted">{c.shell}</dt>
        <dd class="selectable m-0 min-w-0 flex-1 truncate font-mono text-[12px]" title={c.command}>{c.command}</dd>
        <button class="tool opacity-0 group-hover:opacity-100 focus-visible:opacity-100" onclick={() => copy(c.command)}>
          {#if copied === c.command}<Check size={14} class="text-success" /> Copied{:else}<Copy size={14} /> Copy{/if}
        </button>
      </div>
    {/each}
  </dl>
</div>
