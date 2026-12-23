<script lang="ts">
  import { api, type Deck } from "./api";
  import StoryRow from "./StoryRow.svelte";

  let { deck, run }: { deck: Deck; run: (a: Promise<unknown>) => Promise<boolean> } = $props();
  const names = ["CN", "T2", "T3", "T4", "T5", "T6", "T7"];
  let saved = $derived(deck.cards.filter((c) => c.decision));
  const weekday = (day: string) => names[new Date(`${day}T12:00:00`).getDay()];
</script>

<div class="done">
  <h2>Hết thẻ hôm nay</h2>
  <p>
    {saved.length ? `Bạn đã lưu ${saved.length} trên ${deck.cards.length} tin.` : `Bạn đã xem ${deck.cards.length} tin và không lưu tin nào.`}
    Thẻ mới có vào sáng mai.
  </p>
  <div class="week">
    {#each deck.week as d (d.day)}
      <span class={{ on: d.done }}><i></i>{weekday(d.day)}</span>
    {/each}
  </div>
  <p class="streak">{deck.streak > 1 ? `${deck.streak} ngày liên tiếp xem hết thẻ` : "Quay lại ngày mai để bắt đầu chuỗi ngày đọc"}</p>
  {#if saved.length}
    <ul>
      {#each saved as s (s.key)}
        <li><StoryRow story={s} now={deck.now} onopen={(k, d) => run(api.open(k, d))} /></li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .done { display: flex; flex-direction: column; flex: 1; min-height: 0; width: 100%; padding-top: 28px; }
  h2 { margin: 0 0 6px; font: 700 28px/1.2 var(--round); }
  p { margin: 0; color: var(--ink-soft); }
  .week { display: flex; justify-content: space-between; max-width: 340px; margin: 26px 0 10px; }
  .week span { display: grid; justify-items: center; gap: 6px; font-size: 12px; color: var(--ink-soft); }
  i { width: 26px; height: 26px; border-radius: 50%; border: 2px solid var(--line); }
  .on i { border-color: transparent; background: rgb(255 146 56); }
  .streak { color: var(--ink); font-weight: 600; }
  @media (min-width: 900px) {
    .done { max-width: 520px; padding-top: 80px; }
    h2 { font-size: 40px; }
    p { font-size: 15px; }
    /* Danh sách bên cạnh đã có các tin này. */
    .done ul { display: none; }
  }
  ul { flex: 1; min-height: 0; margin: 20px -10px 0; padding: 0; list-style: none; overflow-y: auto; }
</style>
