# SciDraw 1.4 · Figure scientifiche per la pubblicazione

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <a href="../../docs/i18n/zh-Hant.md">繁體中文</a> · <a href="../../docs/i18n/ja.md">日本語</a> · <a href="../../docs/i18n/ko.md">한국어</a> · <a href="../../docs/i18n/id.md">Bahasa Indonesia</a> · <a href="../../docs/i18n/vi.md">Tiếng Việt</a> · <a href="../../docs/i18n/hi.md">हिन्दी</a><br>
  <a href="../../docs/i18n/es.md">Español</a> · <a href="../../docs/i18n/pt-BR.md">Português (Brasil)</a> · <a href="../../docs/i18n/fr.md">Français</a> · <a href="../../docs/i18n/de.md">Deutsch</a> · <strong>Italiano</strong> · <a href="../../docs/i18n/ru.md">Русский</a> · <a href="../../docs/i18n/tr.md">Türkçe</a> · <a href="../../docs/i18n/ar.md">العربية</a>
</p>

[**Scarica per macOS (DMG, 17,31 MB)**](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg) · [Note di rilascio](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.4.0) · [SHA-256](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg.sha256) · [Esempio con quattro tavole](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/science.scidraw)

SciDraw è un editor di 23,27 MB sviluppato con **Rust e Tauri 2**. Puoi disegnare un protocollo sperimentale, inserire formule LaTeX e riunire più grafici in una figura per un articolo. La modifica e l’esportazione funzionano anche offline, senza un account per servizi di IA.

**Installazione.** È necessario un Mac con chip Apple e macOS 13 o successivo. L’interfaccia è in cinese semplificato. Apri il DMG, trascina `SciDraw.app` in Applicazioni ed espelli l’immagine disco. Questa versione ha una firma ad hoc e non è stata autenticata da Apple. macOS potrebbe bloccarne l’apertura.

## Chiedi all’IA di modificare la selezione

Nell’esempio iniziale seleziona la striscia blu e fai clic sull’icona della catena. In **外部 Agent** attiva **启用本机桥接**. Usa **复制配置** per copiare la configurazione nell’assistente compatibile con MCP. Quando autorizzi la connessione scegli **预览后确认** per controllare l’anteprima. Puoi anche usare l’interfaccia a riga di comando (CLI).

> Mantieni le 25 celle della striscia selezionata ed evidenzia solo le ultime 10. Mostrami un’anteprima senza spostare i titoli o le frecce.

Per aggiungere o eliminare nodi concedi l’autorizzazione **局部重绘**. [Confronta le versioni](../verification/build17/review.png) prima di approvare ciascuna proposta. Con ⌘Z annulli tutte le modifiche in un solo passaggio. La connessione esterna è disattivata per impostazione predefinita. L’assistente può trasmettere al fornitore del modello i dati a cui concedi accesso, comprese le tabelle salvate.

## Strumenti nel menu 科研

- **AI 论文识图** riconosce sul Mac testi in cinese e inglese, riquadri e collegamenti in [un’area di un PDF o di un’immagine](../verification/build17/recognition.png). Verifica le etichette e la direzione delle frecce.
- **数据图表** crea grafici a linee, diagrammi di dispersione, diagrammi a scatola e baffi e mappe di calore da file [CSV](https://github.com/Huan-Xee/SciDraw/blob/v1.4.0/resources/examples/measurements.csv) o [Excel](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/measurements.xlsx).
- **实验照片与显微图** usa la calibrazione dei pixel originali per aggiungere [una barra di scala, un dettaglio ingrandito e frecce](../verification/build17/photo.png).

Premi ⌘S per salvare tutte le tavole in un progetto `.scidraw` modificabile e ⇧⌘E per esportare la tavola attiva in PDF, SVG o PNG. Le immagini e le misure di esempio sono simulate.
