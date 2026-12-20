# SciDraw 1.4 · वैज्ञानिक चित्र बनाने का ऐप

<p align="center">
  <a href="../../README.md">English</a> · <a href="../../README.zh-CN.md">简体中文</a> · <a href="../../docs/i18n/zh-Hant.md">繁體中文</a> · <a href="../../docs/i18n/ja.md">日本語</a> · <a href="../../docs/i18n/ko.md">한국어</a> · <a href="../../docs/i18n/id.md">Bahasa Indonesia</a> · <a href="../../docs/i18n/vi.md">Tiếng Việt</a> · <strong>हिन्दी</strong><br>
  <a href="../../docs/i18n/es.md">Español</a> · <a href="../../docs/i18n/pt-BR.md">Português (Brasil)</a> · <a href="../../docs/i18n/fr.md">Français</a> · <a href="../../docs/i18n/de.md">Deutsch</a> · <a href="../../docs/i18n/it.md">Italiano</a> · <a href="../../docs/i18n/ru.md">Русский</a> · <a href="../../docs/i18n/tr.md">Türkçe</a> · <a href="../../docs/i18n/ar.md">العربية</a>
</p>

[**macOS के लिए डाउनलोड करें (DMG, 17.31 MB)**](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg) · [रिलीज़ की जानकारी](https://github.com/Huan-Xee/SciDraw/releases/tag/v1.4.0) · [SHA-256](https://github.com/Huan-Xee/SciDraw/releases/download/v1.4.0/SciDraw-1.4.0-macOS-arm64.dmg.sha256) · [चार आर्टबोर्ड वाला उदाहरण](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/science.scidraw)

SciDraw **Rust और Tauri 2** से बना 23.27 MB का ऐप है। इसमें आप किसी प्रयोग के चरणों का फ़्लोचार्ट बना सकते हैं, LaTeX में समीकरण लिख सकते हैं और शोध पत्र के लिए कई ग्राफ़ एक ही चित्र में सजा सकते हैं। चित्र बनाने, संपादित करने और निर्यात करने के लिए इंटरनेट या AI खाते की ज़रूरत नहीं है।

**इंस्टॉल करने के लिए** Apple Silicon चिप और macOS 13 या उसके बाद का संस्करण चलाने वाला Mac चाहिए। ऐप के मेनू सरलीकृत चीनी में हैं। DMG खोलें, `SciDraw.app` को Applications फ़ोल्डर में खींचें और फिर डिस्क इमेज को इजेक्ट करें। इस संस्करण पर स्थानीय हस्ताक्षर हैं। Apple ने इसे नोटराइज़ नहीं किया है, इसलिए macOS इसे खोलने से रोक सकता है।

## AI से सिर्फ़ चुने हुए हिस्से में बदलाव करवाएँ

शुरुआती उदाहरण में नीली पट्टी चुनें और चेन के चिह्न पर क्लिक करें। **外部 Agent** में **启用本机桥接** से स्थानीय कनेक्शन चालू करें। **复制配置** से सेटिंग कॉपी करके ऐसे AI सहायक में पेस्ट करें जो MCP का समर्थन करता हो। कनेक्शन की अनुमति देते समय **预览后确认** चुनें। ऐप में कमांड लाइन (CLI) भी उपलब्ध है।

> चुनी हुई पट्टी में सभी 25 खाने रहने दो। सिर्फ़ आखिरी 10 खाने गहरे रंग में दिखाओ। शीर्षक या तीरों की जगह बदले बिना पहले पूर्वावलोकन दिखाओ।

नोड जोड़ने या हटाने के लिए **局部重绘** की अलग अनुमति दें। हर प्रस्ताव को मंज़ूर करने से पहले [दोनों रूपों की तुलना करें](../verification/build17/review.png)। ⌘Z से एक साथ सारे बदलाव वापस ले सकते हैं। बाहरी कनेक्शन शुरू में बंद रहता है। आपका सहायक सहेजी गई तालिकाओं सहित वह डेटा मॉडल प्रदाता को भेज सकता है जिसे पढ़ने की अनुमति आपने दी है।

## 科研 मेनू के उपकरण

- **AI 论文识图** आपके Mac पर ही [PDF या चित्र के चुने हुए भाग](../verification/build17/recognition.png) में चीनी और अंग्रेज़ी पाठ, बॉक्स और जोड़ने वाली रेखाएँ पहचानता है। पाठ और तीरों की दिशा जाँचें।
- **数据图表** से [CSV](https://github.com/Huan-Xee/SciDraw/blob/v1.4.0/resources/examples/measurements.csv) या [Excel](https://raw.githubusercontent.com/Huan-Xee/SciDraw/v1.4.0/resources/examples/measurements.xlsx) तालिका के आधार पर लाइन ग्राफ़, स्कैटर प्लॉट, बॉक्स प्लॉट और हीटमैप बनाएँ।
- **实验照片与显微图** में मूल चित्र के एक पिक्सेल की वास्तविक लंबाई दर्ज करके [स्केल बार, किसी हिस्से का बड़ा दृश्य और तीर](../verification/build17/photo.png) जोड़ें।

⌘S से सभी आर्टबोर्ड एक संपादन योग्य `.scidraw` प्रोजेक्ट में सहेजें। ⇧⌘E से मौजूदा आर्टबोर्ड को PDF, SVG या PNG में निर्यात करें। उदाहरण में इस्तेमाल किए गए चित्र और माप अभ्यास के लिए बनाए गए हैं।
