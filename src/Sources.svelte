<script lang="ts">
  import { api, type Settings, type SettingsView } from "./api";
  import { count } from "./format";

  interface Props {
    view: SettingsView;
    update: (patch: Partial<Settings>) => void;
  }
  let { view, update }: Props = $props();
  let s = $derived(view.settings);

  const FIXED = [
    { id: "hackernews", name: "Hacker News", about: "Tin được cộng đồng bình chọn" },
    { id: "papers", name: "Hugging Face Papers", about: "Bài arXiv được chọn mỗi ngày" },
    { id: "github", name: "GitHub", about: "Repo mới về LLM đang được gắn sao" },
  ] as const;

  let draft = $state("");
  let adding = $state(false);
  let message = $state<{ text: string; bad: boolean } | null>(null);

  async function add(e: SubmitEvent) {
    e.preventDefault();
    const url = draft.trim();
    if (!url || adding) return;
    adding = true;
    message = null;
    try {
      const name = await api.addFeed(url);
      message = { text: `Đã thêm ${name}.`, bad: false };
      draft = "";
    } catch (err) {
      message = { text: String(err), bad: true };
    }
    adding = false;
  }

  const setFeed = (url: string, patch: { enabled?: boolean; aiOnly?: boolean }) =>
    update({ feeds: s.feeds.map((f) => (f.url === url ? { ...f, ...patch } : f)) });
  const remove = (url: string) => update({ feeds: s.feeds.filter((f) => f.url !== url) });

  const today = (name: string) => `${count(view.counts[name] ?? 0)} tin trong 24 giờ`;
</script>

{#snippet detail(id: string, on: boolean, text: string)}
  {#if on && view.sourceErrors[id]}
    <small class="bad">{view.sourceErrors[id]}. App sẽ tự thử lại.</small>
  {:else}
    <small>{text}</small>
  {/if}
{/snippet}

<div class="field">
  <h3>Nguồn tin</h3>
  <ul>
    {#each FIXED as f (f.id)}
      <li>
        <label>
          <span>{f.name}{@render detail(f.id, s[f.id], s[f.id] ? `${f.about}, ${today(f.name)}` : f.about)}</span>
          <input type="checkbox" checked={s[f.id]} onchange={(e) => update({ [f.id]: e.currentTarget.checked })} />
        </label>
      </li>
    {/each}
    {#each s.feeds as f (f.url)}
      <li>
        <label>
          <span>{f.name}{@render detail(`rss:${f.url}`, f.enabled, f.enabled ? today(f.name) : "Đang tắt")}</span>
          <input type="checkbox" checked={f.enabled} onchange={(e) => setFeed(f.url, { enabled: e.currentTarget.checked })} />
        </label>
        {#if f.custom}
          <div class="own">
            <label><input type="checkbox" checked={f.aiOnly} onchange={(e) => setFeed(f.url, { aiOnly: e.currentTarget.checked })} /> Chỉ lấy tin AI</label>
            <button onclick={() => remove(f.url)} aria-label="Xóa nguồn {f.name}">Xóa nguồn</button>
          </div>
        {/if}
      </li>
    {/each}
  </ul>
  <form onsubmit={add}>
    <input bind:value={draft} aria-label="Địa chỉ trang hoặc RSS" placeholder="Địa chỉ blog hoặc RSS" spellcheck="false" autocomplete="off" maxlength="500" />
    <button disabled={!draft.trim() || adding}>{adding ? "Đang kiểm tra…" : "Thêm nguồn"}</button>
  </form>
  <p class={{ bad: message?.bad }} aria-live="polite">{message?.text ?? ""}</p>
</div>

<style>
  .field { padding: 14px 0 8px; border-top: 1px solid var(--line); }
  h3 { margin: 0 0 4px; font-size: 13px; font-weight: 600; }
  ul { margin: 0; padding: 0; list-style: none; }
  li > label { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 5px 0; }
  li span { min-width: 0; overflow-wrap: anywhere; }
  small { display: block; font-size: 12px; color: var(--ink-soft); }
  .own { display: flex; justify-content: space-between; gap: 12px; padding: 0 0 6px; font-size: 12px; }
  .own label { display: flex; align-items: center; gap: 6px; }
  .own button { text-decoration: underline; color: var(--ink); }
  input[type="checkbox"] { flex: none; width: 16px; height: 16px; margin: 0; accent-color: var(--focus); }
  .own input[type="checkbox"] { width: 13px; height: 13px; }
  form { display: flex; gap: 8px; margin-top: 8px; }
  form input { flex: 1; min-width: 0; padding: 6px 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--hover); color: inherit; font: inherit; }
  form button { flex: none; padding: 6px 12px; border-radius: 8px; background: var(--hover); font-weight: 600; }
  form button:disabled { opacity: 0.45; }
  p { min-height: 18px; margin: 6px 0 0; font-size: 12px; color: var(--ink-soft); }
  .bad { color: var(--danger); }
</style>
