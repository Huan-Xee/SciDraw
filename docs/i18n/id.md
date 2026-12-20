# SciDraw 1.4 · Editor ilustrasi ilmiah

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <a href="../../docs/i18n/zh-Hant.md">繁體中文</a> · <a href="../../docs/i18n/ja.md">日本語</a> · <a href="../../docs/i18n/ko.md">한국어</a> · <strong>Bahasa Indonesia</strong> · <a href="../../docs/i18n/vi.md">Tiếng Việt</a> · <a href="../../docs/i18n/hi.md">हिन्दी</a><br>
  <a href="../../docs/i18n/es.md">Español</a> · <a href="../../docs/i18n/pt-BR.md">Português (Brasil)</a> · <a href="../../docs/i18n/fr.md">Français</a> · <a href="../../docs/i18n/de.md">Deutsch</a> · <a href="../../docs/i18n/it.md">Italiano</a> · <a href="../../docs/i18n/ru.md">Русский</a> · <a href="../../docs/i18n/tr.md">Türkçe</a> · <a href="../../docs/i18n/ar.md">العربية</a>
</p>

[**Unduh untuk macOS (DMG, 17,31 MB)**](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg) · [Catatan rilis](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.4.0) · [SHA-256](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg.sha256) · [Contoh proyek dengan empat papan gambar](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/science.scidraw)

SciDraw adalah editor ringan berukuran 23,27 MB yang dibuat dengan **Rust dan Tauri 2**. Anda dapat menggambar alur eksperimen, menyisipkan rumus LaTeX, dan menata beberapa panel untuk artikel ilmiah. Penyuntingan dan ekspor dapat dilakukan secara luring tanpa akun AI.

**Instalasi.** Gunakan Mac dengan Apple Silicon dan macOS 13 atau lebih baru. Antarmuka aplikasi menggunakan bahasa Mandarin dengan aksara sederhana. Buka DMG, seret `SciDraw.app` ke folder Aplikasi, lalu keluarkan citra disk. Versi ini menggunakan tanda tangan ad hoc dan belum dinotarisasi oleh Apple. macOS mungkin memblokir aplikasi saat dibuka.

## Minta AI mengubah bagian yang dipilih

Pilih pita biru pada contoh awal, lalu klik ikon rantai. Di **外部 Agent**, aktifkan **启用本机桥接** dan gunakan **复制配置** untuk menyalin konfigurasi ke asisten yang mendukung MCP. Saat mengizinkan koneksi, pilih **预览后确认** agar Anda dapat meninjau usulan perubahan. SciDraw juga menyertakan antarmuka baris perintah (CLI).

> Pertahankan 25 kotak pada pita yang dipilih dan beri warna lebih gelap hanya pada 10 kotak terakhir. Tampilkan pratinjau tanpa memindahkan judul atau panah.

Untuk menambah atau menghapus simpul, berikan izin **局部重绘**. [Bandingkan kedua versi](../verification/build17/review.png) sebelum menyetujui setiap usulan. Tekan ⌘Z untuk membatalkan seluruh perubahan sekaligus. Koneksi eksternal awalnya nonaktif. Asisten dapat meneruskan data yang Anda izinkan untuk dibaca, termasuk tabel tersimpan, kepada penyedia model.

## Alat di menu 科研

- **AI 论文识图** mengenali teks berbahasa Mandarin dan Inggris, kotak, serta garis penghubung secara lokal dari [bagian PDF atau gambar yang Anda pilih](../verification/build17/recognition.png). Periksa label dan arah panah.
- **数据图表** membuat grafik garis, diagram pencar, diagram kotak dan kumis, serta peta panas dari [CSV](https://github.com/Huan-Xee/SciDraw/blob/v1.4.0/resources/examples/measurements.csv) atau [Excel](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/measurements.xlsx).
- **实验照片与显微图** menggunakan kalibrasi piksel gambar asli untuk menambahkan [batang skala, detail yang diperbesar, dan panah](../verification/build17/photo.png).

Tekan ⌘S untuk menyimpan semua papan gambar dalam proyek `.scidraw` yang bisa disunting kembali. Tekan ⇧⌘E untuk mengekspor papan aktif ke PDF, SVG, atau PNG. Gambar dan hasil pengukuran pada contoh merupakan simulasi.
