# SciDraw · 論文の図を作成・編集する

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <a href="zh-Hant.md">繁體中文</a> · <a href="fr.md">Français</a> · <strong>日本語</strong> · <a href="de.md">Deutsch</a> · <a href="es.md">Español</a>
</p>

[**macOS 版をダウンロード（DMG、17.25 MB）**](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-macOS-arm64.dmg) · [リリースノート](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.6.0) · [SHA-256](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-macOS-arm64.dmg.sha256) · [作例とサンプルデータ（ZIP）](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-Examples.zip) · [4 枚のアートボードを含む作例](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.6.0/resources/examples/science.scidraw)

SciDraw は **Rust と Tauri 2** で開発した軽量な作図アプリです。アプリ本体は 24.71 MB。実験手順やモデルの構成を図にして、LaTeX の数式やグラフと一緒に配置できます。作図から書き出しまでオフラインで使えます。

**動作環境**　Apple シリコン搭載の Mac、macOS 13 以降。DMG を開き、`SciDraw.app` を「アプリケーション」にドラッグしてからディスクイメージを取り出します。この版はアドホック署名のみで Apple の公証を受けていないため、macOS が起動をブロックする場合があります。

**1.6.0（ビルド 21）**では、右下の地球アイコンまたは **SciDraw → 言語** から簡体字中国語、繁体字中国語、英語、フランス語、日本語、ドイツ語、スペイン語を選べます。表示言語は保存され、作成済みの図中文字は変わりません。サンプリング帯のラベルと文字認識の言語は個別に選択できます。

**⌘,** を押すか、右下の歯車をクリックすると、**SciDraw → 設定…** が開きます。外観、起動時に開く図面、グリッドとスナップ、書き出し形式、ローカル AI モデルを設定できます。変更はこの Mac に自動保存されます。

**AI ツール**　1.6 では 13 個の MCP ツールを利用できます。新しい版で接続設定をコピーし直してください。プレビューの読み取り、プロジェクトの新規作成と保存、現在のアートボードの書き出しは、初期状態ではすべて無効です。必要な項目だけを許可してください。保存の対象は全アートボードです。書き出しには選択していない図形や写真も含まれます。

![日本語の SciDraw。25 マスのサンプリング帯を選択し、右側に設定を表示した画面。](../verification/build20/ja.png)

## 1.6 の新機能

図形をダブルクリックすると既定のサイズで挿入できます。図形を一度クリックし、アートボード上でクリックするとその位置に配置でき、ドラッグすると大きさを指定できます。円、正方形、写真、ほとんどのアイコンは縦横比が固定され、長方形や楕円は自由に変形できます。Shift キーを押している間だけ切り替えられます。

フローティングツールバーや右クリックメニューから、回転、傾斜、反転、頂点の編集、グラデーションや影の設定ができます。設定では 30 種類の操作にショートカットを割り当てられます。新しい変形機能、手動での縦横比の固定、外観効果を使ったプロジェクトには SciDraw 1.6 以降が必要です。[図解ガイド](../design-1.6.md)

## 選択した部分だけを AI に修正してもらう

起動時の作例で青い帯を選び、鎖のアイコンから「外部エージェント」を開きます。「ローカルブリッジを有効化」で接続を有効にし、「設定をコピー」でコピーした設定を MCP 対応のアシスタントに登録します。接続時に「プレビュー後に確認」を選んで、次のように依頼します。付属の CLI も使えます。

> 選択した帯は全 25 マスのまま、末尾の 10 マスだけを濃くしてください。見出しと矢印は動かさず、まずプレビューを見せてください。

「部分再描画」で要素の追加や削除を許可した場合も、[変更前と変更後](../verification/build17/review.png)を確認してから適用できます。⌘Z でまとめて元に戻せます。外部接続は初期設定では無効です。接続先のアシスタントが、読み取りを許可した表や図の内容をモデル提供元に送信する場合があります。

## 「研究」メニューで試せること

- **AI 論文図の認識**　[PDF や画像の一部を選択](../verification/build17/recognition.png)し、選択した言語の文字、枠、接続線を端末上で認識します。文字と矢印の向きを確認してから新しいアートボードに追加します。
- **データグラフ**　[CSV](https://github.com/Huan-Xee/SciDraw/blob/v1.6.0/resources/examples/measurements.csv) や [Excel](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.6.0/resources/examples/measurements.xlsx) の表から折れ線グラフ、散布図、箱ひげ図、ヒートマップを作成します。
- **実験写真と顕微鏡画像**　元画像の 1 ピクセル当たりの実長を入力し、[スケールバーや拡大図、矢印](../verification/build17/photo.png)を追加します。

⌘S で全アートボードを編集可能な `.scidraw` ファイルに保存します。⇧⌘E で表示中のアートボードを PDF、SVG、PNG に書き出せます。作例の画像と測定値はデモ用の模擬データです。
