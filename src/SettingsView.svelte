<script lang="ts">
  import { onMount } from "svelte";
  import { api, type Settings, type SettingsView } from "./api";
  import Keywords from "./Keywords.svelte";
  import Sources from "./Sources.svelte";
  import { summaries } from "./summaries.svelte";

  let { run }: { run: (a: Promise<unknown>) => Promise<boolean> } = $props();
  let view = $state<SettingsView | null>(null);
  const load = () => run(api.settings().then((v) => (view = v)));

  onMount(() => {
    void load();
    const sub = api.onChange(load);
    return () => void sub.then((off) => off());
  });

  async function update(patch: Partial<Settings>) {
    if (!view) return;
    view.settings = { ...view.settings, ...patch };
    if (!(await run(api.setSettings($state.snapshot(view.settings))))) view = await api.settings().catch(() => view);
  }

  let s = $derived(view?.settings);
  /** Mốc học trước khi bấm quên, để hoàn tác được. */
  let forgotten = $state<number | null>(null);
  async function forget() {
    if (!view) return;
    const before = view.settings.learnSince;
    await update({ learnSince: Math.floor(Date.now() / 1000) });
    forgotten = before;
  }
  async function restore() {
    if (forgotten !== null) await update({ learnSince: forgotten });
    forgotten = null;
  }

  const SUMMARY: Record<string, string> = {
    off: "Cần bật Apple Intelligence trong System Settings",
    downloading: "macOS đang tải model, app sẽ tự chạy khi xong",
    low_power: "Tạm dừng khi máy ở chế độ tiết kiệm pin",
    unsupported: "Cần macOS 26 và máy hỗ trợ Apple Intelligence",
  };

  const thresholds = [50, 100, 200, 400];
  const hours = Array.from({ length: 24 }, (_, h) => h);
  let options = $derived(view && !thresholds.includes(view.settings.minPoints) ? [...thresholds, view.settings.minPoints].sort((a, b) => a - b) : thresholds);
  let reaching = $derived(view ? view.points.filter((p) => p >= view!.settings.minPoints).length : 0);
</script>

{#if view && s}
  <section>
    <label class="line">
      <span>Báo tin nổi bật</span>
      <input type="checkbox" checked={!view.paused} onchange={(e) => run(api.setPaused(!e.currentTarget.checked))} />
    </label>
    <div class={["group", { off: view.paused }]} inert={view.paused}>
      <label class="line">
        <span>Báo khi tin đạt<small>{reaching} tin trong 24 giờ qua đạt mức này. Các nguồn khác được quy về thang điểm Hacker News.</small></span>
        <select value={s.minPoints} onchange={(e) => update({ minPoints: Number(e.currentTarget.value) })}>
          {#each options as p (p)}<option value={p}>{p} điểm</option>{/each}
        </select>
      </label>
      <label class="line">
        <span>Tối đa mỗi ngày<small>Chưa tính bản tin sáng</small></span>
        <select value={s.maxPerDay} onchange={(e) => update({ maxPerDay: Number(e.currentTarget.value) })}>
          <option value={0}>Chỉ bản tin sáng</option>
          {#each [1, 3, 5, 10, 20] as n (n)}<option value={n}>{n} tin</option>{/each}
        </select>
      </label>
      <div class="line">
        <span>Giờ yên lặng<small>{s.quietFrom === s.quietTo ? "Đang tắt vì hai giờ trùng nhau" : "Bản tin sáng đến ngay sau khi hết giờ yên lặng"}</small></span>
        <span class="hours">
          <select aria-label="Yên lặng từ" value={s.quietFrom} onchange={(e) => update({ quietFrom: Number(e.currentTarget.value) })}>
            {#each hours as h (h)}<option value={h}>{h}h</option>{/each}
          </select>
          đến
          <select aria-label="Yên lặng đến" value={s.quietTo} onchange={(e) => update({ quietTo: Number(e.currentTarget.value) })}>
            {#each hours as h (h)}<option value={h}>{h}h</option>{/each}
          </select>
        </span>
      </div>
    </div>
    <label class="line first">
      <span>Tóm tắt sẵn thẻ trong Deck<small>{SUMMARY[summaries.status] ?? "Chạy ngay trên máy bằng model của Apple, miễn phí"}</small></span>
      <input type="checkbox" checked={s.summaries} disabled={summaries.status === "unsupported"} onchange={(e) => update({ summaries: e.currentTarget.checked })} />
    </label>
    <Sources {view} {update} />
    <Keywords label="Theo dõi thêm" hint="Tin có từ này luôn được lấy, kể cả khi không nói về AI." words={s.include} onchange={(include) => update({ include })} />
    <Keywords label="Ẩn tin" hint="Tin có từ này không hiện trong danh sách, thẻ mới và thông báo." words={s.exclude} onchange={(exclude) => update({ exclude })} />
    <div class="taste">
      <label class="line">
        <span>Xếp hạng theo sở thích<small>Học từ những tin bạn lưu, đọc và bỏ qua, chỉ trên máy này</small></span>
        <input type="checkbox" checked={s.personalize} onchange={(e) => update({ personalize: e.currentTarget.checked })} />
      </label>
      {#if s.personalize}
        {#if view.lessons.length}
          <ul>
            {#each view.lessons as l (l.label)}
              <li><b>{l.weight > 0 ? "Đẩy lên" : "Hạ xuống"} {l.label}</b><span>thích {l.liked}, bỏ qua {l.skipped}</span></li>
            {/each}
          </ul>
          <button class="forget" onclick={forget}>Quên những gì đã học</button>
        {:else if forgotten !== null}
          <p>Đã quên. App sẽ học lại từ những tin bạn lưu và bỏ qua từ bây giờ. <button class="forget" onclick={restore}>Hoàn tác</button></p>
        {:else}
          <p>Chưa đủ dữ liệu. Lưu và bỏ qua thêm vài tin trong Deck để app hiểu gu của bạn.</p>
        {/if}
      {/if}
    </div>
    <label class="line last">
      <span>Mở cùng máy</span>
      <input type="checkbox" checked={view.autostart} onchange={(e) => run(api.setAutostart(e.currentTarget.checked))} />
    </label>
  </section>
{/if}

<style>
  section { height: 100%; padding: 4px 28px 24px; overflow-y: auto; }
  .line { display: flex; align-items: center; justify-content: space-between; gap: 16px; min-height: 46px; padding: 6px 0; font-weight: 600; }
  .taste { padding: 4px 0 10px; border-top: 1px solid var(--line); }
  .taste ul { margin: 2px 0 8px; padding: 0; list-style: none; }
  .taste li { display: flex; justify-content: space-between; gap: 12px; padding: 3px 0; }
  .taste b { font-weight: 500; }
  .taste li span, .taste p { color: var(--ink-soft); }
  .taste p { margin: 0 0 6px; font-size: 12px; }
  .forget { text-decoration: underline; color: var(--ink); }
  .first { border-top: 1px solid var(--line); }
  .last { border-top: 1px solid var(--line); }
  small { display: block; font-size: 12px; font-weight: 400; color: var(--ink-soft); }
  .group { transition: opacity 0.15s; }
  .off { opacity: 0.45; }
  .hours { display: flex; align-items: center; gap: 6px; flex: none; font-weight: 400; }
  select { flex: none; font: inherit; font-weight: 400; }
  input { width: 16px; height: 16px; margin: 0; accent-color: var(--focus); }
  @media (min-width: 900px) { section { padding-inline: max(28px, calc(50% - 320px)); } }
</style>
