<script lang="ts">
  import { onMount } from "svelte";
  import { api, type Results } from "./api";
  import StoryRow from "./StoryRow.svelte";

  let { run }: { run: (a: Promise<unknown>) => Promise<boolean> } = $props();
  let query = $state("");
  let results = $state<Results | null>(null);
  let latest = 0;

  $effect(() => {
    const q = query.trim();
    const id = ++latest;
    if (!q) {
      results = null;
      return;
    }
    const timer = setTimeout(() => {
      // Chỉ nhận kết quả của lần gõ cuối cùng.
      void run(api.search(q).then((r) => { if (id === latest) results = r; }));
    }, 120);
    return () => clearTimeout(timer);
  });

  async function save(key: string, saved: boolean) {
    const story = results?.stories.find((s) => s.key === key);
    if (story && (await run(api.setSaved(key, saved)))) story.savedAt = saved ? Math.floor(Date.now() / 1000) : null;
  }
  let input: HTMLInputElement;
  onMount(() => input.focus());
</script>

<section>
  <input type="search" bind:value={query} bind:this={input} placeholder="Từ trong tiêu đề hoặc tên miền" aria-label="Tìm tin" spellcheck="false" autocomplete="off" />
  {#if results?.stories.length}
    <ul>
      {#each results.stories as s (s.key)}
        <li><StoryRow story={s} now={results.now} onopen={(k, d) => run(api.open(k, d))} onsave={save} /></li>
      {/each}
    </ul>
    {#if results.stories.length === 100}<p class="note">Đang hiện 100 tin mới nhất. Thêm từ để thu hẹp.</p>{/if}
  {:else}
    <p class="empty">{results ? "Không có tin nào khớp. Thử ít từ hơn hoặc viết ngắn lại." : "Tìm trong mọi tin AI app đã lấy về từ khi cài đặt."}</p>
  {/if}
</section>

<style>
  section { display: flex; flex-direction: column; height: 100%; }
  input { flex: none; margin: 4px 20px 8px; padding: 9px 14px; border: 1px solid var(--line); border-radius: 12px; background: var(--hover); color: inherit; font: inherit; font-size: 14px; }
  input:focus-visible { outline-offset: 0; }
  ul { flex: 1; min-height: 0; margin: 0; padding: 0 12px 8px; list-style: none; overflow-y: auto; }
  .empty { display: grid; place-items: center; flex: 1; margin: 0; padding: 0 60px 60px; text-align: center; color: var(--ink-soft); }
  .note { margin: 0; padding: 8px 20px; font-size: 12px; color: var(--ink-soft); }
  @media (min-width: 900px) { ul { padding-inline: max(12px, calc(50% - 420px)); } input { width: 824px; max-width: calc(100% - 40px); align-self: center; padding: 12px 18px; font-size: 16px; } }
</style>
