<script lang="ts">
  import { ago } from "./format";

  let { history, now }: { history: [number, number][]; now: number } = $props();
  const W = 320;
  const H = 54;

  let shape = $derived.by(() => {
    const [start] = history[0];
    const span = Math.max(1, history[history.length - 1][0] - start);
    const max = Math.max(...history.map((h) => h[1]), 1);
    const pts = history.map(([at, p]) => [((at - start) / span) * (W - 12) + 2, H - 4 - (p / max) * (H - 14)]);
    return { line: pts.map((p) => p.map((n) => n.toFixed(1)).join(",")).join(" "), end: pts[pts.length - 1] };
  });
</script>

<figure>
  <svg viewBox="0 0 {W} {H}" aria-hidden="true">
    <polyline points={shape.line} />
    <circle cx={shape.end[0]} cy={shape.end[1]} r="5" />
  </svg>
  <figcaption><span>Đăng {ago(history[0][0], now)}</span><span>bây giờ</span></figcaption>
</figure>

<style>
  figure { margin: 0; }
  svg { display: block; width: 100%; overflow: visible; }
  polyline { fill: none; stroke: currentColor; stroke-width: 2.5; stroke-linejoin: round; stroke-linecap: round; }
  circle { fill: currentColor; }
  figcaption { display: flex; justify-content: space-between; margin-top: 4px; font-size: 12px; }
</style>
