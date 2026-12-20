# SciDraw 1.4 · Création de figures scientifiques

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <a href="../../docs/i18n/zh-Hant.md">繁體中文</a> · <a href="../../docs/i18n/ja.md">日本語</a> · <a href="../../docs/i18n/ko.md">한국어</a> · <a href="../../docs/i18n/id.md">Bahasa Indonesia</a> · <a href="../../docs/i18n/vi.md">Tiếng Việt</a> · <a href="../../docs/i18n/hi.md">हिन्दी</a><br>
  <a href="../../docs/i18n/es.md">Español</a> · <a href="../../docs/i18n/pt-BR.md">Português (Brasil)</a> · <strong>Français</strong> · <a href="../../docs/i18n/de.md">Deutsch</a> · <a href="../../docs/i18n/it.md">Italiano</a> · <a href="../../docs/i18n/ru.md">Русский</a> · <a href="../../docs/i18n/tr.md">Türkçe</a> · <a href="../../docs/i18n/ar.md">العربية</a>
</p>

[**Télécharger pour macOS (DMG, 17,31 Mo)**](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg) · [Notes de version](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.4.0) · [SHA-256](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg.sha256) · [Exemple avec quatre plans de travail](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/science.scidraw)

SciDraw est un éditeur de 23,27 Mo développé en **Rust avec Tauri 2**. Dessinez un protocole expérimental, ajoutez des équations LaTeX et assemblez plusieurs graphiques pour un article. Vous pouvez créer et exporter vos figures hors ligne, sans compte auprès d’un service d’IA.

**Installation.** Il vous faut un Mac avec puce Apple sous macOS 13 ou une version ultérieure. L’interface est en chinois simplifié. Ouvrez le DMG, faites glisser `SciDraw.app` dans Applications, puis éjectez l’image disque. Cette version porte une signature ad hoc et n’a pas été notariée par Apple. macOS peut en bloquer l’ouverture.

## Demander à l’IA de modifier une sélection

Dans l’exemple qui s’ouvre au démarrage, sélectionnez la bande bleue et cliquez sur l’icône de chaîne. Dans **外部 Agent**, activez **启用本机桥接** et cliquez sur **复制配置** pour copier la configuration dans votre assistant compatible MCP. Choisissez **预览后确认** lors de la connexion. Vous pouvez aussi utiliser l’interface en ligne de commande (CLI).

> Conserve les 25 cases de la bande sélectionnée et mets en évidence les 10 dernières seulement. Montre-moi un aperçu sans déplacer les titres ni les flèches.

Pour ajouter ou supprimer des éléments, accordez l’autorisation **局部重绘**. [Comparez les deux versions](../verification/build17/review.png) avant de valider chaque proposition. ⌘Z annule l’ensemble des modifications. La connexion externe est désactivée par défaut. L’assistant peut transmettre au fournisseur du modèle les données dont vous autorisez la lecture, y compris les tableaux enregistrés.

## Les outils du menu 科研

- **AI 论文识图** permet de [sélectionner une zone dans un PDF ou une image](../verification/build17/recognition.png). La reconnaissance locale détecte les textes chinois et anglais, les cadres et les liaisons. Vérifiez les libellés et le sens des flèches.
- **数据图表** permet de créer des courbes, des nuages de points, des boîtes à moustaches ou des cartes de chaleur à partir de fichiers [CSV](https://github.com/Huan-Xee/SciDraw/blob/v1.4.0/resources/examples/measurements.csv) ou [Excel](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/measurements.xlsx).
- **实验照片与显微图** utilise la taille physique d’un pixel de l’image originale pour ajouter [une barre d’échelle, un détail agrandi et des flèches](../verification/build17/photo.png).

⌘S enregistre tous les plans de travail dans un projet `.scidraw` modifiable. ⇧⌘E exporte le plan actif en PDF, SVG ou PNG. Les images et mesures de l’exemple sont simulées.
