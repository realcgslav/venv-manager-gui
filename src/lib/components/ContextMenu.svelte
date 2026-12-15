<script lang="ts">
  import { tick } from "svelte";
  import { menu, type MenuItem } from "../contextMenu.svelte";

  let el: HTMLDivElement | undefined = $state();
  let left = $state(0);
  let top = $state(0);
  let active = $state(-1);

  const enabled = (i: number) => {
    const it = menu.items[i];
    return it !== "separator" && it.enabled !== false;
  };

  // Place at the pointer, flipping left/up when it would leave the window.
  $effect(() => {
    if (!menu.open) return;
    void menu.items;
    active = -1;
    left = menu.x;
    top = menu.y;
    tick().then(() => {
      if (!el) return;
      const { width, height } = el.getBoundingClientRect();
      const pad = 4;
      left = menu.x + width + pad > innerWidth ? Math.max(pad, menu.x - width) : menu.x;
      top = menu.y + height + pad > innerHeight ? Math.max(pad, menu.y - height) : menu.y;
      el.focus();
    });
  });

  function run(item: MenuItem) {
    if (item.enabled === false) return;
    menu.close();
    item.action();
  }

  function step(dir: number) {
    const n = menu.items.length;
    for (let k = 1; k <= n; k++) {
      const i = (((active < 0 && dir < 0 ? n : active) + dir * k) % n + n) % n;
      if (enabled(i)) return (active = i);
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") menu.close();
    else if (e.key === "ArrowDown") step(1);
    else if (e.key === "ArrowUp") step(-1);
    else if ((e.key === "Enter" || e.key === " ") && active >= 0) run(menu.items[active] as MenuItem);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  function onPointerDown(e: PointerEvent) {
    if (menu.open && el && !el.contains(e.target as Node)) menu.close();
  }
</script>

<svelte:window
  onpointerdowncapture={onPointerDown}
  onblur={() => menu.close()}
  onresize={() => menu.close()}
  onwheelcapture={(e) => menu.open && el && !el.contains(e.target as Node) && menu.close()}
/>

{#if menu.open}
  <div
    bind:this={el}
    role="menu"
    tabindex="-1"
    onkeydown={onKey}
    oncontextmenu={(e) => (e.preventDefault(), e.stopPropagation())}
    class="fixed z-[60] min-w-[200px] rounded-md bg-float p-1 text-[13px] shadow-float outline-none"
    style="left: {left}px; top: {top}px"
  >
    {#each menu.items as item, i (i)}
      {#if item === "separator"}
        <div class="mx-2 my-1 h-px bg-line" role="separator"></div>
      {:else}
        <button
          role="menuitem"
          tabindex="-1"
          disabled={item.enabled === false}
          onpointerenter={() => (active = item.enabled === false ? -1 : i)}
          onpointerleave={() => (active = -1)}
          onclick={() => run(item)}
          class="flex h-6 w-full items-center gap-6 rounded-[4px] px-2 text-left
            {item.enabled === false ? 'text-subtle' : active === i ? (item.danger ? 'bg-danger text-white' : 'bg-accent text-on-accent') : item.danger ? 'text-danger' : 'text-fg'}"
        >
          <span class="flex-1 truncate">{item.label}</span>
          {#if item.shortcut}<span class="text-[12px] opacity-60">{item.shortcut}</span>{/if}
        </button>
      {/if}
    {/each}
  </div>
{/if}
