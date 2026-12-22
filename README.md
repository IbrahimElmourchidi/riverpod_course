# Restaurant Ops · كورس Riverpod

الكود اللي بنبنيه مع بعض في كورس Riverpod 3: أبلكيشن Flutter بيدير مطعم اسمه **Bait El Fool**.
الجرسون بياخد الأوردر، والمطبخ بيجهزه، والمدير بيتابع الصالة، والزبون بيشوف أوردره بيوصل لفين.

## اللي موجود هنا

| الفولدر | فيه إيه |
|---|---|
| [`restaurant_ops_server`](restaurant_ops_server) | السيرفر المحلي: ملف واحد بتشغله على جهازك، من غير ما تسطّب حاجة |
| [`restaurant_ops_server/docs`](restaurant_ops_server/docs) | كل عنوان في السيرفر بياخد إيه وبيرجّع إيه، بأمثلة |
| [`design`](design) | ديزاين الأبلكيشن والبروتوتايب |

كود الأبلكيشن بينزل هنا مع حلقات الكورس.

## شغّل السيرفر

1. نزّل الملف المناسب لجهازك من [صفحة الـ Releases](https://github.com/IbrahimElmourchidi/riverpod_course/releases): فيه نسخة Windows وLinux وmacOS.
2. فك الضغط، وافتح الـ terminal في نفس الفولدر، وشغّل `restaurant_ops_server`.
3. افتح <http://localhost:8080>. لو ظهرت لك صفحة Bait El Fool يبقى كله تمام.

لو Windows أو macOS طلّع تحذير، أو عايز تشغّل الأبلكيشن على موبايل حقيقي، كل الخطوات في
[دليل السيرفر](restaurant_ops_server/README.md).

## افتح الديزاين

1. نزّل [`restaurant_ops.penpot`](https://github.com/IbrahimElmourchidi/riverpod_course/raw/main/design/restaurant_ops.penpot).
2. افتح [Penpot](https://design.penpot.app) بحساب مجاني، ومن قايمة المشروع اختار **Import Penpot files**.
3. الشاشات في صفحة `Design`، والألوان والخطوط والمكوّنات في صفحة `Design System`. عشان تجرّب
   الأبلكيشن كأنه شغال، دوس زرار التشغيل ▷ فوق على اليمين.

## الرخصة

الكود والديزاين برخصة [MIT](LICENSE): استعملهم زي ما تحب. الأيقونات من
[Phosphor](https://phosphoricons.com) برخصة MIT برضه، والخطوط Cairo وJetBrains Mono من Google Fonts.

---

**In English:** this is the code of a Riverpod 3 course that builds a restaurant app in Flutter, step
by step. `restaurant_ops_server` is the local backend: download it from the
[releases page](https://github.com/IbrahimElmourchidi/riverpod_course/releases), run it, and open
<http://localhost:8080>. The [API guide](restaurant_ops_server/docs) explains every address, and
`design/restaurant_ops.penpot` is the app's design: import it into [Penpot](https://design.penpot.app).
The app's code is added here along with the lessons. [MIT license](LICENSE).
