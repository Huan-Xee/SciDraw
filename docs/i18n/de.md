# SciDraw 1.4 · Wissenschaftliche Abbildungen erstellen

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <a href="../../docs/i18n/zh-Hant.md">繁體中文</a> · <a href="../../docs/i18n/ja.md">日本語</a> · <a href="../../docs/i18n/ko.md">한국어</a> · <a href="../../docs/i18n/id.md">Bahasa Indonesia</a> · <a href="../../docs/i18n/vi.md">Tiếng Việt</a> · <a href="../../docs/i18n/hi.md">हिन्दी</a><br>
  <a href="../../docs/i18n/es.md">Español</a> · <a href="../../docs/i18n/pt-BR.md">Português (Brasil)</a> · <a href="../../docs/i18n/fr.md">Français</a> · <strong>Deutsch</strong> · <a href="../../docs/i18n/it.md">Italiano</a> · <a href="../../docs/i18n/ru.md">Русский</a> · <a href="../../docs/i18n/tr.md">Türkçe</a> · <a href="../../docs/i18n/ar.md">العربية</a>
</p>

[**Für macOS herunterladen (DMG, 17,31 MB)**](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg) · [Versionshinweise](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.4.0) · [SHA-256](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg.sha256) · [Beispiel mit vier Zeichenflächen](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/science.scidraw)

Mit SciDraw können Sie Versuchsabläufe skizzieren, LaTeX-Formeln setzen und mehrere Diagramme zu einer Abbildung für eine Publikation zusammenfügen. Die mit **Rust und Tauri 2** entwickelte App belegt 23,27 MB. Bearbeiten und exportieren können Sie auch offline und ohne KI-Konto.

**Installation.** Sie benötigen einen Mac mit Apple-Chip und macOS 13 oder neuer. Die Benutzeroberfläche ist auf vereinfachtem Chinesisch. Öffnen Sie die DMG-Datei, ziehen Sie `SciDraw.app` in den Ordner „Programme“ und werfen Sie das Image aus. Diese Version trägt eine Ad-hoc-Signatur und wurde von Apple nicht notarisiert. macOS kann den Start blockieren.

## Nur die Auswahl mit KI bearbeiten

Markieren Sie im Startbeispiel den blauen Streifen und klicken Sie auf das Kettensymbol. Aktivieren Sie unter **外部 Agent** die lokale Verbindung mit **启用本机桥接**. Kopieren Sie mit **复制配置** die Konfiguration in Ihren MCP-fähigen Assistenten. Wählen Sie beim Verbinden **预览后确认**, um Änderungen vorab zu prüfen. Auch eine Kommandozeile (CLI) ist enthalten.

> Behalte alle 25 Felder des ausgewählten Streifens bei und hebe nur die letzten 10 hervor. Zeige eine Vorschau, ohne Überschriften oder Pfeile zu verschieben.

Zum Hinzufügen oder Löschen von Knoten ist die Freigabe **局部重绘** erforderlich. [Vergleichen Sie beide Fassungen](../verification/build17/review.png), bevor Sie den Vorschlag annehmen. Mit ⌘Z machen Sie alle Änderungen dieses Schritts rückgängig. Externe Verbindungen sind anfangs deaktiviert. Ein Assistent kann freigegebene Daten einschließlich gespeicherter Tabellen an den Modellanbieter übermitteln.

## Werkzeuge im Menü 科研

- **AI 论文识图** erkennt in einem [ausgewählten PDF- oder Bildausschnitt](../verification/build17/recognition.png) lokal chinesischen und englischen Text, Rahmen und Verbindungslinien. Prüfen Sie Beschriftungen und Pfeilrichtungen.
- **数据图表** erstellt aus [CSV-](https://github.com/Huan-Xee/SciDraw/blob/v1.4.0/resources/examples/measurements.csv) oder [Excel-Daten](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/measurements.xlsx) Linien- und Streudiagramme, Boxplots und Heatmaps.
- **实验照片与显微图** verwendet die Kalibrierung des Originalbildes für [Maßstabsbalken, vergrößerte Ausschnitte und Pfeile](../verification/build17/photo.png).

Mit ⌘S speichern Sie alle Zeichenflächen als bearbeitbares `.scidraw`-Projekt. Mit ⇧⌘E exportieren Sie die aktive Zeichenfläche als PDF, SVG oder PNG. Die Beispielbilder und Messwerte sind simuliert.
