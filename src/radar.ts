import type { Story, Topic } from "./api";
import { warmth } from "./format";

export const TOPICS: { id: Topic; label: string }[] = [
  { id: "model", label: "Model" },
  { id: "tool", label: "Công cụ" },
  { id: "research", label: "Nghiên cứu" },
  { id: "policy", label: "Chính sách" },
  { id: "talk", label: "Thảo luận" },
];

const TAU = Math.PI * 2;
const DAY = 86400;
/** Phần giữa để trống cho mốc "bây giờ". */
const HOLE = 0.12;

export interface Sector {
  id: Topic;
  label: string;
  count: number;
  /** Radian, tính từ đỉnh theo chiều kim đồng hồ. */
  from: number;
  to: number;
}

export interface Blip {
  story: Story;
  x: number;
  y: number;
  r: number;
  angle: number;
}

/** Khoảng cách từ tâm theo tuổi tin; căn bậc hai để mật độ đều trên cả đĩa. */
export const reach = (age: number, R: number) => R * (HOLE + (1 - HOLE) * Math.sqrt(Math.min(1, Math.max(0, age / DAY))));

export function sectors(stories: Story[], focus: Topic | null): Sector[] {
  const counts = TOPICS.map((t) => stories.filter((s) => s.topic === t.id).length);
  const total = Math.max(1, stories.length);
  // Múi nhỏ nhất vẫn đủ chỗ cho nhãn.
  const min = 0.095;
  const free = 1 - min * TOPICS.length;
  let at = 0;
  return TOPICS.map((t, i) => {
    const share = focus ? (t.id === focus ? 0.6 : 0.1) : min + free * (counts[i] / total);
    const from = at;
    at += share * TAU;
    return { ...t, count: counts[i], from, to: at };
  });
}

/** Số giả ngẫu nhiên cố định theo khóa, để tin không nhảy chỗ mỗi lần tải lại. */
function hash(key: string): number {
  let h = 2166136261;
  for (let i = 0; i < key.length; i++) h = Math.imul(h ^ key.charCodeAt(i), 16777619);
  return (h >>> 0) / 4294967296;
}

export function place(stories: Story[], areas: Sector[], R: number, now: number, focus: Topic | null): Blip[] {
  const scale = R / 205;
  const items = stories.map((story) => {
    const area = areas.find((a) => a.id === story.topic)!;
    const small = focus && focus !== story.topic ? 0.45 : 1;
    const r = (3 + 17 * warmth(story.strength) ** 1.5) * scale * small;
    const home = Math.min(R - r, reach(now - story.createdAt, R));
    const angle = area.from + (0.1 + 0.8 * hash(story.key)) * (area.to - area.from);
    return { story, area, r, home, x: Math.sin(angle) * home, y: -Math.cos(angle) * home };
  });

  for (let step = 0; step < 140; step++) {
    for (let i = 0; i < items.length; i++) {
      for (let j = i + 1; j < items.length; j++) {
        const [a, b] = [items[i], items[j]];
        const [dx, dy] = [b.x - a.x, b.y - a.y];
        const d = Math.hypot(dx, dy) || 0.01;
        const push = (a.r + b.r + 2 - d) / 2;
        if (push <= 0) continue;
        a.x -= (dx / d) * push;
        a.y -= (dy / d) * push;
        b.x += (dx / d) * push;
        b.y += (dy / d) * push;
      }
    }
    for (const it of items) {
      // Kéo nhẹ về đúng tuổi tin, giữ trong đĩa và trong múi của chủ đề.
      let dist = Math.hypot(it.x, it.y) || 0.01;
      dist = Math.min(R - it.r, Math.max(R * HOLE, dist + (it.home - dist) * 0.12));
      const margin = Math.min((it.area.to - it.area.from) / 2, Math.asin(Math.min(1, (it.r + 2) / dist)));
      const mid = (it.area.from + it.area.to) / 2;
      const half = (it.area.to - it.area.from) / 2 - margin;
      let off = Math.atan2(it.x, -it.y) - mid;
      off -= Math.round(off / TAU) * TAU;
      const angle = mid + Math.min(half, Math.max(-half, off));
      it.x = Math.sin(angle) * dist;
      it.y = -Math.cos(angle) * dist;
    }
  }
  return items.map(({ story, x, y, r }) => ({ story, x, y, r, angle: (Math.atan2(x, -y) + TAU) % TAU }));
}

/** Cung để đặt chữ; nửa dưới đảo chiều để chữ không bị lộn ngược. */
export function labelArc({ from, to }: Sector, R: number): string {
  const mid = (from + to) / 2;
  const flip = mid > TAU / 4 && mid < (TAU * 3) / 4;
  const rad = flip ? R + 17 : R + 8;
  const p = (a: number) => `${(Math.sin(a) * rad).toFixed(1)} ${(-Math.cos(a) * rad).toFixed(1)}`;
  const large = to - from > Math.PI ? 1 : 0;
  return flip ? `M ${p(to)} A ${rad} ${rad} 0 ${large} 0 ${p(from)}` : `M ${p(from)} A ${rad} ${rad} 0 ${large} 1 ${p(to)}`;
}
