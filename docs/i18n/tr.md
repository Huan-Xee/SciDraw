# SciDraw 1.4 · Bilimsel şekil düzenleyici

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <a href="../../docs/i18n/zh-Hant.md">繁體中文</a> · <a href="../../docs/i18n/ja.md">日本語</a> · <a href="../../docs/i18n/ko.md">한국어</a> · <a href="../../docs/i18n/id.md">Bahasa Indonesia</a> · <a href="../../docs/i18n/vi.md">Tiếng Việt</a> · <a href="../../docs/i18n/hi.md">हिन्दी</a><br>
  <a href="../../docs/i18n/es.md">Español</a> · <a href="../../docs/i18n/pt-BR.md">Português (Brasil)</a> · <a href="../../docs/i18n/fr.md">Français</a> · <a href="../../docs/i18n/de.md">Deutsch</a> · <a href="../../docs/i18n/it.md">Italiano</a> · <a href="../../docs/i18n/ru.md">Русский</a> · <strong>Türkçe</strong> · <a href="../../docs/i18n/ar.md">العربية</a>
</p>

[**macOS için indir (DMG, 17,31 MB)**](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg) · [Sürüm notları](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.4.0) · [SHA-256](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg.sha256) · [Dört çalışma yüzeyi içeren örnek](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/science.scidraw)

SciDraw, **Rust ve Tauri 2** ile geliştirilmiş, 23,27 MB boyutunda hafif bir çizim uygulamasıdır. Deney akışını çizebilir, LaTeX denklemlerini düzenleyebilir ve birden fazla grafiği makaleniz için tek bir şekilde birleştirebilirsiniz. Düzenleme ve dışa aktarma için internet bağlantısı veya yapay zekâ hesabı gerekmez.

**Kurulum.** Apple Silicon çipli, macOS 13 veya daha yeni bir sürüm çalıştıran Mac gerekir. Uygulamanın arayüzü basitleştirilmiş Çincedir. DMG dosyasını açın, `SciDraw.app` dosyasını Uygulamalar klasörüne sürükleyin ve disk görüntüsünü çıkarın. Bu sürüm ad hoc imzalıdır ve Apple’ın noter onayından geçmemiştir. macOS uygulamanın açılmasını engelleyebilir.

## Yapay zekâ ile seçili alanı düzenleme

Açılış örneğindeki mavi şeridi seçip zincir simgesine tıklayın. **外部 Agent** bölümünde **启用本机桥接** ile yerel bağlantıyı etkinleştirin. **复制配置** ile yapılandırmayı kopyalayıp MCP destekli asistanınıza ekleyin. Bağlantıya izin verirken **预览后确认** seçeneğini seçin. Uygulamanın komut satırı arayüzünü (CLI) de kullanabilirsiniz.

> Seçili şeritteki 25 hücreyi koru ve yalnızca son 10 hücreyi koyu renkle vurgula. Başlıkların ve okların konumlarını değiştirme. Önce bir önizleme göster.

Düğüm eklemek veya silmek için **局部重绘** izni verin. Her öneriyi onaylamadan önce [iki sürümü karşılaştırın](../verification/build17/review.png). ⌘Z ile değişikliklerin tamamını tek adımda geri alabilirsiniz. Dış bağlantı başlangıçta kapalıdır. Asistan, kayıtlı tablolar da dahil olmak üzere okumasına izin verdiğiniz verileri model sağlayıcısına gönderebilir.

## 科研 menüsündeki araçlar

- **AI 论文识图**, [bir PDF veya görüntüde seçtiğiniz alandaki](../verification/build17/recognition.png) Çince ve İngilizce metinleri, kutuları ve bağlantıları cihazınızda tanır. Etiketleri ve okların yönünü kontrol edin.
- **数据图表** ile [CSV](https://github.com/Huan-Xee/SciDraw/blob/v1.4.0/resources/examples/measurements.csv) veya [Excel](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/measurements.xlsx) tablolarından çizgi, dağılım ve kutu grafikleri ya da ısı haritaları oluşturun.
- **实验照片与显微图** ile orijinal görüntünün piksel kalibrasyonunu kullanarak [ölçek çubuğu, büyütülmüş detay ve oklar](../verification/build17/photo.png) ekleyin.

⌘S ile tüm çalışma yüzeylerini düzenlenebilir bir `.scidraw` projesine kaydedin. ⇧⌘E ile etkin yüzeyi PDF, SVG veya PNG olarak dışa aktarın. Örnekteki görseller ve ölçümler deneme amacıyla üretilmiştir.
