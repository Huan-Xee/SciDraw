# SciDraw · Création de figures scientifiques

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <a href="zh-Hant.md">繁體中文</a> · <strong>Français</strong> · <a href="ja.md">日本語</a> · <a href="de.md">Deutsch</a> · <a href="es.md">Español</a>
</p>

[**Télécharger pour macOS (DMG, 17,25 Mo)**](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-macOS-arm64.dmg) · [Notes de version](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.6.0) · [SHA-256](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-macOS-arm64.dmg.sha256) · [Exemples et données (ZIP)](https://github.com/Huan-Xee/SciDraw/releases/download/v1.6.0/SciDraw-1.6.0-Examples.zip) · [Exemple avec quatre plans de travail](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.6.0/resources/examples/science.scidraw)

SciDraw est un éditeur de 24,71 Mo développé en **Rust avec Tauri 2**. Dessinez un protocole expérimental, ajoutez des équations LaTeX et assemblez plusieurs graphiques pour un article. Vous pouvez créer et exporter vos figures hors ligne, sans compte auprès d’un service d’IA.

**Installation.** Il vous faut un Mac avec puce Apple sous macOS 13 ou une version ultérieure. Ouvrez le DMG, faites glisser `SciDraw.app` dans Applications, puis éjectez l’image disque. Cette version porte une signature ad hoc et n’a pas été notariée par Apple. macOS peut en bloquer l’ouverture.

Dans la **version 1.6.0 (build 21)**, cliquez sur le globe en bas à droite ou ouvrez **SciDraw → Langue**. Les sept langues disponibles sont le chinois simplifié, le chinois traditionnel, l’anglais, le français, le japonais, l’allemand et l’espagnol. SciDraw mémorise votre choix et préserve le texte du dessin. La langue des légendes des bandes d’échantillonnage et celle de la reconnaissance de texte se règlent séparément.

Appuyez sur **⌘,** ou cliquez sur la roue dentée en bas à droite pour ouvrir **SciDraw → Réglages…**. Choisissez l’apparence et le dessin à afficher au démarrage. Vous pouvez aussi régler la grille, l’alignement, l’export et les modèles d’IA locaux. SciDraw mémorise ces choix sur ce Mac.

**Outils IA** · La version 1.6 propose 13 outils MCP. Copiez à nouveau la configuration dans cette version. L’accès aux aperçus, la création et l’enregistrement de projets ainsi que l’exportation du plan de travail actif nécessitent quatre autorisations distinctes, désactivées par défaut. L’enregistrement couvre tous les plans de travail. L’exportation inclut aussi les formes et les photos non sélectionnées.

![SciDraw en français, avec une bande de 25 cases et ses paramètres à droite.](../verification/build20/fr.png)

## Nouveautés de la version 1.6

Double-cliquez sur une forme pour l’insérer à sa taille par défaut. Un clic simple permet de la placer en cliquant sur le plan de travail ou de définir sa taille en faisant glisser le pointeur. Les cercles, les carrés, les photos et la plupart des icônes gardent leurs proportions. Les rectangles et les ellipses se redimensionnent librement. Maintenez Maj pour changer temporairement de mode.

La barre flottante et le menu contextuel permettent de faire pivoter, d’incliner ou de retourner une forme, de modifier ses points et d’appliquer des dégradés et des ombres. Les réglages permettent de personnaliser 30 raccourcis. Les projets qui utilisent les nouvelles transformations, le verrouillage manuel des proportions ou les effets nécessitent SciDraw 1.6 ou une version ultérieure. [Guide illustré](../design-1.6.md)

## Demander à l’IA de modifier une sélection

Dans l’exemple qui s’ouvre au démarrage, sélectionnez la bande bleue et cliquez sur l’icône de chaîne. Dans **Agent externe**, activez **Activer la passerelle locale** et cliquez sur **Copier la configuration** pour copier la configuration dans votre assistant compatible MCP. Choisissez **Confirmer après aperçu** lors de la connexion. Vous pouvez aussi utiliser l’interface en ligne de commande (CLI).

> Conserve les 25 cases de la bande sélectionnée et mets en évidence les 10 dernières seulement. Montre-moi un aperçu sans déplacer les titres ni les flèches.

Pour ajouter ou supprimer des éléments, accordez l’autorisation **Retouche locale**. [Comparez les deux versions](../verification/build17/review.png) avant de valider chaque proposition. ⌘Z annule l’ensemble des modifications. La connexion externe est désactivée par défaut. L’assistant peut transmettre au fournisseur du modèle les données dont vous autorisez la lecture, y compris les tableaux enregistrés.

## Les outils du menu Sciences

- **Reconnaissance de figures par IA** permet de [sélectionner une zone dans un PDF ou une image](../verification/build17/recognition.png). Choisissez la langue du texte. La reconnaissance locale détecte les libellés, les cadres et les liaisons. Vérifiez les libellés et le sens des flèches.
- **Graphiques** permet de créer des courbes, des nuages de points, des boîtes à moustaches ou des cartes de chaleur à partir de fichiers [CSV](https://github.com/Huan-Xee/SciDraw/blob/v1.6.0/resources/examples/measurements.csv) ou [Excel](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.6.0/resources/examples/measurements.xlsx).
- **Photos de laboratoire et micrographies** utilise la taille physique d’un pixel de l’image originale pour ajouter [une barre d’échelle, un détail agrandi et des flèches](../verification/build17/photo.png).

⌘S enregistre tous les plans de travail dans un projet `.scidraw` modifiable. ⇧⌘E exporte le plan actif en PDF, SVG ou PNG. Les images et mesures de l’exemple sont simulées.
