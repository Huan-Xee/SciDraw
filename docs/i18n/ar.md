# محرّر الرسوم العلمية · SciDraw 1.4

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <a href="../../docs/i18n/zh-Hant.md">繁體中文</a> · <a href="../../docs/i18n/ja.md">日本語</a> · <a href="../../docs/i18n/ko.md">한국어</a> · <a href="../../docs/i18n/id.md">Bahasa Indonesia</a> · <a href="../../docs/i18n/vi.md">Tiếng Việt</a> · <a href="../../docs/i18n/hi.md">हिन्दी</a><br>
  <a href="../../docs/i18n/es.md">Español</a> · <a href="../../docs/i18n/pt-BR.md">Português (Brasil)</a> · <a href="../../docs/i18n/fr.md">Français</a> · <a href="../../docs/i18n/de.md">Deutsch</a> · <a href="../../docs/i18n/it.md">Italiano</a> · <a href="../../docs/i18n/ru.md">Русский</a> · <a href="../../docs/i18n/tr.md">Türkçe</a> · <strong>العربية</strong>
</p>

<div dir="rtl">

[**تنزيل إصدار macOS (DMG، 17.31 MB)**](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg) • [ملاحظات الإصدار](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.4.0) • [SHA-256](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg.sha256) • [مشروع تجريبي بأربع لوحات](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/science.scidraw)

يتيح لك SciDraw رسم خطوات التجربة وكتابة المعادلات باستخدام LaTeX وجمع عدة مخططات في شكل واحد للنشر. طُوّر التطبيق باستخدام **Rust وTauri 2** ويبلغ حجمه 23.27 MB. يمكنك تحرير الرسوم وتصديرها دون اتصال بالإنترنت أو حساب لدى خدمة ذكاء اصطناعي.

**التثبيت** يتطلب جهاز Mac بشريحة Apple Silicon يعمل بنظام macOS 13 أو أحدث. واجهة التطبيق بالصينية المبسطة. افتح ملف DMG واسحب `SciDraw.app` إلى مجلد التطبيقات، ثم أخرج صورة القرص. يحمل هذا الإصدار توقيعًا محليًا مؤقتًا ولم يحصل على توثيق Apple، لذلك قد يمنع macOS تشغيله.

## تعديل الجزء المحدد بمساعدة الذكاء الاصطناعي

حدّد الشريط الأزرق في المثال الذي يظهر عند التشغيل، ثم انقر على رمز السلسلة. افتح **外部 Agent** وفعّل الاتصال المحلي عبر **启用本机桥接**. استخدم **复制配置** لنسخ الإعدادات والصقها في مساعد يدعم MCP. اختر **预览后确认** لمعاينة التعديلات قبل اعتمادها. يمكنك أيضًا استخدام واجهة سطر الأوامر (CLI).

> أبقِ الخانات الـ 25 في الشريط المحدد، ولوّن الخانات العشر الأخيرة فقط بلون داكن. اعرض معاينة أولًا مع إبقاء العناوين والأسهم في مواضعها.

لإضافة عُقد أو حذفها، امنح إذن **局部重绘**. [قارن الرسم قبل التعديل وبعده](../verification/build17/review.png) قبل قبول كل اقتراح. يمكنك التراجع عن التعديلات دفعة واحدة بالضغط على `⌘Z`. الاتصال الخارجي معطّل افتراضيًا. قد يرسل المساعد إلى مزوّد النموذج البيانات التي تسمح له بقراءتها، بما فيها الجداول المحفوظة.

## أدوات القائمة 科研

- **التعرّف على المخططات** (AI 论文识图) يتعرّف محليًا على النصوص الصينية والإنجليزية والإطارات وخطوط الربط في [جزء تحدّده من صورة أو ملف PDF](../verification/build17/recognition.png). راجع النص واتجاه الأسهم.
- **رسم البيانات** (数据图表) ينشئ مخططات خطية ومخططات تشتّت ومخططات صندوقية وخرائط حرارية من جداول [CSV](https://github.com/Huan-Xee/SciDraw/blob/v1.4.0/resources/examples/measurements.csv) أو [Excel](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/measurements.xlsx).
- **الصور التجريبية والمجهرية** (实验照片与显微图) يتيح إدخال الطول الفعلي لكل بكسل في الصورة الأصلية لإضافة [شريط مقياس وتفصيل مكبّر وأسهم](../verification/build17/photo.png).

اضغط على `⌘S` لحفظ كل اللوحات في مشروع `.scidraw` قابل للتحرير. استخدم `⇧⌘E` لتصدير اللوحة الحالية بصيغة PDF أو SVG أو PNG. الصور والقياسات في المثال محاكاة لأغراض التدريب.

</div>
