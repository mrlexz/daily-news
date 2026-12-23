<script lang="ts">
  import { onMount } from "svelte";
  import { MediaQuery } from "svelte/reactivity";
  import { cubicIn, cubicOut } from "svelte/easing";
  import { api, type Card, type Deck } from "./api";
  import DeckDone from "./DeckDone.svelte";
  import { ago, cardColor, count, from, heatColor, unit } from "./format";
  import { TOPICS } from "./radar";
  import Sparkline from "./Sparkline.svelte";
  import StoryRow from "./StoryRow.svelte";
  import Summary from "./Summary.svelte";

  let { run }: { run: (a: Promise<unknown>) => Promise<boolean> } = $props();

  /** Đủ rộng để hiện cả danh sách tin hôm nay bên cạnh thẻ. */
  const wide = new MediaQuery("min-width: 900px");
  const THRESHOLD = 110;
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;

  let deck = $state<Deck | null>(null);
  let x = $state(0);
  let dragging = $state(false);
  /** Hướng bay của thẻ vừa quyết định, hoặc hướng thẻ quay lại khi hoàn tác. */
  let flight = $state({ x: 0, dir: 1 });
  let undoing = $state(false);
  let pending = 0;

  let current = $derived(deck ? deck.cards.findIndex((c) => c.decision === null) : -1);
  let visible = $derived(deck && current >= 0 ? deck.cards.filter((c) => c.decision === null).slice(0, 3) : []);
  let top = $derived<Card | undefined>(visible[0]);
  let canUndo = $derived(deck?.cards.some((c) => c.decision !== null) ?? false);
  let pull = $derived(Math.max(-1, Math.min(1, x / THRESHOLD)));

  async function load() {
    // Đang ghi dở thì bỏ qua, lần ghi cuối sẽ tải lại.
    if (pending) return;
    await run(api.deck().then((d) => { if (!pending) deck = d; }));
  }

  async function commit(action: Promise<unknown>) {
    pending++;
    const ok = await run(action);
    pending--;
    // Khi lỗi vẫn tải lại để thẻ về đúng trạng thái, nhưng giữ nguyên thông báo lỗi.
    if (ok) await load();
    else deck = await api.deck().catch(() => deck);
  }

  function decide(save: boolean) {
    if (!top) return;
    undoing = false;
    flight = { x, dir: save ? 1 : -1 };
    const key = top.key;
    top.decision = save;
    x = 0;
    dragging = false;
    void commit(api.decide(key, save));
  }

  function undo() {
    if (!deck || !canUndo) return;
    const decided = deck.cards.filter((c) => c.decision !== null);
    const last = decided[decided.length - 1];
    undoing = true;
    flight = { x: 0, dir: last?.decision ? 1 : -1 };
    void commit(api.undo());
  }

  const open = (discussion = false) => { if (top && (!discussion || top.discussionUrl)) void run(api.open(top.key, discussion)); };

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "z" && !e.ctrlKey && !e.altKey) { e.preventDefault(); return undo(); }
    if (e.metaKey || e.ctrlKey || e.altKey || !top) return;
    const onButton = document.activeElement instanceof HTMLButtonElement;
    if (e.key === "ArrowRight") decide(true);
    else if (e.key === "ArrowLeft") decide(false);
    else if (e.key === "Enter" && !onButton) open();
    else if (e.key === "c") open(true);
    else return;
    e.preventDefault();
  }

  let startX = 0;
  function onpointerdown(e: PointerEvent) {
    if (e.button !== 0 || (e.target as Element).closest("button")) return;
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    startX = e.clientX;
    dragging = true;
  }
  function onpointermove(e: PointerEvent) {
    if (dragging) x = e.clientX - startX;
  }
  function release() {
    if (!dragging) return;
    dragging = false;
    if (Math.abs(x) >= THRESHOLD) decide(x > 0);
    else x = 0;
  }

  // Vuốt hai ngón trên trackpad. Sau khi quyết định, bỏ qua quán tính cho tới khi tay dừng hẳn.
  let wheelTimer: ReturnType<typeof setTimeout> | undefined;
  let coasting = false;
  function onwheel(e: WheelEvent) {
    if (!coasting && Math.abs(e.deltaX) <= Math.abs(e.deltaY)) return;
    e.preventDefault();
    clearTimeout(wheelTimer);
    wheelTimer = setTimeout(() => {
      coasting = false;
      dragging = false;
      x = 0;
    }, 140);
    if (coasting || !top) return;
    dragging = true;
    x -= e.deltaX;
    if (Math.abs(x) >= THRESHOLD) {
      coasting = true;
      decide(x > 0);
    }
  }

  function leave(_: Element, p: { x: number; dir: number }) {
    return {
      duration: calm ? 0 : 280,
      easing: cubicIn,
      css: (_t: number, u: number) => `transform: translateX(${p.x + u * p.dir * 520}px) rotate(${(p.x / 18 + u * p.dir * 14).toFixed(2)}deg); z-index: 9; opacity: ${1 - u * u}`,
    };
  }
  function enter(_: Element, p: { dir: number; on: boolean }) {
    return {
      duration: p.on && !calm ? 260 : 0,
      easing: cubicOut,
      css: (_t: number, u: number) => `transform: translateX(${u * p.dir * 520}px) rotate(${u * p.dir * 14}deg)`,
    };
  }

  onMount(() => {
    void load();
    const sub = api.onChange(load);
    return () => {
      clearTimeout(wheelTimer);
      void sub.then((off) => off());
    };
  });
</script>

<svelte:window {onkeydown} onfocus={load} />

{#if deck && deck.cards.length}
<div class="layout">
  <section class="deck">
    <ol class="progress" aria-label="Đã xem {deck.cards.filter((c) => c.decision !== null).length} trên {deck.cards.length} thẻ">
      {#each deck.cards as c, i (c.key)}
        <li class={{ now: i === current, saved: c.decision === true, skipped: c.decision === false }} style:--heat={heatColor(c.strength)}></li>
      {/each}
    </ol>

    {#if top}
      <div class="stack" role="group" aria-label="Thẻ tin" {onwheel}>
        {#each visible as c, depth (c.key)}
          <article
            style:background={cardColor(c.strength)}
            style:z-index={3 - depth}
            style:filter={depth ? `brightness(${1 - depth * 0.14})` : null}
            style:transform={depth ? `translateY(${depth * 12}px) scale(${1 - depth * 0.05})` : `translateX(${x}px) rotate(${x / 18}deg)`}
            class={{ dragging: dragging && !depth }}
            inert={depth > 0}
            in:enter={{ dir: flight.dir, on: undoing && !depth }}
            out:leave={flight}
            {onpointerdown}
            {onpointermove}
            onpointerup={release}
            onpointercancel={release}
          >
            <p class="from"><span>{from(c)}</span><span>{TOPICS.find((t) => t.id === c.topic)?.label}</span></p>
            <h2 class={{ brief: c.summary }}>{c.title}</h2>
            <p class="why">{c.reasons[0]}</p>
            <div class="summary"><Summary story={c} auto /></div>
            <div class="facts">
              <p>{#if c.points > 0}<b>{count(c.points)}</b> {unit(c)}{:else}Đăng {ago(c.createdAt, deck.now)}{/if}{#if c.velocity >= 10}, đang tăng {Math.round(c.velocity)} mỗi giờ{/if}</p>
              {#if c.history.length > 1 && c.points > 0}<Sparkline history={c.history} now={deck.now} />{/if}
              {#if c.discussionUrl}<button class="talk" onclick={() => open(true)} title="Phím C">Đọc {count(c.comments)} bình luận</button>{/if}
            </div>
            {#if !depth}
              <span class="stamp save" style:opacity={Math.max(0, pull)}>Lưu</span>
              <span class="stamp skip" style:opacity={Math.max(0, -pull)}>Bỏ qua</span>
            {/if}
          </article>
        {/each}
      </div>
      <div class="actions">
        <button onclick={() => decide(false)}>Bỏ qua <kbd>←</kbd></button>
        <button class="main" onclick={() => open()}>Đọc bài <kbd>↵</kbd></button>
        <button onclick={() => decide(true)}>Lưu <kbd>→</kbd></button>
      </div>
    {:else}
      <DeckDone {deck} {run} />
    {/if}
    <button class="undo" disabled={!canUndo} onclick={undo}>Hoàn tác <kbd>Z</kbd></button>
  </section>
  {#if wide.current}
    <aside>
      <h3>Tin trong Deck hôm nay</h3>
      <ul>
        {#each deck.cards as c, i (c.key)}
          <li class={{ now: i === current, past: c.decision !== null }}>
            <StoryRow story={c} now={deck.now} onopen={(k, d) => run(api.open(k, d))} onsave={(k, on) => run(api.setSaved(k, on))} />
          </li>
        {/each}
      </ul>
    </aside>
  {/if}
</div>
{:else if deck}
  <p class="empty">Chưa có đủ tin nổi bật để tạo thẻ. App sẽ tự thêm thẻ khi có tin mới.</p>
{/if}

<style>
  .deck { display: flex; flex-direction: column; align-items: center; height: 100%; padding: 4px 28px 14px; user-select: none; -webkit-user-select: none; }
  .progress { display: flex; align-items: center; gap: 7px; height: 20px; margin: 0; padding: 0; list-style: none; }
  .progress li { width: 9px; height: 9px; border-radius: 50%; border: 2px solid var(--heat); opacity: 0.55; transition: transform 0.2s; }
  .progress .now { transform: scale(1.45); opacity: 1; }
  .progress .saved { background: var(--heat); opacity: 1; }
  .progress .skipped { border-color: var(--line); opacity: 1; }

  .stack { position: relative; flex: 1; width: 100%; max-width: 420px; max-height: 560px; margin: 12px 0 40px; touch-action: none; }
  article { position: absolute; inset: 0; display: flex; flex-direction: column; padding: 24px; border-radius: 26px; color: #17122e; transform-origin: 50% 100%; transition: transform 0.25s cubic-bezier(0.2, 0.8, 0.3, 1); cursor: grab; }
  article.dragging { transition: none; cursor: grabbing; }
  .from { display: flex; justify-content: space-between; gap: 16px; margin: 0 0 8px; font-size: 13px; font-weight: 500; white-space: nowrap; }
  .from span:first-child { overflow: hidden; text-overflow: ellipsis; }
  .why { margin: 10px 0 0; font-size: 13px; }
  article h2.brief { -webkit-line-clamp: 3; line-clamp: 3; font-size: 23px; }
  h2 { flex: none; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 6; line-clamp: 6; overflow: hidden; margin: 0; font: 700 28px/1.18 var(--round); letter-spacing: -0.01em; text-wrap: balance; overflow-wrap: anywhere; }
  .summary { --summary-lines: 7; min-height: 0; margin-top: 2px; overflow: hidden; font-size: 14px; }
  .facts { flex: none; margin-top: auto; padding-top: 10px; font-size: 13px; }
  .facts p { margin: 0 0 4px; }
  .facts b { font: 700 20px var(--round); }
  .talk { margin-top: 14px; padding: 8px 14px; border-radius: 17px; background: rgb(23 18 46 / 0.1); font-weight: 600; }
  .talk:hover { background: rgb(23 18 46 / 0.18); }
  .stamp { position: absolute; top: 42%; padding: 8px 18px; border-radius: 24px; background: #17122e; color: #fff; font: 700 20px var(--round); pointer-events: none; }
  .save { left: 24px; }
  .skip { right: 24px; }

  .actions { display: flex; gap: 10px; }
  .actions button { padding: 9px 16px; border-radius: 19px; background: var(--hover); font-weight: 600; }
  .actions button:hover { background: var(--line); }
  .actions .main { background: var(--ink); color: var(--paper); }
  .actions .main:hover { background: var(--ink); opacity: 0.85; }
  kbd { font: 500 12px var(--round); opacity: 0.6; margin-left: 3px; }
  .undo { margin-top: 10px; padding: 4px 10px; border-radius: 12px; color: var(--ink-soft); font-size: 12px; }
  .undo:hover:enabled { color: var(--ink); }
  .undo:disabled { visibility: hidden; }
  .empty { display: grid; place-items: center; height: 100%; margin: 0; padding: 0 60px; text-align: center; color: var(--ink-soft); }
  .layout { display: flex; height: 100%; }
  .deck { flex: 1; min-width: 0; }
  aside { display: flex; flex-direction: column; flex: 0 0 42%; max-width: 620px; min-height: 0; border-left: 1px solid var(--line); }
  h3 { margin: 0; padding: 10px 24px 8px; font: 700 16px/1.25 var(--round); }
  aside ul { flex: 1; min-height: 0; margin: 0; padding: 0 14px 16px; list-style: none; overflow-y: auto; }
  aside li { border-radius: 12px; }
  aside .now { background: var(--hover); }
  aside .past { opacity: 0.55; }
  aside .past:hover, aside .past:focus-within { opacity: 1; }
  @media (min-width: 900px) {
    .stack { max-width: 580px; max-height: 640px; }
    article { padding: 34px; }
    h2 { font-size: 36px; }
    article h2.brief { -webkit-line-clamp: 4; line-clamp: 4; font-size: 31px; }
    .from, .why, .facts { font-size: 14.5px; }
    .summary { --summary-lines: 9; margin-top: 6px; font-size: 17px; }
    .actions button { padding: 11px 22px; border-radius: 22px; font-size: 14px; }
  }
  @media (prefers-reduced-motion: reduce) { article, .progress li { transition: none; } }
</style>
