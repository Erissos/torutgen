# TÖRÜTGEN Studio — Editör UX spesifikasyonu

**TRG-UX-001 / Tasarım geçmişi ve uygulama referansı**. 0.5 UX uygulaması ve açık kalan kabul için [UX_RUN_REPORT](../02-engineering/UX_RUN_REPORT.md) esastır. Aşağıdaki özgün öneri, uygulanmış her ekranın kanıtı değildir. Bu belgedeki panel ve ekranlar üretilmiş bir arayüzün ekran görüntüsü değildir; uygulanacak UX sözleşmesidir.

**Profesyonel D1 hedefi:** Studio panel düzeni, viewport/hierarchy/inspector, gizmo/çoklu seçim, asset browser temeli, command palette, output/profiler ve oturum/kayıt durumu aynı çalışabilir kabukta sunulur. Bağlı dış ajanlar ve görevleri görünürdür. Boş placeholder paneller veya işlevsiz Play/Export düğmeleri özellik teslimi sayılmaz; yetenekler gerçek backend ve araç registry'siyle eşlenir. [Ürün teslimatları](../01-product/PROFESSIONAL_PRODUCT_TARGET.md).

## 1. Ürün tasarım ilkeleri

- **Profesyonel ama okunabilir:** Kullanıcı motor iç durumuyla boğulmaz; risk, işlem ve hatalar ayrı düzeylerde gösterilir.
- **Sahne tek gerçek kaynak:** AI chat ‘başardım’ dese bile sonucu Scene Graph ve Diff Inspector gösterir.
- **Geri alınabilirlik görünür:** Değişiklik etkisi, undo ve revision net görünür.
- **Öğrenilebilirlik:** İlk kurulum kolay; ileri kullanıcılar komut paleti/kısayol kullanır.
- **AI istekleri anlaşılır:** Plan, inceleme, çalışıyor, doğrulandı, hata/geri al aşamaları ayrıdır.
- **Güvenlik görünür:** Dış sağlayıcı, maliyet, veri gönderimi ve silme açık karardır.

## 2. Ana arayüz bölgeleri

| Bölge | İşlev | Etkileşim / panel kuralları |
|---|---|---|
| Top bar | Proje, sahne, save state, play, sürüm | Her zaman görünür kritik durum |
| Scene viewport | 3B dünya, selection/gizmo, kamera | DPI-aware, klavye/mouse; render output |
| Scene hierarchy | UUID stabil ağaç ve filtre | İsim değişse seçili ID sabit |
| Inspector | Tipli component özellikleri | Hatalı veri inline red; commit/undo |
| Asset browser | Kaynak, hash, lisans, import status | Unknown license uyarı |
| AI workspace | Intent, tool plan, dry-run, cost, execute | Chat log **ayrı** canonical diff |
| Diff inspector | Eklenen/değişen/silinen entity | Side-by-side change review |
| Output & diagnostics | Uyarılar, hata kodu, audit, profiler | Kopyalanabilir problem ID, secret redaction |
| Status bar | Revision, GPU adapter, task progress, connection | Offline/online ve mutation durumu |

## 3. IA — Information Architecture (öneri)

- **File:** New Project, Open, Save, Save As, Recent, Migrate Preview, Export.
- **Edit:** Undo/Redo, Duplicate, Delete, Preferences, History.
- **Scene:** Create Entity, Create Camera/Light, Transform, Group, Prefab (later).
- **Run:** Play, Pause, Step, Stop, Runtime logs.
- **Assets:** Import, Inspect, Rebuild Cache, License Report.
- **AI:** Connect Provider, Task Plan, Dry-run, Review, Tool Permissions, Cost & Data Controls.
- **Tools:** Profiler, Console, Command Palette, CI/Headless Docs.
- **Help:** Quickstart, API & SDK, Report Bug, Version & Diagnostics.

## 4. AI task states: UI contract

| State | Görünür kullanıcı metni | Yapılabilen |
|---|---|---|
| `DRAFT` | ‘İsteğin hazırlanıyor’ | İptal/düzenle |
| `PLAN_READY` | ‘Plan hazır; henüz değişiklik yapılmadı’ | İncele, scope/budget |
| `DRY_RUN_READY` | ‘X nesne eklenecek, Y nesne değişecek’ | Diff incele/onayla/reddet |
| `NEEDS_APPROVAL` | ‘Dış servis / silme / ücretli işlem için onayın gerekli’ | Reddet/onayla |
| `RUNNING` | ‘N/M adım; proje revision rK’ | İptal, progress, riskli işlem durdur |
| `VERIFIED` | ‘Motor doğruladı, değişiklikler kaydedildi’ | Undo, snapshot, commit |
| `FAILED` | ‘İşlem uygulanmadı / rollback edildi’ | Hata ve neden, retry plan |
| `CONFLICT` | ‘Bu nesne senin son düzenlemenle değişti’ | Diff, refresh, yeniden onay |
| `CANCELLED` | ‘Görev iptal edildi; kalıcı değişiklik durumu: …’ | Audit, undo/restore |

**İlk ekran deneyiminde** AI chat bir slogan alanı değil, profesyonel görev yönetimi kontrolüdür.

## 5. Destructive operations UX

Silme için dialog: etkilenen `N` entity/asset, bağlı referans sayısı, tekil IDs, geri dönüş yolu, kullanıcı onayı. Ücretli provider için veri kategorisi ve maliyet tavanı. Dış paylaşım için hedef servis/kitle görünür. ‘Her zaman izin ver’ düğmesi tüm yetkileri devre dışı bırakmamalı; süreli ve scoped izin ayrı tasarım gerektirir.

## 6. AI provider ayarları

Birincil akış, kullanıcının tercih ettiği dış AI istemcisinin motor araçlarına bağlanmasıdır. Studio bağlı oturumları, aktif projeyi, araç/görev ilerlemesini, değişiklikleri ve son hatayı gösterir. Motor içine model/credential eklemek zorunlu değildir; isteğe bağlı gömülü provider adapter'ı ayrıca tasarlanır ve OS key store/izin/bütçe kuralları uygulanır. Bağlantı kesilse bile Studio ve proje açık kalır. AI workspace yalnız bir chatbot paneline indirgenmez.

## 7. Kısayollar / erişilebilirlik

- `Ctrl+S`: Save; `Ctrl+Z/Y`: Undo/Redo; `Delete`: Eşik/izin politikasıyla delete; kısayollar OS'ye göre çevrilir.
- `F`: Selection focus (öneri), `G/R/S`: Move/Rotate/Scale (öneri) — çakışma UX testinden sonra kesinleştirilecek.
- Inspector klavyeyle seçilebilir; viewport gizmo için alternatif sayısal giriş.
- Renk tek başına risk/severity anlamı taşımaz. Reduced motion ve high contrast seçeneği.
- AI izin diyalogunda açıklama ekran okuyucularca erişilebilir.

## 8. Görsel dil önerisi (marka kimliğinin yerine geçmez)

TÖRÜTGEN'in logo, tipografi ve renk kimliği **henüz kararlaştırılmadı**. UI için nötr koyu/açık tema, üç seviyeli görsel hiyerarşi, tutarlı ikonlar, tipli paneller, düzenli spacing; marka çalışması ayrı bir design token ve QA süreciyle ele alınır. Görünür durum renkleri erişilebilir kontrast sınırlarına uyar. Bu doküman hayali bir ‘onaylı’ kimlik iddia etmez.

## 9. Başlıca wireframe taslakları (metinsel)

**Desktop Studio:** Üst araç çubuğu / Sol Hierarchy + Assets / Orta viewport / Sağ Inspector + AI Tasks / Alt console + profiler. AI planı gerektiğinde sağ tarafta geniş diff paneli açar; viewport tümden gizlenmez.

**Approval drawer:** Başlık ‘Bu değişiklikler henüz uygulanmadı’ → ikonlu risk seviyesi → N created/M changed/K deleted → Diff → data transfer/provider/cost (varsa) → güvenli eylem: ‘Önizlemeyi iptal et’ ve birincil ‘X değişikliği uygula’.

**Conflict dialog:** ‘Aynı sahne son incelemeden beri güncellendi’ → rOLD vs rNEW → ilgili IDs → yenile ve yeniden dry-run.

## 10. UX test kabulü

- UJ-01 temel görev testlerinde 5 katılımcıdan nitel kanıt ve süre.
- UJ-02 için kullanıcı plan ile uygulanmış sonucu ayırt edebilmeli.
- UJ-03 için conflict durumunda kullanıcı ne olacağını açıklayabilmeli.
- Offline mod için AI paneli yanlış bağlantı beklentisi yaratmamalı.
- Accessibility keyboard-only yolculuğu kritik ekranlarda tamamlanmalı.
