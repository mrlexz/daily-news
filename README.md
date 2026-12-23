# Daily News

App cho macOS, có cửa sổ chính và icon trên menu bar: theo dõi tin AI từ Hacker News, arXiv (qua Hugging Face Papers), GitHub và RSS, chạy nền, chỉ báo tin nổi bật.

## Chạy

```bash
nvm use            # Node 26.1 (xem .nvmrc)
npm install
npm run tauri dev    # phát triển (không có thông báo, vì macOS chỉ cho app đã đóng gói)
npm run tauri build  # ra .app và .dmg trong target/release/bundle
```

Thêm `CI=true` trước lệnh build để macOS không mở cửa sổ Finder khi tạo `.dmg`.

## Cài từ `.dmg`

Thoát bản đang chạy, mở `.dmg` rồi kéo Daily News vào Applications. App chưa được Apple notarize, nên trên máy khác macOS sẽ chặn lần mở đầu tiên: vào System Settings, mục Privacy & Security, bấm Open Anyway.

Kiểm tra: `cargo test --workspace` và `npm run check`.
Xem danh sách tin thật trong terminal: `cargo run -p daily-news-core --example feed`.

## Cửa sổ và chạy nền

- Mở app là hiện cửa sổ lớn, gần kín màn hình: Deck khi còn thẻ, Radar khi đã xem hết. App luôn có biểu tượng trong Dock.
- Đóng cửa sổ bằng nút đỏ thì app vẫn chạy nền; bấm biểu tượng Dock để mở lại. `⌘Q` là thoát hẳn.
- Khi bật "Mở cùng máy", macOS khởi động app với `--background` nên không bật cửa sổ.
- Mức phủ màn hình: `FILL` trong `src-tauri/src/main_window.rs`.

## Phím tắt trong Daily Deck

`→` lưu, `←` bỏ qua, `Enter` đọc bài, `C` đọc bình luận, `Z` hoàn tác. `⌘1` đến `⌘5` chuyển mục, `⌘F` tìm kiếm.

Khi app đang chạy, có thể mở thẳng một mục từ Raycast, Shortcuts hoặc terminal:

```bash
"/Applications/Daily News.app/Contents/MacOS/daily-news" --open deck   # hoặc radar, saved, search, settings
```

Trong Radar: `←` `→` chuyển tin, `Enter` đọc, `C` bình luận, `S` lưu, bấm vào múi để phóng to, `Esc` để thu lại.

## Tóm tắt tiếng Việt

Chạy trên máy bằng model của Apple, cần macOS 26, máy hỗ trợ Apple Intelligence và đã bật tính năng này. Trên máy khác app vẫn chạy bình thường, chỉ không có tóm tắt.

- Thẻ Daily Deck được tóm tắt sẵn ở chế độ nền, tối đa 30 bài mỗi ngày, tạm dừng khi máy ở chế độ tiết kiệm pin. Tắt trong Cài đặt.
- Radar, Đã lưu và Tìm kiếm có nút tóm tắt.
- Model nhỏ nên có thể sai hoặc viết ý kiến như sự thật. Hướng dẫn cho model nằm trong `src-tauri/summarizer/main.swift`.
- Để build cần Xcode 26 trở lên. Thử phần lấy nội dung bài: `cargo run -p daily-news-core --example articles <bản sao news.db> 20 <thư mục>`.

## Cấu trúc

- `crates/core`: lấy tin, lọc AI, gộp trùng, SQLite, xếp hạng, quyết định thông báo, Daily Deck. Không phụ thuộc Tauri.
- `src-tauri`: menu bar, popover, cửa sổ chính, thông báo macOS, vòng lặp đồng bộ.
- `src-tauri/summarizer`: chương trình phụ viết bằng Swift, gọi model của Apple.
- `src`: giao diện Svelte.

## Chỉnh hành vi

- Từ khóa và tên miền AI: `crates/core/src/filter.rs`
- Ngưỡng điểm, số thông báo, giờ yên lặng, từ khóa riêng: mục Cài đặt trong app
- Luật phân chủ đề và tên hãng: `crates/core/src/topic.rs`. Xem kết quả phân loại: `cargo run -p daily-news-core --example topics`, mỗi dòng vào là điểm, tiêu đề, link cách nhau bằng ký tự `\x1f`
- Cách học sở thích: `crates/core/src/taste.rs`
- Số thẻ mỗi ngày: `SIZE` trong `crates/core/src/deck.rs`
- Thêm nguồn: implement `Source` (`crates/core/src/source.rs`) rồi thêm vào `sources::enabled` và `Settings::source_ids`. Nếu nguồn có điểm riêng, thêm cách quy đổi vào `rank::strength`
- Danh sách RSS có sẵn: `default_feeds` trong `crates/core/src/settings.rs`. Thử tìm RSS của một trang: `cargo run -p daily-news-core --example probe <địa chỉ>`

Dữ liệu nằm ở `~/Library/Application Support/dev.dailynews.desktop/news.db`.
