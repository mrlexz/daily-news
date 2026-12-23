<script lang="ts">
  import { api, type Story } from "./api";
  import { summaries } from "./summaries.svelte";

  interface Props {
    story: Story;
    /** Tin này được tóm tắt sẵn ở chế độ nền. */
    auto?: boolean;
    /** Tóm tắt ngay khi hiện ra. */
    start?: boolean;
  }
  let { story, auto = false, start = false }: Props = $props();

  let fresh = $state<string | null>(null);
  let failure = $state<string | null>(null);
  let working = $state(false);
  let text = $derived(fresh ?? story.summary);
  let error = $derived(working ? null : (failure ?? story.summaryError));
  let usable = $derived(summaries.status === "ready" || summaries.status === "low_power");
  let waiting = $derived(working || (auto && summaries.auto && summaries.status === "ready" && !error));

  async function go() {
    working = true;
    failure = null;
    try {
      fresh = await api.summarize(story.key);
    } catch (e) {
      failure = String(e);
    }
    working = false;
  }
  $effect(() => {
    if (start && !text && !error && !working && usable) void go();
  });
</script>

{#if text}
  <p class="text">{text}</p>
  <p class="note">AI tóm tắt theo lời bài viết, có thể sai.</p>
{:else if error}
  <p class="note">{error}. {#if usable}<button onclick={go}>Thử lại</button>{/if}</p>
{:else if waiting}
  <p class="note" role="status">Đang tóm tắt…</p>
{:else if usable}
  <p class="note"><button onclick={go}>Tóm tắt tiếng Việt</button></p>
{/if}

<style>
  .text { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: var(--summary-lines, 12); line-clamp: var(--summary-lines, 12); overflow: hidden; margin: 10px 0 0; line-height: 1.45; user-select: text; -webkit-user-select: text; }
  .note { margin: 6px 0 0; font-size: 12px; opacity: 0.75; }
  button { color: inherit; text-decoration: underline; }
</style>
