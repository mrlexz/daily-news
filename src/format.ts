import type { Story } from "./api";

const number = new Intl.NumberFormat("vi-VN");
export const count = (n: number) => number.format(n);

export function ago(at: number, now: number): string {
  const minutes = Math.max(0, Math.floor((now - at) / 60));
  if (minutes < 1) return "vừa xong";
  if (minutes < 60) return `${minutes} phút trước`;
  const hours = Math.floor(minutes / 60);
  return hours < 24 ? `${hours} giờ trước` : `${Math.floor(hours / 24)} ngày trước`;
}

/** 0 (nguội) đến 1 (nóng), theo thang log: 5 điểm = 0, 1.500 điểm trở lên = 1. */
export const warmth = (points: number) =>
  Math.min(1, Math.max(0, Math.log(Math.max(points, 1) / 5) / Math.log(300)));

const RAMP = [
  [104, 122, 240],
  [178, 78, 204],
  [238, 76, 112],
  [255, 146, 56],
];

/** Màu kiểu ảnh nhiệt: lam, tím, hồng, cam. */
export function heatColor(points: number, white = 0): string {
  const t = warmth(points) * (RAMP.length - 1);
  const i = Math.min(Math.floor(t), RAMP.length - 2);
  const c = RAMP[i].map((a, k) => Math.round(a + (RAMP[i + 1][k] - a) * (t - i))).map((v) => Math.round(v + (255 - v) * white));
  return `rgb(${c.join(" ")})`;
}

/** Màu nhiệt pha sáng, đủ tương phản cho chữ tối trên thẻ. */
export const cardColor = (points: number) => heatColor(points, 0.28);

export const dotRadius = (points: number) => 2.5 + 9.5 * warmth(points) ** 1.4;

const UNITS: Record<string, string> = { hackernews: "điểm", papers: "lượt thích", github: "sao" };
export const unit = (s: Story) => UNITS[s.source] ?? "điểm";

/** Mức độ chú ý, bằng đơn vị của chính nguồn đó. */
export const measure = (s: Story) => (s.source in UNITS ? `${count(s.points)} ${unit(s)}` : "Bài mới");

/** Nơi đăng: tên miền với tin từ Hacker News, tên nguồn với các nguồn khác. */
export const from = (s: Story) => (s.source === "hackernews" ? (s.domain ?? s.origin) : s.origin);
