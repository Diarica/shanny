# شاني — تصحيح أخطاء GPU بنظام شانون-نايكويست

**لا إله إلا الله محمد رسول الله**

**إضافة RenderDoc لتصحيح أخطاء الرسوميات بقيادة نماذج اللغة الكبيرة.**

التقاط إطارات GPU تلقائيًا → ملخص منظم → تحليل وكيل ذكي حسب الطلب → حلقة تغذية راجعة لتصحيح الأخطاء تلقائيًا.

## بداية سريعة

```powershell
# بناء بضغطة واحدة
build.bat

# تحليل إطار
shanny-cli info capture.rdc
shanny-cli timeline capture.rdc
shanny-cli events capture.rdc --filter draw -n 10
shanny-cli read capture.rdc pipeline@2042
shanny-cli diff golden.rdc suspect.rdc
```

## أوامر CLI

| الأمر | الوظيفة |
|---|---|
| `shanny info <rdc>` | واصف الالتقاط الكامل + الجدول الزمني |
| `shanny resources <rdc>` | سرد الموارد فقط (الأنسجة + المخازن المؤقتة) |
| `shanny events <rdc> [--filter] [--max]` | سرد الأحداث مُصفاة حسب النوع |
| `shanny timeline <rdc>` | نظرة عامة على هيكل الإطار (تجميع الممرات + عدد الرسومات) |
| `shanny read <rdc> <selector>` | قراءة بيانات محددة بواسطة المحدد |
| `shanny diff <golden> <suspect>` | مقارنة متعددة الأبعاد بين إطارين |
| `shanny capture <exe> [args]` | التقاط تلقائي (يتطلب RenderDoc) |

### محددات القراءة

| المحدد | مثال | المُرجَع |
|---|---|---|
| `pipeline@<eid>` | `pipeline@2042` | حالة خط الأنابيب + روابط التظليل + فك التجميع |
| `shader@<eid>.<stage>` | `shader@2042.vs` | فك تجميع التظليل + الانعكاس |
| `texture@<rid>[:mip:layer]` | `texture@RID:0:0` | تصدير بصيغة BMP |
| `buffer@<rid>[:offset:size]` | `buffer@RID:0:1024` | بيانات بصيغة Base64 |
| `mesh@<eid>` | `mesh@2042` | مواضع الرؤوس + المؤشرات |
| `pixel@<eid>:x<X>:y<Y>` | `pixel@2042:x500:y300` | تاريخ تعديل البكسل |

### فلتر الأحداث

```bash
shanny events capture.rdc                  # جميع الأحداث
shanny events capture.rdc --filter draw    # الرسومات + الإرسالات
shanny events capture.rdc --filter drawonly  # الرسومات المفهرسة وغير المفهرسة فقط
shanny events capture.rdc --filter dispatch  # إرسالات الحوسبة/الشبكية فقط
shanny events capture.rdc --filter marker    # علامات الدفع/السحب/التعيين
shanny events capture.rdc --filter pass      # بداية/نهاية الممر
shanny events capture.rdc --max 5            # تحديد الخمسة الأولى فقط
```

## خادم MCP (لوكلاء نماذج اللغة الكبيرة)

`shanny-mcp.exe` يوفّر 7 أدوات MCP تتواصل عبر stdio JSON-RPC:

| الأداة | الغرض |
|---|---|
| `capture_session(exe, args?, frames?)` | التقاط تلقائي + إرجاع واصف .rdc |
| `read_capture(rdc_path)` | واصف الالتقاط الكامل |
| `read_resource(rdc_path, selector)` | قراءة بواسطة المحدد |
| `diff_captures(golden, suspect)` | مقارنة إطارين |
| `get_resources(rdc_path)` | قائمة الموارد فقط |
| `get_events(rdc_path, filter?, max?)` | الأحداث المُصفاة |
| `get_timeline(rdc_path)` | نظرة عامة على هيكل الإطار |

### دمج الوكيل

**Cursor:** المشروع يتضمن بالفعل `.cursor/mcp.json` — جاهز للاستخدام فورًا.

**التكوين اليدوي:**

```json
{
  "mcpServers": {
    "shanny": {
      "command": "path/to/shanny-mcp.exe",
      "args": []
    }
  }
}
```

## البناء

```powershell
# بناء كل شيء بضغطة واحدة
build.bat

# أو خطوة بخطوة:
cargo build --release                              # Rust CLI + MCP
cd helper && cmake -B build && cmake --build build  # C++ helper
copy helper\build\Release\shanny-helper.exe target\release\
```

### الاعتماديات

- **Rust** 1.80+
- **RenderDoc** v1.45+ (يحتاج helper.exe إلى renderdoc.dll في وقت التشغيل)
- **CMake** 3.20+ + **Visual Studio 2022** (لتجميع C++ helper فقط)

## البنية

```
الوكيل (عميل MCP)
    │ stdin/stdout JSON-RPC
    ▼
shanny-mcp.exe
    │ يستدعي shanny-rdc
    ▼
shanny-cli.exe                    shanny-helper.exe
    │ تشغيل + أنبوب JSON                │ ربط renderdoc.dll
    ▼                                  ▼
shanny-core (أنواع)              واجهة برمجة تطبيقات RenderDoc لإعادة التشغيل
                                      │
                                      ▼
                                 ملفات الالتقاط .rdc
```

## تدفق البيانات

```
الوكيل: capture_session("game.exe", frames=5)
  → تشغيل shanny + التقاط تلقائي → 5 × .rdc
  → الوكيل يتصفح الواصفات، يكتشف استدعاء رسم مشبوه
  → read_resource("pipeline@2042") → حالة خط الأنابيب
  → read_resource("shader@2042.ps") → فك تجميع التظليل
  → diff_captures("golden.rdc", "suspect.rdc") → الاختلافات
  → تعديل الكود → إعادة الالتقاط → حتى يتم الإصلاح
```

## الترخيص

MIT