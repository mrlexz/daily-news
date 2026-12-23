<script lang="ts">
  import { onMount } from "svelte";
  import { flip } from "svelte/animate";
  import { api, type Feed } from "./api";
  import { ago, count, dotRadius, from, heatColor, measure } from "./format";
  import Timeline from "./Timeline.svelte";

  let feed = $state<Feed | null>(null);
  let failure = $state<string | null>(null);
  let active = $state<string | null>(null);
  let list = $state<HTMLElement>();
  const motion = matchMedia("(prefers-reduced-motion: reduce)").matches ? 0 : 300;

  let top = $derived(feed?.stories.slice(0, 5) ?? []);
  let status = $derived.by(() => {
    if (!feed) return "";
    if (feed.syncing) return "Đang cập nhật…";
    if (feed.error) return `${feed.error}. App sẽ tự thử lại.`;
    return feed.lastSync ? `Cập nhật ${ago(feed.lastSync, feed.now)}` : "";
  });

  async function run(action: Promise<unknown>) {
    try {
      await action;
      failure = null;
    } catch (e) {
      failure = String(e);
    }
  }
  const load = () => run(api.feed().then((f) => { feed = f; }));
  const open = (key: string, discussion = false) => run(api.open(key, discussion));

  onMount(() => {
    void load();
    const subs = [api.onChange(load), api.onShown(load)];
    return () => subs.forEach((s) => void s.then((off) => off()));
  });

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape") return void api.hide();
    if (e.metaKey && e.key === "r") {
      e.preventDefault();
      return void api.sync();
    }
    const step = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (!step || !list) return;
    e.preventDefault();
    const rows = [...list.querySelectorAll<HTMLElement>(".story")];
    const i = rows.findIndex((r) => r.parentElement?.contains(document.activeElement));
    rows[Math.min(rows.length - 1, Math.max(0, i + step))]?.focus();
  }
</script>

<svelte:window {onkeydown} oncontextmenu={(e) => e.preventDefault()} />

<main>
  <header>
    <h1>Tin AI hôm nay</h1>
    <span class={["status", { error: feed?.error && !feed.syncing }]} title={feed?.error}>{status}</span>
    <button class={["sync", { spin: feed?.syncing }]} onclick={() => api.sync()} aria-label="Cập nhật ngay" title="Cập nhật ngay (⌘R)">
      <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M13.5 8a5.5 5.5 0 1 1-1.6-3.9M13.5 1.8v3h-3" />
      </svg>
    </button>
  </header>

  {#if feed && feed.stories.length}
    <Timeline stories={feed.stories} total={feed.total} now={feed.now} {active} onselect={(k) => (active = k)} onopen={open} />
    <ul bind:this={list}>
      {#each top as s (s.key)}
        <li
          animate:flip={{ duration: motion }}
          class={{ read: s.read || s.dismissed, active: active === s.key }}
          onmouseenter={() => (active = s.key)}
          onmouseleave={() => (active = null)}
        >
          <button class="story" title={s.reasons.join("\n")} onclick={() => open(s.key)} onfocus={() => (active = s.key)}>
            <svg width="28" height="28" viewBox="-14 -14 28 28" aria-hidden="true">
              <circle r={dotRadius(s.strength)} fill={heatColor(s.strength)} />
            </svg>
            <span class="text">
              <span class="title">{s.title}</span>
              <span class="meta">
                <b>{measure(s)}</b>
                {#if s.velocity >= 10}<span>+{Math.round(s.velocity)}/giờ</span>{/if}
                <span class="domain">{from(s)}</span>
              </span>
            </span>
          </button>
          {#if s.discussionUrl}
          <button class="talk" onclick={() => open(s.key, true)} title="Mở thảo luận" aria-label="Mở {count(s.comments)} bình luận">
            <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" aria-hidden="true">
              <path d="M2 3.5h12v8H7.5L4.5 14v-2.5H2z" />
            </svg>
            {count(s.comments)}
          </button>
          {/if}
        </li>
      {/each}
    </ul>
  {:else if feed}
    <p class="empty">
      {feed.syncing
        ? "Đang lấy tin…"
        : feed.error
          ? "Chưa có tin nào. Kiểm tra kết nối mạng rồi bấm nút cập nhật."
          : "Chưa có tin AI nào trong 24 giờ qua."}
    </p>
  {/if}

  <footer>
    {#if failure}
      <span class="error">{failure}</span>
    {:else if feed?.notificationsDenied}
      <span>macOS đang chặn thông báo.</span>
      <button class="link" onclick={() => run(api.notificationSettings())}>Mở cài đặt</button>
    {:else if feed}
      <button class="deck" onclick={() => run(api.openMain("deck"))}>
        {feed.deckLeft ? `Mở Daily Deck, còn ${feed.deckLeft} thẻ` : "Mở Daily Deck"}
      </button>
      <button class="link" onclick={() => run(api.openMain("saved"))}>Đã lưu</button>
      <button class="link" onclick={() => run(api.openMain("settings"))}>Cài đặt</button>
    {/if}
  </footer>
</main>

<style>
  main { display: flex; flex-direction: column; height: 100%; }
  header { display: flex; align-items: center; gap: 8px; padding: 12px 12px 0 16px; }
  h1 { margin: 0; font: 700 16px/1.2 var(--round); white-space: nowrap; }
  .status { flex: 1; font-size: 11.5px; color: var(--ink-soft); text-align: right; line-height: 1.2; }
  .sync { display: grid; place-items: center; flex: none; width: 26px; height: 26px; border-radius: 13px; }
  .sync:hover { background: var(--hover); }
  .spin svg { animation: spin 0.9s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }

  ul { flex: 1; min-height: 0; margin: 4px 0 0; padding: 0 8px; list-style: none; overflow-y: auto; }
  li { display: flex; align-items: center; border-radius: 9px; }
  li.active { background: var(--hover); }
  .story { display: flex; flex: 1; min-width: 0; align-items: center; gap: 8px; min-height: 70px; padding: 8px 4px 8px 6px; border-radius: 9px; }
  .story svg { flex: none; }
  .text { min-width: 0; }
  .title { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; font-weight: 600; }
  .meta { display: flex; gap: 10px; margin-top: 3px; font-size: 11.5px; color: var(--ink-soft); white-space: nowrap; }
  .meta b { font: 600 11.5px var(--round); color: var(--ink); }
  .domain { overflow: hidden; text-overflow: ellipsis; }
  .read .title { font-weight: 400; color: var(--ink-soft); }
  .read .story svg { opacity: 0.4; }
  .talk { display: flex; align-items: center; gap: 4px; flex: none; min-width: 52px; height: 30px; margin-right: 4px; padding: 0 8px; border-radius: 8px; font: 500 11.5px var(--round); color: var(--ink-soft); }
  .talk:hover { background: var(--hover); color: var(--ink); }

  .empty { flex: 1; display: grid; place-items: center; margin: 0; padding: 0 48px; text-align: center; color: var(--ink-soft); }
  footer { display: flex; align-items: center; gap: 14px; flex: none; height: 46px; margin-top: auto; padding: 0 16px; border-top: 1px solid var(--line); font-size: 12px; }
  .deck { margin-right: auto; padding: 5px 12px; border-radius: 14px; background: var(--ink); color: var(--paper); font-weight: 600; }
  .deck:hover { opacity: 0.85; }
  .link { padding: 5px 0; color: var(--ink-soft); }
  .link:hover { color: var(--ink); text-decoration: underline; }
  .error { color: var(--danger); }
  @media (prefers-reduced-motion: reduce) { .spin svg { animation: none; opacity: 0.4; } }
</style>
