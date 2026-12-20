# SciDraw 1.4 · Editor de figuras científicas

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <a href="../../docs/i18n/zh-Hant.md">繁體中文</a> · <a href="../../docs/i18n/ja.md">日本語</a> · <a href="../../docs/i18n/ko.md">한국어</a> · <a href="../../docs/i18n/id.md">Bahasa Indonesia</a> · <a href="../../docs/i18n/vi.md">Tiếng Việt</a> · <a href="../../docs/i18n/hi.md">हिन्दी</a><br>
  <a href="../../docs/i18n/es.md">Español</a> · <strong>Português (Brasil)</strong> · <a href="../../docs/i18n/fr.md">Français</a> · <a href="../../docs/i18n/de.md">Deutsch</a> · <a href="../../docs/i18n/it.md">Italiano</a> · <a href="../../docs/i18n/ru.md">Русский</a> · <a href="../../docs/i18n/tr.md">Türkçe</a> · <a href="../../docs/i18n/ar.md">العربية</a>
</p>

[**Baixar para macOS (DMG, 17,31 MB)**](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg) · [Notas da versão](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.4.0) · [SHA-256](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg.sha256) · [Exemplo com quatro pranchetas](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/science.scidraw)

O SciDraw é um editor leve de 23,27 MB desenvolvido em **Rust e Tauri 2**. Desenhe o fluxo de um experimento, edite equações em LaTeX e combine gráficos e fotos em uma figura para publicação. É possível editar e exportar offline, sem uma conta de IA.

**Instalação.** Requer um Mac com Apple Silicon e macOS 13 ou posterior. A interface está em chinês simplificado. Abra o DMG, arraste `SciDraw.app` para Aplicativos e ejete a imagem de disco. Esta versão tem assinatura ad hoc e não passou pela notarização da Apple. O macOS pode bloquear a abertura.

## Use a IA para ajustar uma seleção

No exemplo inicial, selecione a faixa azul e clique no ícone de corrente. Em **外部 Agent**, ative **启用本机桥接** e use **复制配置** para copiar a configuração para um assistente compatível com MCP. Selecione **预览后确认** ao autorizar a conexão. O aplicativo também inclui uma interface de linha de comando (CLI).

> Mantenha as 25 células da faixa selecionada e destaque apenas as 10 últimas. Mostre uma prévia sem mover os títulos nem as setas.

Para incluir ou remover nós, autorize **局部重绘**. [Compare o antes e o depois](../verification/build17/review.png) antes de aprovar cada proposta. Pressione ⌘Z para desfazer o conjunto de alterações. A conexão externa vem desativada. O assistente pode encaminhar ao provedor do modelo os dados que você autorizar, inclusive as tabelas salvas.

## Ferramentas do menu 科研

- **AI 论文识图** permite [selecionar uma área de um PDF ou de uma imagem](../verification/build17/recognition.png). O reconhecimento local identifica textos em chinês e inglês, caixas e conexões. Confira os rótulos e o sentido das setas.
- **数据图表** gera gráficos de linhas, de dispersão e de caixa ou mapas de calor a partir de [CSV](https://github.com/Huan-Xee/SciDraw/blob/v1.4.0/resources/examples/measurements.csv) ou [Excel](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/measurements.xlsx).
- **实验照片与显微图** usa a calibração dos pixels da imagem original para incluir [barra de escala, ampliação de detalhes e setas](../verification/build17/photo.png).

Use ⌘S para salvar todas as pranchetas no projeto editável `.scidraw` e ⇧⌘E para exportar a prancheta ativa em PDF, SVG ou PNG. As imagens e medições de exemplo são simuladas.
