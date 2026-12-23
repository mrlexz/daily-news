<script lang="ts">
  interface Props {
    label: string;
    hint: string;
    words: string[];
    onchange: (words: string[]) => void;
  }
  let { label, hint, words, onchange }: Props = $props();
  let draft = $state("");

  function add(e: SubmitEvent) {
    e.preventDefault();
    const w = draft.trim();
    if (!w) return;
    if (!words.some((o) => o.toLowerCase() === w.toLowerCase())) onchange([...words, w]);
    draft = "";
  }
</script>

<div class="field">
  <h3>{label}</h3>
  <p>{hint}</p>
  <form onsubmit={add}>
    <input bind:value={draft} maxlength="60" aria-label={label} placeholder="Nhập từ rồi nhấn Enter" spellcheck="false" autocomplete="off" />
    <button disabled={!draft.trim()}>Thêm</button>
  </form>
  {#if words.length}
    <ul>
      {#each words as w (w)}
        <li>{w}<button onclick={() => onchange(words.filter((o) => o !== w))} aria-label="Xóa {w}" title="Xóa">×</button></li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .field { padding: 14px 0; border-top: 1px solid var(--line); }
  h3 { margin: 0; font-size: 13px; font-weight: 600; }
  p { margin: 2px 0 8px; font-size: 12px; color: var(--ink-soft); }
  form { display: flex; gap: 8px; }
  input { flex: 1; min-width: 0; padding: 6px 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--hover); color: inherit; font: inherit; }
  form button { padding: 6px 12px; border-radius: 8px; background: var(--hover); font-weight: 600; }
  form button:disabled { opacity: 0.45; }
  ul { display: flex; flex-wrap: wrap; gap: 6px; margin: 10px 0 0; padding: 0; list-style: none; }
  li { display: flex; align-items: center; padding: 3px 4px 3px 11px; border-radius: 14px; background: var(--hover); }
  li button { width: 22px; height: 22px; border-radius: 50%; text-align: center; color: var(--ink-soft); }
  li button:hover { color: var(--ink); background: var(--hover); }
</style>
