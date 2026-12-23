import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Tab } from "./types";

export type Topic = "model" | "tool" | "research" | "policy" | "talk";

export interface Story {
  key: string;
  source: string;
  /** Tên nguồn đang hiển thị, và mọi nguồn cùng đăng tin này. */
  origin: string;
  origins: string[];
  /** Rỗng nếu tin không có nơi thảo luận. */
  discussionUrl: string;
  title: string;
  url: string | null;
  domain: string | null;
  /** Số gốc của nguồn: điểm, lượt thích, sao. */
  points: number;
  /** Quy về thang điểm Hacker News, dùng cho màu và kích thước. */
  strength: number;
  comments: number;
  createdAt: number;
  velocity: number;
  heat: number;
  topic: Topic;
  /** Vì sao tin này ở đây; trống ở kết quả tìm kiếm và danh sách đã lưu. */
  reasons: string[];
  read: boolean;
  dismissed: boolean;
  savedAt: number | null;
  /** Tóm tắt tiếng Việt, hoặc lý do không tóm tắt được. */
  summary: string | null;
  summaryError: string | null;
}

export interface Feed {
  stories: Story[];
  /** Tổng số tin trong 24 giờ; `stories` chỉ gồm các tin nóng nhất. */
  total: number;
  now: number;
  lastSync: number | null;
  syncing: boolean;
  error: string | null;
  /** null: chưa mở deck hôm nay. */
  deckLeft: number | null;
  notificationsDenied: boolean;
}

export interface Card extends Story {
  /** null: chưa xem, true: đã lưu, false: bỏ qua. */
  decision: boolean | null;
  history: [at: number, points: number][];
}

export interface Deck {
  cards: Card[];
  streak: number;
  week: { day: string; done: boolean }[];
  now: number;
}

export interface Results {
  stories: Story[];
  now: number;
}

export interface FeedSource {
  url: string;
  name: string;
  enabled: boolean;
  aiOnly: boolean;
  official: boolean;
  custom: boolean;
}

export interface Settings {
  minPoints: number;
  maxPerDay: number;
  quietFrom: number;
  quietTo: number;
  include: string[];
  exclude: string[];
  personalize: boolean;
  learnSince: number;
  summaries: boolean;
  hackernews: boolean;
  papers: boolean;
  github: boolean;
  feeds: FeedSource[];
}

export interface SettingsView {
  settings: Settings;
  paused: boolean;
  autostart: boolean;
  points: number[];
  lessons: { label: string; liked: number; skipped: number; weight: number }[];
  /** Tên nguồn → số tin trong 24 giờ. */
  counts: Record<string, number>;
  /** Id nguồn → lỗi gần nhất. */
  sourceErrors: Record<string, string>;
}

export const api = {
  feed: () => invoke<Feed>("get_feed"),
  sync: () => invoke<void>("sync_now"),
  open: (key: string, discussion = false) => invoke<void>("open_story", { key, discussion }),
  setPaused: (paused: boolean) => invoke<void>("set_paused", { paused }),
  setAutostart: (enabled: boolean) => invoke<void>("set_autostart", { enabled }),
  notificationSettings: () => invoke<void>("open_notification_settings"),
  hide: () => invoke<void>("hide_popover"),
  deck: () => invoke<Deck>("get_deck"),
  decide: (key: string, save: boolean) => invoke<void>("decide_card", { key, save }),
  undo: () => invoke<void>("undo_card"),
  setSaved: (key: string, saved: boolean) => invoke<void>("set_saved", { key, saved }),
  saved: () => invoke<Results>("get_saved"),
  search: (query: string) => invoke<Results>("search", { query }),
  settings: () => invoke<SettingsView>("get_settings"),
  setSettings: (settings: Settings) => invoke<void>("set_settings", { settings }),
  summarize: (key: string) => invoke<string>("summarize_story", { key }),
  summaryStatus: () => invoke<{ auto: boolean; status: string }>("get_summary_status"),
  addFeed: (url: string) => invoke<string>("add_feed", { url }),
  openMain: (tab: Tab) => invoke<void>("open_main", { tab }),
  onNavigate: (fn: (tab: Tab) => void) => listen<Tab>("navigate", (e) => fn(e.payload)),
  onChange: (fn: () => void) => listen("feed-changed", fn),
  onShown: (fn: () => void) => listen("popover-shown", fn),
};
