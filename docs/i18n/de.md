# SciDraw · Wissenschaftliche Abbildungen erstellen

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <a href="zh-Hant.md">繁體中文</a> · <a href="fr.md">Français</a> · <a href="ja.md">日本語</a> · <strong>Deutsch</strong> · <a href="es.md">Español</a>
</p>

[**Für macOS herunterladen (DMG, 17,25 MB)**](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-macOS-arm64.dmg) · [Versionshinweise](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.6.0) · [SHA-256](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-macOS-arm64.dmg.sha256) · [Beispiele und Daten (ZIP)](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-Examples.zip) · [Beispiel mit vier Zeichenflächen](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.6.0/resources/examples/science.scidraw)

Mit SciDraw können Sie Versuchsabläufe skizzieren, LaTeX-Formeln setzen und mehrere Diagramme zu einer Abbildung für eine Publikation zusammenfügen. Die mit **Rust und Tauri 2** entwickelte App belegt 24,71 MB. Bearbeiten und exportieren können Sie auch offline und ohne KI-Konto.

**Installation.** Sie benötigen einen Mac mit Apple-Chip und macOS 13 oder neuer. Öffnen Sie die DMG-Datei, ziehen Sie `SciDraw.app` in den Ordner „Programme“ und werfen Sie das Image aus. Diese Version trägt eine Ad-hoc-Signatur und wurde von Apple nicht notarisiert. macOS kann den Start blockieren.

In **Version 1.6.0 (Build 21)** wählen Sie unten rechts über die Weltkugel oder unter **SciDraw → Sprache** zwischen vereinfachtem und traditionellem Chinesisch, Englisch, Französisch, Japanisch, Deutsch und Spanisch. SciDraw merkt sich die Auswahl. Texte in der Zeichnung bleiben erhalten. Die Sprache für Bandbeschriftungen und die Texterkennung lässt sich getrennt einstellen.

Öffnen Sie **SciDraw → Einstellungen…** mit **⌘,** oder über das Zahnrad unten rechts. Dort wählen Sie das Erscheinungsbild und die Zeichnung beim Start. Auch Raster, Einrasten, Export und lokale KI-Modelle lassen sich hier einstellen. SciDraw speichert die Änderungen auf diesem Mac.

**KI-Werkzeuge** · Version 1.6 bietet 13 MCP-Werkzeuge. Kopieren Sie die Konfiguration aus der neuen Version. Vorschauen lesen, Projekte anlegen, Projekte speichern und die aktive Zeichenfläche exportieren erfordern jeweils eine eigene Freigabe. Alle vier sind anfangs deaktiviert. Beim Speichern werden alle Zeichenflächen erfasst. Der Export enthält auch nicht ausgewählte Formen und Fotos.

![SciDraw auf Deutsch mit einem markierten Streifen aus 25 Feldern und den Einstellungen rechts.](../verification/build20/de.png)

## Neu in 1.6

Ein Doppelklick fügt eine Form in der Standardgröße ein. Klicken Sie einmal auf eine Form und dann auf die Zeichenfläche, um sie zu platzieren. Ziehen Sie beim Platzieren, um die Größe festzulegen. Kreise, Quadrate, Fotos und die meisten Symbole behalten ihre Proportionen. Rechtecke und Ellipsen lassen sich frei skalieren. Mit der Umschalttaste wechseln Sie vorübergehend zwischen beiden Modi.

Über die schwebende Werkzeugleiste oder das Kontextmenü können Sie Formen drehen, neigen, spiegeln, Punkte bearbeiten und Farbverläufe oder Schatten hinzufügen. In den Einstellungen lassen sich 30 Tastenkürzel anpassen. Für Projekte mit neuen Transformationen, festgelegtem Seitenverhältnis oder Effekten benötigen Sie SciDraw 1.6 oder neuer. [Anleitung mit Bildern](../design-1.6.md)

## Nur die Auswahl mit KI bearbeiten

Markieren Sie im Startbeispiel den blauen Streifen und klicken Sie auf das Kettensymbol. Aktivieren Sie unter **Externer Agent** die lokale Verbindung mit **Lokale Brücke aktivieren**. Kopieren Sie mit **Konfiguration kopieren** die Konfiguration in Ihren MCP-fähigen Assistenten. Wählen Sie beim Verbinden **Nach Vorschau bestätigen**, um Änderungen vorab zu prüfen. Auch eine Kommandozeile (CLI) ist enthalten.

> Behalte alle 25 Felder des ausgewählten Streifens bei und hebe nur die letzten 10 hervor. Zeige eine Vorschau, ohne Überschriften oder Pfeile zu verschieben.

Zum Hinzufügen oder Löschen von Knoten ist die Freigabe **Teilbereich neu zeichnen** erforderlich. [Vergleichen Sie beide Fassungen](../verification/build17/review.png), bevor Sie den Vorschlag annehmen. Mit ⌘Z machen Sie alle Änderungen dieses Schritts rückgängig. Externe Verbindungen sind anfangs deaktiviert. Ein Assistent kann freigegebene Daten einschließlich gespeicherter Tabellen an den Modellanbieter übermitteln.

## Werkzeuge im Menü Forschung

- **KI-Abbildungserkennung** erkennt in einem [ausgewählten PDF- oder Bildausschnitt](../verification/build17/recognition.png) lokal Text in der gewählten Sprache, Rahmen und Verbindungslinien. Prüfen Sie Beschriftungen und Pfeilrichtungen.
- **Diagramme** erstellt aus [CSV-](https://github.com/Huan-Xee/SciDraw/blob/v1.6.0/resources/examples/measurements.csv) oder [Excel-Daten](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.6.0/resources/examples/measurements.xlsx) Linien- und Streudiagramme, Boxplots und Heatmaps.
- **Laborfotos und Mikroskopaufnahmen** verwendet die Kalibrierung des Originalbildes für [Maßstabsbalken, vergrößerte Ausschnitte und Pfeile](../verification/build17/photo.png).

Mit ⌘S speichern Sie alle Zeichenflächen als bearbeitbares `.scidraw`-Projekt. Mit ⇧⌘E exportieren Sie die aktive Zeichenfläche als PDF, SVG oder PNG. Die Beispielbilder und Messwerte sind simuliert.
