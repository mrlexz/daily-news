<script lang="ts">
  import type { Story } from "./api";
  import { ago, count, dotRadius, from, heatColor, measure, warmth } from "./format";

  interface Props {
    stories: Story[];
    total: number;
    now: number;
    active: string | null;
    onselect: (key: string | null) => void;
    onopen: (key: string) => void;
  }
  let { stories, total, now, active, onselect, onopen }: Props = $props();

  const W = 380;
  const PAD = 16;
  const BASE = 86;
  const DAY = 86400;
  const x = (at: number) => PAD + (1 - Math.min(1, (now - at) / DAY)) * (W - 2 * PAD);
  const y = (points: number) => BASE - 8 - warmth(points) * (BASE - 26);

  let byTime = $derived([...stories].sort((a, b) => a.createdAt - b.createdAt));
  // Chấm to vẽ trước để chấm nhỏ không bị che.
  let bySize = $derived([...stories].sort((a, b) => b.strength - a.strength));
  let current = $derived(stories.find((s) => s.key === active));
  let ticks = $derived.by(() => {
    const d = new Date(now * 1000);
    d.setMinutes(0, 0, 0);
    d.setHours(d.getHours() - (d.getHours() % 6));
    const out: { at: number; label: string }[] = [];
    for (let at = d.getTime() / 1000; at > now - DAY; at -= 6 * 3600) {
      const px = x(at);
      if (px > 30 && px < W - 76) out.push({ at, label: `${new Date(at * 1000).getHours()}h` });
    }
    return out;
  });

  /** Chọn chấm gần con trỏ nhất, để không phải nhắm trúng chấm nhỏ. */
  function nearest(e: MouseEvent): string | null {
    const box = (e.currentTarget as Element).getBoundingClientRect();
    const [mx, my] = [e.clientX - box.left, e.clientY - box.top];
    let best: string | null = null;
    let min = 22;
    for (const s of stories) {
      const d = Math.hypot(x(s.createdAt) - mx, y(s.strength) - my) - dotRadius(s.strength);
      if (d < min) [min, best] = [d, s.key];
    }
    return best;
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Enter" && active) return onopen(active);
    const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    if (!step || !byTime.length) return;
    e.preventDefault();
    const i = byTime.findIndex((s) => s.key === active);
    const next = i < 0 ? byTime.length - 1 : Math.min(byTime.length - 1, Math.max(0, i + step));
    onselect(byTime[next].key);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="strip"
  role="application"
  tabindex="0"
  aria-label="Tin AI trong 24 giờ qua. Dùng phím trái, phải để chọn tin, Enter để mở."
  {onkeydown}
  onmousemove={(e) => onselect(nearest(e))}
  onmouseleave={() => onselect(null)}
  onclick={(e) => {
    const key = nearest(e);
    if (key) onopen(key);
  }}
>
  <svg width={W} height="104" aria-hidden="true">
    <line x1={PAD} x2={W - PAD} y1={BASE} y2={BASE} />
    {#each ticks as t (t.at)}
      <text x={x(t.at)} y="100" text-anchor="middle">{t.label}</text>
    {/each}
    <text x={W - PAD} y="100" text-anchor="end">bây giờ</text>
    {#each bySize as s (s.key)}
      <circle
        cx={x(s.createdAt)}
        cy={y(s.strength)}
        r={dotRadius(s.strength)}
        fill={heatColor(s.strength)}
        class={{ dim: active !== null && active !== s.key }}
      />
    {/each}
    {#if current}
      <circle class="ring" cx={x(current.createdAt)} cy={y(current.strength)} r={dotRadius(current.strength) + 3} />
    {/if}
  </svg>
</div>
<p class="readout" aria-live="polite">
  {#if current}
    <span class="title">{current.title}</span>
    <span class="meta">{measure(current)}, {ago(current.createdAt, now)}</span>
  {:else}
    <span class="meta">{count(total)} tin AI trong 24 giờ. Rê qua các chấm để xem.</span>
  {/if}
</p>

<style>
  .strip { height: 104px; }
  svg { display: block; }
  line { stroke: var(--line); }
  text { font: 10.5px var(--round); fill: var(--ink-soft); }
  circle { opacity: 0.88; transition: opacity 0.15s, r 0.4s, cy 0.4s; }
  .dim { opacity: 0.3; }
  .ring { fill: none; stroke: var(--ink); stroke-width: 1.5; opacity: 1; transition: none; }
  .readout { display: flex; gap: 8px; height: 26px; margin: 0; padding: 4px 16px 0; font-size: 12px; }
  .title { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .meta { flex: none; color: var(--ink-soft); }
  @media (prefers-reduced-motion: reduce) { circle { transition: none; } }
</style>
