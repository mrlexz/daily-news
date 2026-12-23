<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "./api";
  import DeckView from "./DeckView.svelte";
  import RadarView from "./RadarView.svelte";
  import SavedView from "./SavedView.svelte";
  import SearchView from "./SearchView.svelte";
  import SettingsView from "./SettingsView.svelte";
  import { refreshSummaries } from "./summaries.svelte";
  import type { Tab } from "./types";

  const tabs: { id: Tab; label: string }[] = [
    { id: "deck", label: "Deck" },
    { id: "radar", label: "Radar" },
    { id: "saved", label: "Đã lưu" },
    { id: "search", label: "Tìm kiếm" },
    { id: "settings", label: "Cài đặt" },
  ];
  const initial = location.hash.slice(1) as Tab;
  let tab = $state<Tab>(tabs.some((t) => t.id === initial) ? initial : "deck");
  let failure = $state<string | null>(null);

  /** Chạy một lệnh; lỗi hiện ở cuối cửa sổ. Trả về false nếu lỗi. */
  async function run(action: Promise<unknown>): Promise<boolean> {
    try {
      await action;
      failure = null;
      return true;
    } catch (e) {
      failure = String(e);
      return false;
    }
  }

  onMount(() => {
    void run(refreshSummaries());
    const subs = [api.onNavigate((t) => (tab = t)), api.onChange(() => void run(refreshSummaries()))];
    return () => subs.forEach((s) => void s.then((off) => off()));
  });

  function onkeydown(e: KeyboardEvent) {
    if (!e.metaKey) return;
    const i = Number(e.key) - 1;
    const next = e.key === "f" ? "search" : e.key === "," ? "settings" : tabs[i]?.id;
    if (!next) return;
    e.preventDefault();
    tab = next;
  }
</script>

<svelte:window {onkeydown} />

<div class="window">
  <nav>
    {#each tabs as t, i (t.id)}
      <button aria-current={tab === t.id ? "page" : undefined} title="⌘{i + 1}" onclick={() => (tab = t.id)}>{t.label}</button>
    {/each}
  </nav>
  <main>
    {#if tab === "deck"}
      <DeckView {run} />
    {:else if tab === "radar"}
      <RadarView {run} />
    {:else if tab === "saved"}
      <SavedView {run} />
    {:else if tab === "search"}
      <SearchView {run} />
    {:else}
      <SettingsView {run} />
    {/if}
  </main>
  {#if failure}<p class="failure" role="alert">{failure}</p>{/if}
</div>

<style>
  .window { display: flex; flex-direction: column; height: 100%; background: var(--window); }
  nav { display: flex; justify-content: center; gap: 4px; flex: none; padding: 8px 12px; }
  nav button { padding: 6px 12px; border-radius: 15px; white-space: nowrap; color: var(--ink-soft); font-weight: 500; }
  nav button:hover { background: var(--hover); }
  nav button[aria-current] { background: var(--hover); color: var(--ink); font-weight: 600; }
  main { flex: 1; min-height: 0; }
  .failure { flex: none; margin: 0; padding: 8px 20px; color: var(--danger); font-size: 12px; }
  @media (min-width: 900px) { .window { font-size: 14.5px; } nav { padding: 12px; gap: 8px; } nav button { padding: 8px 18px; border-radius: 18px; font-size: 14px; } }
</style>
