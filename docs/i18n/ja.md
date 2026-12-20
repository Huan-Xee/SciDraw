# SciDraw 1.4 · 論文の図を作成・編集する

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <a href="../../docs/i18n/zh-Hant.md">繁體中文</a> · <strong>日本語</strong> · <a href="../../docs/i18n/ko.md">한국어</a> · <a href="../../docs/i18n/id.md">Bahasa Indonesia</a> · <a href="../../docs/i18n/vi.md">Tiếng Việt</a> · <a href="../../docs/i18n/hi.md">हिन्दी</a><br>
  <a href="../../docs/i18n/es.md">Español</a> · <a href="../../docs/i18n/pt-BR.md">Português (Brasil)</a> · <a href="../../docs/i18n/fr.md">Français</a> · <a href="../../docs/i18n/de.md">Deutsch</a> · <a href="../../docs/i18n/it.md">Italiano</a> · <a href="../../docs/i18n/ru.md">Русский</a> · <a href="../../docs/i18n/tr.md">Türkçe</a> · <a href="../../docs/i18n/ar.md">العربية</a>
</p>

[**macOS 版をダウンロード（DMG、17.31 MB）**](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg) · [リリースノート](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.4.0) · [SHA-256](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg.sha256) · [4 枚のアートボードを含む作例](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/science.scidraw)

SciDraw は **Rust と Tauri 2** で開発した軽量な作図アプリです。アプリ本体は 23.27 MB。実験手順やモデルの構成を図にして、LaTeX の数式やグラフと一緒に配置できます。作図から書き出しまでオフラインで使えます。

**動作環境**　Apple シリコン搭載の Mac、macOS 13 以降。画面の表示言語は中国語（簡体字）です。DMG を開き、`SciDraw.app` を「アプリケーション」にドラッグしてからディスクイメージを取り出します。この版はアドホック署名のみで Apple の公証を受けていないため、macOS が起動をブロックする場合があります。

## 選択した部分だけを AI に修正してもらう

起動時の作例で青い帯を選び、鎖のアイコンから「外部 Agent」を開きます。「启用本机桥接」で接続を有効にし、「复制配置」でコピーした設定を MCP 対応のアシスタントに登録します。接続時に「预览后确认」を選んで、次のように依頼します。付属の CLI も使えます。

> 選択した帯は全 25 マスのまま、末尾の 10 マスだけを濃くしてください。見出しと矢印は動かさず、まずプレビューを見せてください。

「局部重绘」で要素の追加や削除を許可した場合も、[変更前と変更後](../verification/build17/review.png)を確認してから適用できます。⌘Z でまとめて元に戻せます。外部接続は初期設定では無効です。接続先のアシスタントが、読み取りを許可した表や図の内容をモデル提供元に送信する場合があります。

## 「科研」メニューで試せること

- **AI 论文识图**　[PDF や画像の一部を選択](../verification/build17/recognition.png)し、英語や中国語の文字、枠、接続線を端末上で認識します。文字と矢印の向きを確認してから新しいアートボードに追加します。
- **数据图表**　[CSV](https://github.com/Huan-Xee/SciDraw/blob/v1.4.0/resources/examples/measurements.csv) や [Excel](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/measurements.xlsx) の表から折れ線グラフ、散布図、箱ひげ図、ヒートマップを作成します。
- **实验照片与显微图**　元画像の 1 ピクセル当たりの実長を入力し、[スケールバーや拡大図、矢印](../verification/build17/photo.png)を追加します。

⌘S で全アートボードを編集可能な `.scidraw` ファイルに保存します。⇧⌘E で表示中のアートボードを PDF、SVG、PNG に書き出せます。作例の画像と測定値はデモ用の模擬データです。
