<script lang="ts">
  import { CircleCheck, CircleX, LoaderCircle } from "@lucide/svelte";
  import { app } from "../state.svelte";

  let scroller: HTMLDivElement | undefined = $state();
  let elapsed = $state(0);

  $effect(() => {
    void app.log.length;
    void app.log.at(-1)?.text.length;
    if (scroller) scroller.scrollTop = scroller.scrollHeight;
  });

  $effect(() => {
    if (!app.job) return;
    const started = app.job.started;
    const t = setInterval(() => (elapsed = (Date.now() - started) / 1000), 100);
    return () => clearInterval(t);
  });

  const color: Record<string, string> = {
    stdout: "text-fg/85",
    stderr: "text-muted",
    cmd: "text-fg",
    error: "text-danger",
  };
</script>

<div class="flex h-full min-h-0 flex-col">
  <div class="flex h-10 shrink-0 items-center gap-2 pr-3 pl-5">
    {#if app.job}
      <LoaderCircle size={14} class="animate-spin text-muted" />
      <span class="truncate text-[13px]">{app.job.title}</span>
      <span class="text-[12px] text-subtle">{elapsed.toFixed(1)} s</span>
    {:else if app.lastJob}
      {#if app.lastJob.ok}<CircleCheck size={14} class="text-success" />{:else}<CircleX size={14} class="text-danger" />{/if}
      <span class="truncate text-[13px]">{app.lastJob.title}</span>
      <span class="text-[12px] text-subtle">
        {app.lastJob.ok ? "Finished" : app.lastJob.cancelled ? "Cancelled" : "Failed"} in {app.lastJob.seconds.toFixed(1)} s
      </span>
    {:else}
      <span class="text-[13px] text-subtle">Nothing has run in this session.</span>
    {/if}
    <div class="flex-1"></div>
    {#if app.job}
      <button class="btn" onclick={() => app.cancelJob()}>Stop</button>
    {/if}
    <button class="tool" disabled={!app.log.length || !!app.job} onclick={() => (app.log = [])}>Clear</button>
  </div>

  <div
    bind:this={scroller}
    class="selectable min-h-0 flex-1 overflow-y-auto border-t border-line bg-code px-5 py-3 font-mono text-[12px] leading-[1.55]"
  >
    {#each app.log as line (line.id)}
      {#if line.kind === "title"}
        <div class="mt-3 text-subtle first:mt-0">$ {line.text}</div>
      {:else if line.kind === "ok"}
        <div class="mb-3 text-success">{line.text}</div>
      {:else if line.kind === "fail"}
        <div class="mb-3 text-danger">{line.text}</div>
      {:else}
        <pre class="m-0 font-mono whitespace-pre-wrap break-words {color[line.kind]}">{line.text}</pre>
      {/if}
    {/each}
  </div>
</div>
