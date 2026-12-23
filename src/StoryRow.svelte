<script lang="ts">
  import type { Story } from "./api";
  import Summary from "./Summary.svelte";
  import { summaries } from "./summaries.svelte";
  import { ago, count, dotRadius, from, heatColor, measure } from "./format";

  interface Props {
    story: Story;
    now: number;
    onopen: (key: string, discussion: boolean) => void;
    /** Có thì hiện nút lưu/bỏ lưu. */
    onsave?: (key: string, saved: boolean) => void;
  }
  let { story: s, now, onopen, onsave }: Props = $props();
  let open = $state(false);
  let can = $derived(!!s.summary || summaries.status === "ready" || summaries.status === "low_power");
</script>

<div class="row">
  <button class="story" onclick={() => onopen(s.key, false)}>
    <svg width="28" height="28" viewBox="-14 -14 28 28" aria-hidden="true"><circle r={dotRadius(s.strength)} fill={heatColor(s.strength)} /></svg>
    <span class="text">
      <span class="title">{s.title}</span>
      <span class="meta"><b>{measure(s)}</b><span>{ago(s.createdAt, now)}</span><span class="domain">{from(s)}</span></span>
    </span>
  </button>
  {#if can}
  <button class="icon" aria-expanded={open} onclick={() => (open = !open)} title="Tóm tắt" aria-label="Tóm tắt">
    <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true"><path d="M2.5 4h11M2.5 8h11M2.5 12h6" /></svg>
  </button>
  {/if}
  {#if s.discussionUrl}
  <button class="icon" onclick={() => onopen(s.key, true)} title="Mở {count(s.comments)} bình luận" aria-label="Mở {count(s.comments)} bình luận">
    <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" aria-hidden="true"><path d="M2 3.5h12v8H7.5L4.5 14v-2.5H2z" /></svg>
  </button>
  {/if}
  {#if onsave}
    <button class="icon" aria-pressed={s.savedAt !== null} onclick={() => onsave(s.key, s.savedAt === null)} title={s.savedAt ? "Bỏ lưu" : "Lưu"} aria-label={s.savedAt ? "Bỏ lưu" : "Lưu"}>
      <svg width="15" height="15" viewBox="0 0 16 16" fill={s.savedAt ? "currentColor" : "none"} stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" aria-hidden="true"><path d="M4 2.5h8v11L8 10.5l-4 3z" /></svg>
    </button>
  {/if}
</div>
{#if open}<div class="summary"><Summary story={s} start /></div>{/if}

<style>
  .row { display: flex; align-items: center; gap: 2px; padding-right: 6px; border-radius: 10px; }
  .row:hover { background: var(--hover); }
  .story { display: flex; flex: 1; min-width: 0; align-items: center; gap: 8px; padding: 9px 4px 9px 8px; border-radius: 10px; }
  .story svg { flex: none; }
  .text { min-width: 0; }
  .title { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; font-weight: 600; overflow-wrap: anywhere; }
  .meta { display: flex; gap: 10px; margin-top: 3px; font-size: 11.5px; color: var(--ink-soft); white-space: nowrap; }
  .meta b { font: 600 11.5px var(--round); color: var(--ink); }
  .domain { overflow: hidden; text-overflow: ellipsis; }
  .summary { padding: 0 14px 12px 44px; }
  .icon[aria-expanded="true"] { color: var(--ink); }
  .icon { display: grid; place-items: center; flex: none; width: 32px; height: 32px; border-radius: 8px; color: var(--ink-soft); }
  .icon:hover { background: var(--hover); color: var(--ink); }
  .icon[aria-pressed="true"] { color: var(--ink); }
  @media (min-width: 900px) { .meta, .meta b { font-size: 12.5px; } }
</style>
