<script lang="ts">
  import { onMount } from "svelte";
  import { api, type Results } from "./api";
  import StoryRow from "./StoryRow.svelte";

  let { run }: { run: (a: Promise<unknown>) => Promise<boolean> } = $props();
  let results = $state<Results | null>(null);

  const load = () => run(api.saved().then((r) => (results = r)));
  onMount(load);

  /** Tin vừa bỏ lưu vẫn nằm tại chỗ cho tới khi rời mục, để lỡ tay thì bấm lưu lại. */
  async function save(key: string, saved: boolean) {
    const story = results?.stories.find((s) => s.key === key);
    if (story && (await run(api.setSaved(key, saved)))) story.savedAt = saved ? Math.floor(Date.now() / 1000) : null;
  }
</script>

{#if results?.stories.length}
  <ul>
    {#each results.stories as s (s.key)}
      <li><StoryRow story={s} now={results.now} onopen={(k, d) => run(api.open(k, d))} onsave={save} /></li>
    {/each}
  </ul>
{:else if results}
  <p>Chưa lưu tin nào. Vuốt phải một thẻ trong Deck để lưu.</p>
{/if}

<style>
  ul { height: 100%; margin: 0; padding: 4px 12px 16px; list-style: none; overflow-y: auto; }
  p { display: grid; place-items: center; height: 100%; margin: 0; padding: 0 60px; text-align: center; color: var(--ink-soft); }
  @media (min-width: 900px) { ul { padding-inline: max(12px, calc(50% - 420px)); } }
</style>
