# SciDraw 1.4 · 科學繪圖與論文插圖

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <strong>繁體中文</strong> · <a href="../../docs/i18n/ja.md">日本語</a> · <a href="../../docs/i18n/ko.md">한국어</a> · <a href="../../docs/i18n/id.md">Bahasa Indonesia</a> · <a href="../../docs/i18n/vi.md">Tiếng Việt</a> · <a href="../../docs/i18n/hi.md">हिन्दी</a><br>
  <a href="../../docs/i18n/es.md">Español</a> · <a href="../../docs/i18n/pt-BR.md">Português (Brasil)</a> · <a href="../../docs/i18n/fr.md">Français</a> · <a href="../../docs/i18n/de.md">Deutsch</a> · <a href="../../docs/i18n/it.md">Italiano</a> · <a href="../../docs/i18n/ru.md">Русский</a> · <a href="../../docs/i18n/tr.md">Türkçe</a> · <a href="../../docs/i18n/ar.md">العربية</a>
</p>

[**下載 macOS 版（DMG，17.31 MB）**](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg) · [版本說明](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.4.0) · [SHA-256](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg.sha256) · [四畫板範例](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/science.scidraw)

SciDraw 是以 **Rust 和 Tauri 2** 開發的輕量繪圖軟體，應用程式約 23.27 MB。你可以離線繪製實驗流程、編排多張子圖、編輯 LaTeX 公式，也可以讓 AI 協助修改選取的物件。手動編輯和匯出都不需要 AI 帳號。

**安裝**　適用於搭載 Apple 晶片、執行 macOS 13 以上版本的 Mac。介面目前採用簡體中文。打開 DMG，將 `SciDraw.app` 拖到「應用程式」，再退出磁碟映像檔。這個版本使用臨時簽章，尚未經過 Apple 公證，macOS 可能會阻止啟動。

## 讓 AI 只調整選取的部分

在啟動範例選取藍色的取樣帶，按一下鏈結圖示，開啟「外部 Agent」。啟用本機橋接後，用「复制配置」把設定貼到支援 MCP 的助理。配對時選擇「预览后确认」。你也可以使用內附的命令列工具（CLI）。

> 請保留取樣帶的 25 格，只將最後 10 格加深。請先顯示預覽，保持標題和連接線的位置。

要增刪節點時，請另外授權「局部重绘」。每次都能[並排檢視修改前後](../verification/build17/review.png)，確認後可按 ⌘Z 一次復原。本機橋接預設關閉。外部助理可能會將獲准讀取的內容傳給模型服務，請先確認表格內保留了哪些欄位。

## 從「科研」選單開始

- **AI 论文识图**　[框選 PDF 或圖片](../verification/build17/recognition.png)，在本機辨識中英文、圖框和連線。匯入新畫板前請核對文字和箭頭方向。
- **数据图表**　匯入 [CSV](https://github.com/Huan-Xee/SciDraw/blob/v1.4.0/resources/examples/measurements.csv) 或 [Excel](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/measurements.xlsx)，切換折線圖、散佈圖、盒鬚圖和熱圖。
- **实验照片与显微图**　按照儀器提供的原圖像素校正值加入[比例尺、局部放大圖和箭頭](../verification/build17/photo.png)，再檢查刊印解析度。

按 ⌘S 將所有畫板儲存為可編輯的 `.scidraw` 專案。按 ⇧⌘E 將目前畫板匯出成 PDF、SVG 或 PNG。範例的影像與測量資料均為模擬內容。[完整使用指南（簡體中文）](../../GUIDE.md)
