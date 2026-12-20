# SciDraw 1.4 · Công cụ vẽ hình minh họa khoa học

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <a href="../../docs/i18n/zh-Hant.md">繁體中文</a> · <a href="../../docs/i18n/ja.md">日本語</a> · <a href="../../docs/i18n/ko.md">한국어</a> · <a href="../../docs/i18n/id.md">Bahasa Indonesia</a> · <strong>Tiếng Việt</strong> · <a href="../../docs/i18n/hi.md">हिन्दी</a><br>
  <a href="../../docs/i18n/es.md">Español</a> · <a href="../../docs/i18n/pt-BR.md">Português (Brasil)</a> · <a href="../../docs/i18n/fr.md">Français</a> · <a href="../../docs/i18n/de.md">Deutsch</a> · <a href="../../docs/i18n/it.md">Italiano</a> · <a href="../../docs/i18n/ru.md">Русский</a> · <a href="../../docs/i18n/tr.md">Türkçe</a> · <a href="../../docs/i18n/ar.md">العربية</a>
</p>

[**Tải cho macOS (DMG, 17,31 MB)**](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg) · [Ghi chú phát hành](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.4.0) · [SHA-256](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg.sha256) · [Dự án mẫu gồm bốn bảng vẽ](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/science.scidraw)

SciDraw là ứng dụng gọn nhẹ có dung lượng 23,27 MB, được phát triển bằng **Rust và Tauri 2**. Bạn có thể vẽ sơ đồ quy trình thí nghiệm, soạn công thức LaTeX và ghép nhiều biểu đồ thành một hình cho bài báo. Có thể chỉnh sửa và xuất hình ngoại tuyến mà không cần tài khoản AI.

**Cài đặt.** Cần máy Mac dùng chip Apple Silicon chạy macOS 13 trở lên. Giao diện ứng dụng hiện dùng tiếng Trung giản thể. Mở tệp DMG, kéo `SciDraw.app` vào thư mục Ứng dụng rồi tháo ảnh đĩa. Bản này dùng chữ ký ad hoc và chưa được Apple công chứng. macOS có thể chặn ứng dụng khi mở.

## Dùng AI để sửa phần đã chọn

Chọn dải màu xanh lam trong ví dụ khi khởi động rồi nhấp vào biểu tượng mắt xích. Trong **外部 Agent**, bật **启用本机桥接** và dùng **复制配置** để sao chép cấu hình sang trợ lý hỗ trợ MCP. Khi cấp quyền kết nối, chọn **预览后确认** để xem trước thay đổi. Bạn cũng có thể dùng giao diện dòng lệnh (CLI) đi kèm.

> Giữ nguyên 25 ô trong dải đã chọn và chỉ tô đậm 10 ô cuối. Cho tôi xem trước kết quả, giữ nguyên vị trí của tiêu đề và các mũi tên.

Để thêm hoặc xóa nút, hãy cấp quyền **局部重绘**. [So sánh hai phiên bản](../verification/build17/review.png) trước khi duyệt từng đề xuất. Nhấn ⌘Z để hoàn tác cả nhóm thay đổi. Kết nối ngoài mặc định tắt. Trợ lý có thể gửi dữ liệu bạn cho phép đọc, kể cả bảng đã lưu, đến nhà cung cấp mô hình.

## Công cụ trong trình đơn 科研

- **AI 论文识图** nhận dạng ngay trên máy các nhãn tiếng Trung và tiếng Anh, khung và đường nối trong [vùng đã chọn của tệp PDF hoặc ảnh](../verification/build17/recognition.png). Hãy kiểm tra nội dung và hướng mũi tên.
- **数据图表** tạo biểu đồ đường, biểu đồ phân tán, biểu đồ hộp và bản đồ nhiệt từ tệp [CSV](https://github.com/Huan-Xee/SciDraw/blob/v1.4.0/resources/examples/measurements.csv) hoặc [Excel](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/measurements.xlsx).
- **实验照片与显微图** dùng độ dài thực của mỗi điểm ảnh gốc để thêm [thước tỷ lệ, vùng phóng to và mũi tên](../verification/build17/photo.png).

Nhấn ⌘S để lưu mọi bảng vẽ vào dự án `.scidraw` có thể chỉnh sửa. Nhấn ⇧⌘E để xuất bảng đang mở sang PDF, SVG hoặc PNG. Ảnh và số liệu đo trong ví dụ đều là dữ liệu mô phỏng.
