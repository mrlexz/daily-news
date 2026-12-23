# Plan: Daily News

App cho macOS, có biểu tượng trong Dock và menu bar, chạy nền, theo dõi tin AI mới mỗi ngày. Nguồn chính là Hacker News, cùng Hugging Face Papers, GitHub và các feed RSS.

Cập nhật tiến độ: 23/12/2026.

## Tiến độ

| Giai đoạn | Kết quả cần đạt | Trạng thái |
|---|---|---|
| 1. Lõi Rust | Danh sách tin AI đúng và không trùng | Xong |
| 2. Menu bar và thông báo | Dùng được hằng ngày | Xong, còn chờ bấm thử trên app thật |
| 3. Daily Deck | Trải nghiệm chính hoàn chỉnh | Xong, còn chờ bấm thử trên app thật |
| 4. Radar và học sở thích | Phần tương tác tạo khác biệt | Xong, còn chờ bấm thử trên app thật |
| 5. Nhiều nguồn, đóng gói | Nhiều nguồn, dễ cài | Xong, trừ Reddit và notarize |

## Nguyên tắc

- **Chọn lọc hơn là đầy đủ.** Hacker News có hơn 200 bài khớp từ khóa AI mỗi ngày, nhưng chỉ khoảng 14-18 bài đạt 50 điểm (đo ngày 23/12/2026). Báo mọi bài sẽ thành spam.
- **Có điểm dừng.** Mỗi ngày một lượng tin vừa đủ, không cuộn vô tận.
- **Nhẹ.** Lõi viết bằng Rust, giao diện dùng WebView có sẵn của macOS.
- **Dễ thêm nguồn.** Mỗi nguồn là một module dùng chung interface `Source`.

## Công nghệ

- Khung app: Tauri 2
- Giao diện: Svelte 5, TypeScript, Vite
- Lõi: Rust, `reqwest`, SQLite (`rusqlite`)
- Thông báo: UserNotifications của macOS

## Giai đoạn 1: Lõi Rust

- [x] Lấy tin từ Hacker News qua Algolia, vượt giới hạn 1.000 bài mỗi truy vấn
- [x] Lọc tin AI theo từ khóa, tên miền và tổ chức GitHub
- [x] Gộp các bài trùng link
- [x] Lưu SQLite, ghi lại điểm theo thời gian
- [x] Xếp hạng theo điểm, bình luận, đà tăng và tuổi bài
- [x] Test tự động

## Giai đoạn 2: Menu bar và thông báo

- [x] Icon menu bar, popover 5 tin nóng nhất
- [x] Dải nhiệt 24 giờ (bản đơn giản của Radar)
- [x] Đồng bộ mỗi 10 phút, tự thử lại khi mất mạng
- [x] Bản tin sáng, tối đa 5 tin nổi bật mỗi ngày, cách nhau ít nhất 1 giờ
- [x] Giờ yên lặng 22h-8h, tắt/bật thông báo
- [x] Tùy chọn mở cùng máy (mặc định tắt)
- [x] Mở app là hiện cửa sổ lớn gần kín màn hình, luôn có biểu tượng trong Dock
- [ ] Bấm thử trên app thật: mở/đóng popover, mở tin, bấm vào thông báo, bật mở cùng máy

## Giai đoạn 3: Daily Deck

- [x] 12 thẻ tin mỗi ngày: vuốt phải để lưu, vuốt trái để bỏ qua, có phím tắt và hoàn tác
- [x] Màn hình kết thúc khi hết thẻ
- [x] Danh sách đã lưu
- [x] Tìm kiếm trong các tin đã lấy
- [x] Cài đặt: ngưỡng điểm, số thông báo, giờ yên lặng, từ khóa theo dõi và từ khóa ẩn
- [x] Chuỗi ngày đọc (tính ngày xem hết thẻ, ngày mới bắt đầu lúc 4h sáng)
- [ ] Bấm thử trên app thật: vuốt trackpad, lưu bài, đổi cài đặt

## Giai đoạn 4: Radar và học sở thích

- [x] Phân tin theo chủ đề: Model, Công cụ, Nghiên cứu, Chính sách, Thảo luận
- [x] Radar: tâm là hiện tại, mỗi chủ đề một múi, chấm to theo điểm, có vòng sóng khi đang tăng nhanh
- [x] Điều chỉnh thứ hạng theo thao tác lưu, đọc và bỏ qua (cần ít nhất 3 tin cùng loại, tối đa gấp đôi hoặc giảm một nửa)
- [x] Giữ 2 trên 12 thẻ cho tin lớn ngoài sở thích, để không bị nhốt trong gu cũ
- [x] Giải thích "vì sao bạn thấy tin này" bằng số đếm thật
- [x] Xem, tắt hoặc quên những gì app đã học
- [ ] Bấm thử trên app thật

## Giai đoạn 5: Nhiều nguồn và đóng gói

- [x] RSS và Atom: 9 nguồn có sẵn, thêm nguồn riêng bằng địa chỉ blog hoặc RSS
- [x] arXiv, qua Hugging Face Papers: bài do cộng đồng chọn, có lượt thích để xếp hạng
- [x] GitHub: repo mới về LLM có từ 100 sao, bỏ repo rác và repo có dấu hiệu sao ảo
- [ ] Reddit: chặn truy cập không đăng nhập (403 với JSON, 404 với RSS, thử ngày 23/12/2026). Muốn thêm thì phải đăng ký ứng dụng Reddit để dùng API chính thức
- [x] Bật/tắt từng nguồn, xem lỗi của từng nguồn trong Cài đặt
- [x] Quy điểm của các nguồn về một thang chung, gộp tin trùng giữa các nguồn
- [x] Đóng gói `.dmg` (chip Apple, chưa có bản cho Intel)
- [ ] Bấm thử trên app thật: thêm nguồn, bật/tắt nguồn
- [ ] Nếu chia sẻ cho người khác: ký và notarize bằng tài khoản Apple Developer (99 USD/năm)

## Tùy chọn, sau giai đoạn 3

- [x] Tóm tắt tiếng Việt 2-3 câu bằng model của Apple trên máy (macOS 26, bật Apple Intelligence). Thẻ Deck được tóm tắt sẵn, tin khác bấm để tóm tắt
- [ ] Đọc bài PDF, trang cần đăng nhập và bài trên X
- [ ] Ý chính từ bình luận
- Tổng kết tuần
- Xuất sang Obsidian/Notion

## Chưa làm

Tài khoản, đồng bộ đám mây, bản mobile.
