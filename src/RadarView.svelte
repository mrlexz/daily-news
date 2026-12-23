<script lang="ts">
  import { onMount } from "svelte";
  import { MediaQuery } from "svelte/reactivity";
  import { api, type Feed, type Topic } from "./api";
  import { ago, count, dotRadius, from, heatColor, measure } from "./format";
  import Summary from "./Summary.svelte";
  import { labelArc, place, reach, sectors } from "./radar";

  let { run }: { run: (a: Promise<unknown>) => Promise<boolean> } = $props();

  const wide = new MediaQuery("min-width: 900px");
  let feed = $state<Feed | null>(null);
  let focus = $state<Topic | null>(null);
  let hovered = $state<string | null>(null);
  let picked = $state<string | null>(null);
  let width = $state(0);
  let height = $state(0);
  /** Vòng quét chạy đúng một lần khi mở. */
  let scanning = $state(true);

  let R = $derived(Math.max(90, Math.min(width, height) / 2 - 24));
  let stories = $derived(feed?.stories ?? []);
  let areas = $derived(sectors(stories, focus));
  let blips = $derived(feed ? place(stories, areas, R, feed.now, focus) : []);
  let shown = $derived(stories.find((s) => s.key === (hovered ?? picked)) ?? stories.find((s) => !focus || s.topic === focus));
  let listed = $derived(stories.filter((s) => !focus || s.topic === focus));
  let ring = $derived(blips.find((b) => b.story.key === shown?.key));

  const load = () => run(api.feed().then((f) => (feed = f)));
  onMount(() => {
    void load();
    const timer = setTimeout(() => (scanning = false), 1900);
    const sub = api.onChange(load);
    return () => {
      clearTimeout(timer);
      void sub.then((off) => off());
    };
  });

  function point(e: MouseEvent): [number, number] {
    const box = (e.currentTarget as Element).getBoundingClientRect();
    return [e.clientX - box.left - box.width / 2, e.clientY - box.top - box.height / 2];
  }
  function nearest([x, y]: [number, number]): string | null {
    let [best, min]: [string | null, number] = [null, 12];
    for (const b of blips) {
      const d = Math.hypot(b.x - x, b.y - y) - b.r;
      if (d < min) [best, min] = [b.story.key, d];
    }
    return best;
  }
  function onclick(e: MouseEvent) {
    const p = point(e);
    const key = nearest(p);
    if (key) return void (picked = key);
    if (Math.hypot(...p) > R + 24) return;
    const a = (Math.atan2(p[0], -p[1]) + Math.PI * 2) % (Math.PI * 2);
    toggle(areas.find((s) => a >= s.from && a < s.to)!.id);
  }
  function toggle(id: Topic) {
    focus = focus === id ? null : id;
    picked = hovered = null;
  }

  const save = () => { if (shown) void run(api.setSaved(shown.key, shown.savedAt === null)); };
  const open = (discussion = false) => { if (shown && (!discussion || shown.discussionUrl)) void run(api.open(shown.key, discussion)); };

  function onkeydown(e: KeyboardEvent) {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    if (document.activeElement?.matches("button, [role=button]") && e.key === "Enter") return;
    const list = listed;
    const i = list.findIndex((s) => s.key === shown?.key);
    if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
      if (!list.length) return;
      hovered = null;
      picked = list[(i + (e.key === "ArrowRight" ? 1 : -1) + list.length) % list.length].key;
    } else if (e.key === "Enter") open();
    else if (e.key === "c") open(true);
    else if (e.key === "s") save();
    else if (e.key === "Escape" && focus) toggle(focus);
    else return;
    e.preventDefault();
  }

  const line = (a: number) => ({ x: Math.sin(a) * R, y: -Math.cos(a) * R });
</script>

<svelte:window {onkeydown} />

<section>
  <div class="plot" bind:clientWidth={width} bind:clientHeight={height}>
    {#if feed && width}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <svg viewBox="{-width / 2} {-height / 2} {width} {height}" {width} {height} {onclick} onmousemove={(e) => (hovered = nearest(point(e)))} onmouseleave={() => (hovered = null)}>
        <circle class="disc" r={R} />
        {#each [6, 12] as h (h)}
          <circle class="grid" r={reach(h * 3600, R)} />
        {/each}
        {#each areas as a (a.id)}
          <line class="grid" x2={line(a.from).x} y2={line(a.from).y} />
          <path id="arc-{a.id}" d={labelArc(a, R)} fill="none" />
          <text
            class={["label", { off: focus !== null && focus !== a.id }]}
            role="button"
            tabindex="0"
            aria-pressed={focus === a.id}
            aria-label="{a.label}, {a.count} tin"
            onclick={(e) => { e.stopPropagation(); toggle(a.id); }}
            onkeydown={(e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); e.stopPropagation(); toggle(a.id); } }}
          >
            <textPath href="#arc-{a.id}" startOffset="50%" text-anchor="middle">{a.label} <tspan>{a.count}</tspan></textPath>
          </text>
        {/each}
        {#each blips as b (b.story.key)}
          <g class={["blip", { scanning, seen: b.story.read || b.story.dismissed, off: focus !== null && focus !== b.story.topic }]} style:transform="translate({b.x.toFixed(1)}px, {b.y.toFixed(1)}px)" style:--wait="{((b.angle / Math.PI / 2) * 1.3).toFixed(2)}s">
            {#if b.story.velocity >= 10}
              <circle class="wave" r={b.r} stroke={heatColor(b.story.strength)} style:animation-duration="{Math.max(1.1, 3 - b.story.velocity / 40)}s" />
            {/if}
            <circle class="dot" r={b.r} fill={heatColor(b.story.strength)} />
          </g>
        {/each}
        {#if ring}<circle class="ring" cx={ring.x} cy={ring.y} r={ring.r + 3.5} />{/if}
        <circle class="now" r="3" />
        {#each [6, 12] as h (h)}<text class="hour" y={-reach(h * 3600, R) + 4}>{h}h</text>{/each}
      </svg>
      {#if scanning}<div class="sweep" style:width="{R * 2}px" style:height="{R * 2}px"></div>{/if}
    {/if}
  </div>

  {#if feed && shown}
    <div class="side">
    <div class="panel">
      <h2>{shown.title}</h2>
      <p class="meta">{measure(shown)}, {ago(shown.createdAt, feed.now)}, {from(shown)}</p>
      <div class="why">
        {#key shown.key}<Summary story={shown} />{/key}
        <h3>Vì sao bạn thấy tin này</h3>
        <ul>{#each shown.reasons.slice(0, 3) as r (r)}<li>{r}</li>{/each}</ul>
      </div>
      <div class="actions">
        <button class="main" onclick={() => open()}>Đọc bài <kbd>↵</kbd></button>
        {#if shown.discussionUrl}<button onclick={() => open(true)}>{count(shown.comments)} bình luận <kbd>C</kbd></button>{/if}
        <button onclick={save} aria-pressed={shown.savedAt !== null}>{shown.savedAt ? "Bỏ lưu" : "Lưu"} <kbd>S</kbd></button>
      </div>
    </div>
    {#if wide.current}
      <h3 class="heading">{focus ? areas.find((a) => a.id === focus)?.label : "Nóng nhất 24 giờ qua"}</h3>
      <ol>
        {#each listed as s (s.key)}
          <li>
            <button class={{ current: s.key === shown.key, seen: s.read || s.dismissed }} aria-pressed={s.key === shown.key} onclick={() => { hovered = null; picked = s.key; }} ondblclick={() => open()}>
              <svg width="24" height="24" viewBox="-14 -14 28 28" aria-hidden="true"><circle r={dotRadius(s.strength)} fill={heatColor(s.strength)} /></svg>
              <span class="title">{s.title}</span>
              <span class="amount">{measure(s)}</span>
            </button>
          </li>
        {/each}
      </ol>
    {/if}
    </div>
  {:else if feed}
    <p class="empty">Chưa có tin AI nào trong 24 giờ qua.</p>
  {/if}
</section>

<style>
  section { display: flex; flex-direction: column; height: 100%; user-select: none; -webkit-user-select: none; }
  .plot { position: relative; flex: 1; min-height: 0; overflow: hidden; }
  .plot svg { position: absolute; inset: 0; display: block; }
  .disc { fill: var(--hover); }
  .grid { fill: none; stroke: var(--line); }
  line.grid { transition: all 0.45s; }
  .now { fill: var(--ink); }
  .hour { font: 10.5px var(--round); fill: var(--ink-soft); text-anchor: middle; paint-order: stroke; stroke: var(--window); stroke-width: 3px; pointer-events: none; }
  .label { font: 600 13px var(--round); fill: var(--ink); cursor: default; }
  .label tspan { font-weight: 500; fill: var(--ink-soft); }
  .label:hover, .label:focus-visible { text-decoration: underline; outline: none; }
  .label.off { opacity: 0.5; }
  .blip { transition: transform 0.45s cubic-bezier(0.2, 0.8, 0.3, 1), opacity 0.3s; pointer-events: none; }
  .blip circle { transition: r 0.45s; }
  .blip.seen { opacity: 0.35; }
  .blip.off { opacity: 0.25; }
  .scanning .dot { animation: appear 0.45s cubic-bezier(0.3, 1.5, 0.5, 1) var(--wait) backwards; }
  .scanning .wave { visibility: hidden; }
  @keyframes appear { from { transform: scale(0); } }
  .wave { fill: none; stroke-width: 2; animation: wave 2s ease-out infinite; }
  @keyframes wave { from { transform: scale(1); opacity: 0.9; } to { transform: scale(2.1); opacity: 0; } }
  .ring { fill: none; stroke: var(--ink); stroke-width: 1.8; pointer-events: none; }
  .sweep { position: absolute; top: 50%; left: 50%; border-radius: 50%; pointer-events: none; background: conic-gradient(from 0deg, transparent 78%, rgb(255 146 56 / 0.4)); animation: sweep 1.3s linear forwards; }
  @keyframes sweep { from { transform: translate(-50%, -50%); } 92% { opacity: 1; } to { transform: translate(-50%, -50%) rotate(360deg); opacity: 0; } }

  .panel { flex: none; display: flex; flex-direction: column; height: 214px; padding: 12px 24px 16px; border-top: 1px solid var(--line); }
  h2 { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; margin: 0; font: 700 16px/1.25 var(--round); overflow-wrap: anywhere; }
  .meta { margin: 3px 0 0; font-size: 12px; color: var(--ink-soft); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .why { flex: 1; min-height: 0; margin-top: 4px; overflow-y: auto; font-size: 12.5px; }
  h3 { margin: 0 0 1px; font-size: 12.5px; font-weight: 600; }
  ul { margin: 0; padding: 0; list-style: none; color: var(--ink-soft); }
  .actions { padding-top: 10px; display: flex; gap: 8px; }
  .actions button { padding: 7px 13px; border-radius: 16px; background: var(--hover); font-weight: 600; white-space: nowrap; }
  .actions button:hover { background: var(--line); }
  .actions .main { background: var(--ink); color: var(--paper); }
  .actions .main:hover { background: var(--ink); opacity: 0.85; }
  kbd { font: 500 12px var(--round); opacity: 0.6; margin-left: 2px; }
  .empty { display: grid; place-items: center; flex: 1; margin: 0; color: var(--ink-soft); }
  .side { flex: none; }
  .heading { margin: 0; padding: 14px 24px 6px; font: 700 16px/1.25 var(--round); }
  ol { flex: 1; min-height: 0; margin: 0; padding: 0 14px 16px; list-style: none; overflow-y: auto; }
  ol button { display: flex; align-items: center; gap: 10px; width: 100%; padding: 7px 10px; border-radius: 10px; }
  ol button:hover { background: var(--hover); }
  ol .current { background: var(--hover); }
  ol svg { flex: none; }
  .title { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 500; }
  .seen .title { color: var(--ink-soft); }
  .amount { flex: none; font-size: 12px; color: var(--ink-soft); }
  @media (min-width: 900px) {
    section { flex-direction: row; }
    .plot { min-width: 0; }
    .side { display: flex; flex-direction: column; flex: 0 0 40%; max-width: 560px; min-height: 0; border-left: 1px solid var(--line); }
    .panel { height: 48%; border-top: 0; border-bottom: 1px solid var(--line); }
    h2 { -webkit-line-clamp: 3; line-clamp: 3; font-size: 22px; }
    .meta { font-size: 13px; }
    .why, .why h3 { font-size: 14px; }
    .why { margin-top: 8px; }
    .why h3 { margin-top: 12px; }
    .label { font-size: 15px; }
  }
  @media (prefers-reduced-motion: reduce) {
    .blip, .blip circle, line.grid { transition: none; }
    .scanning .dot { animation: none; }
    .scanning .wave { visibility: visible; }
    .wave { animation: none; transform: scale(1.35); opacity: 0.7; }
    .sweep { display: none; }
  }
</style>
