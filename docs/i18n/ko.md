# SciDraw 1.4 · 논문용 그림 편집기

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <a href="../../docs/i18n/zh-Hant.md">繁體中文</a> · <a href="../../docs/i18n/ja.md">日本語</a> · <strong>한국어</strong> · <a href="../../docs/i18n/id.md">Bahasa Indonesia</a> · <a href="../../docs/i18n/vi.md">Tiếng Việt</a> · <a href="../../docs/i18n/hi.md">हिन्दी</a><br>
  <a href="../../docs/i18n/es.md">Español</a> · <a href="../../docs/i18n/pt-BR.md">Português (Brasil)</a> · <a href="../../docs/i18n/fr.md">Français</a> · <a href="../../docs/i18n/de.md">Deutsch</a> · <a href="../../docs/i18n/it.md">Italiano</a> · <a href="../../docs/i18n/ru.md">Русский</a> · <a href="../../docs/i18n/tr.md">Türkçe</a> · <a href="../../docs/i18n/ar.md">العربية</a>
</p>

[**macOS용 다운로드 (DMG, 17.31 MB)**](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg) · [릴리스 안내](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.4.0) · [SHA-256](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg.sha256) · [아트보드 4개가 있는 예제](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/science.scidraw)

SciDraw는 **Rust와 Tauri 2**로 만든 23.27 MB 크기의 가벼운 과학 그림 편집기입니다. 실험 순서도와 모델 구조도를 그리고, LaTeX 수식과 그래프를 한 그림에 배치할 수 있습니다. AI 계정 없이도 오프라인에서 편집하고 내보낼 수 있습니다.

**설치** · Apple Silicon Mac과 macOS 13 이상이 필요합니다. 앱 화면은 중국어 간체로 표시됩니다. DMG를 열어 `SciDraw.app`을 응용 프로그램 폴더로 끌어다 놓은 뒤 디스크 이미지를 추출합니다. 이 빌드는 임시 서명만 되어 있고 Apple 공증을 받지 않아 macOS가 실행을 차단할 수 있습니다.

## 선택한 부분만 AI로 수정하기

처음 열리는 예제에서 파란색 띠를 선택하고 사슬 아이콘을 눌러 **外部 Agent**를 엽니다. **启用本机桥接**로 연결을 켜고 **复制配置**로 설정을 복사해 MCP 지원 도구에 붙여 넣습니다. 연결 요청에서 **预览后确认**을 선택한 뒤 아래와 같이 요청해 보세요. 포함된 CLI로도 작업할 수 있습니다.

> 선택한 띠의 전체 25칸은 그대로 두고 끝에서 10칸만 진하게 표시해 줘. 제목과 연결선은 움직이지 말고 먼저 미리보기를 보여 줘.

**局部重绘** 권한을 주면 노드를 추가하거나 삭제할 수 있습니다. 매번 [변경 전후를 비교](../verification/build17/review.png)한 다음 승인하고, ⌘Z로 한 번에 되돌릴 수 있습니다. 외부 연결은 기본적으로 꺼져 있습니다. 연결한 AI 도구가 읽기 권한을 받은 데이터와 표를 모델 제공업체에 전송할 수 있습니다.

## 科研 메뉴에서 시작하기

- **AI 论文识图** · [PDF 또는 이미지의 영역을 선택](../verification/build17/recognition.png)하면 기기에서 중국어와 영어 문구, 상자, 연결선을 인식합니다. 글자와 화살표 방향을 확인하세요.
- **数据图表** · [CSV](https://github.com/Huan-Xee/SciDraw/blob/v1.4.0/resources/examples/measurements.csv)나 [Excel](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/measurements.xlsx) 표로 꺾은선 그래프, 산점도, 상자 그림, 히트맵을 만듭니다.
- **实验照片与显微图** · 원본 이미지의 픽셀당 실제 길이를 입력해 [축척 막대, 부분 확대도, 화살표](../verification/build17/photo.png)를 추가합니다.

⌘S로 모든 아트보드를 편집 가능한 `.scidraw` 파일에 저장합니다. ⇧⌘E로 현재 아트보드를 PDF, SVG 또는 PNG로 내보냅니다. 예제 이미지와 측정값은 연습용으로 만든 모의 데이터입니다.
