# SciDraw · 科學繪圖與論文插圖

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <strong>繁體中文</strong> · <a href="fr.md">Français</a> · <a href="ja.md">日本語</a> · <a href="de.md">Deutsch</a> · <a href="es.md">Español</a>
</p>

[**下載 macOS 版（DMG，17.25 MB）**](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-macOS-arm64.dmg) · [版本說明](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.6.0) · [SHA-256](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-macOS-arm64.dmg.sha256) · [範例與資料表（ZIP）](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-Examples.zip) · [四畫板範例](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.6.0/resources/examples/science.scidraw)

SciDraw 是以 **Rust 和 Tauri 2** 開發的輕量繪圖軟體，應用程式約 24.71 MB。你可以離線繪製實驗流程、編排多張子圖、編輯 LaTeX 公式，也可以讓 AI 協助修改選取的物件。手動編輯和匯出都不需要 AI 帳號。

**安裝**　適用於搭載 Apple 晶片、執行 macOS 13 以上版本的 Mac。打開 DMG，將 `SciDraw.app` 拖到「應用程式」，再退出磁碟映像檔。這個版本使用臨時簽章，尚未經過 Apple 公證，macOS 可能會阻止啟動。

在**1.6.0（組建 21）**中，按一下右下角的地球圖示，或從「SciDraw → 語言」選擇簡體中文、繁體中文、英語、法語、日語、德語或西班牙語。SciDraw 會記住你的選擇，並保留原有圖稿文字。取樣帶的標註語言和圖片文字辨識語言可以分別設定。

按 **⌘,** 或點選右下角的齒輪，即可開啟「SciDraw → 設定…」。你可以選擇外觀和啟動時顯示的圖稿，並設定格線、對齊、匯出格式及本機 AI 模型。變更會自動儲存在這台 Mac 上。

**AI 工具**　1.6 提供 13 個 MCP 工具。請從新版「外部代理程式」重新複製設定。讀取預覽圖、建立專案、儲存專案及匯出目前畫板都必須分別授權，預設關閉。儲存會寫入所有畫板，匯出也會包含未選取的圖形和照片。

![SciDraw 繁體中文介面，選取 25 格的取樣帶後可在右側調整參數。](../verification/build20/zh-Hant.png)

## 1.6 新功能

按兩下元件庫中的圖形，即可依預設大小插入。按一下圖形後，在畫板上點一下即可放置，按住拖曳可指定大小。圓形、正方形、相片與多數圖示預設鎖定長寬比，矩形、橢圓及流程框可自由拉伸。按住 Shift 可暫時切換。

透過浮動工具列或右鍵選單，可以旋轉、傾斜、翻轉、編輯頂點，以及套用漸層和陰影。在「設定」中可為 30 項操作自訂快捷鍵。使用新變形功能、手動設定長寬比鎖定或外觀效果的圖稿需要 SciDraw 1.6 或更新版本。[圖解說明](../design-1.6.md#简体中文)

## 讓 AI 只調整選取的部分

在啟動範例選取藍色的取樣帶，按一下鏈結圖示，開啟「外部代理程式」。點選「啟用本機橋接」，再用「複製配置」把設定貼到支援 MCP 的助理。配對時選擇「預覽後確認」。你也可以使用內附的命令列工具（CLI）。

> 請保留取樣帶的 25 格，只將最後 10 格加深。請先顯示預覽，保持標題和連接線的位置。

要增刪節點時，請另外授權「區域性重繪」。每次都能[並排檢視修改前後](../verification/build17/review.png)，確認後可按 ⌘Z 一次復原。本機橋接預設關閉。外部助理可能會將獲准讀取的內容傳給模型服務，請先確認表格內保留了哪些欄位。

## 從「科研」選單開始

- **AI 論文圖像辨識**　[框選 PDF 或圖片](../verification/build17/recognition.png)，選擇圖中文字的語言，在本機辨識文字、圖框和連線。匯入新畫板前請核對文字和箭頭方向。
- **資料圖表**　匯入 [CSV](https://github.com/Huan-Xee/SciDraw/blob/v1.6.0/resources/examples/measurements.csv) 或 [Excel](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.6.0/resources/examples/measurements.xlsx)，切換折線圖、散佈圖、盒鬚圖和熱圖。
- **實驗照片與顯微圖**　按照儀器提供的原圖像素校正值加入[比例尺、局部放大圖和箭頭](../verification/build17/photo.png)，再檢查刊印解析度。

按 ⌘S 將所有畫板儲存為可編輯的 `.scidraw` 專案。按 ⇧⌘E 將目前畫板匯出成 PDF、SVG 或 PNG。範例的影像與測量資料均為模擬內容。[完整使用指南（簡體中文）](../../GUIDE.md)
