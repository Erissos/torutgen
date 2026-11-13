# TÖRÜTGEN — Stage-gated ürün ve teknik yol haritası

**Durum:** Önerilen faz sıralaması, takvim veya kişi-gün taahhüdü değildir. Scope, kapasite ve benchmark verisi olmadan tarih ilan edilmez.

## 1. Temel teslimat stratejisi

Aynı anda renderer, physics, asset store, AI image pipeline ve multi-platform export geliştirmek yerine **ölçülmüş dikey kesitler** teslim edilir. Her fazın sonunda kullanıcı görünür demo, otomatik test, doküman, regresyon raporu ve karara bağlanmış risk listesi aranır. Sadece commit sayısı başarı metriği değildir.

**Profesyonel ürün çerçevesi:** Teknik M0–M8 işleri toplam ürün kapsamını daraltmaz. Kullanıcıya teslimatlar [profesyonel ürün planındaki](../01-product/PROFESSIONAL_PRODUCT_TARGET.md) D1 Studio+AI çalışma zemini, D2 oyun geliştirme çekirdeği, D3 üretim alpha'sı ve D4 beta/1.0 bütünleriyle gösterilir. D1 uygulaması Studio ile başladı; 0.4 oynanabilir içerik/behavior/collision/export dilimi [güncel çalışma raporunda](../02-engineering/PLAYABLE_RUN_REPORT.md) kayıtlıdır; yalnız bir bağlantı veya boş panel bu teslimatı tamamlamaz. Değişen öncelikler [ADR-0016](../05-governance/ADR-0016_PROFESSIONAL_PRODUCT_SCOPE.md) ile izlenir.

## 08.11.2026 kullanıcı geri bildirimine göre M2/M3 ve D1 önceliği

İlk dilim 0.6: hiyerarşi/ebeveyn ve sürükle-bırak, kamera işlem bütünlüğü, kare zamanlaması ve sunum ayarları, tutarlı tema. 0.6.0-dev.2 bu zemine gerçek fizik hiyerarşisi/bileşik collider ve Rhai dünya alanlarını ekler; ADR-0021 kabulüyle doğrulanır. 0.6.0-dev.3, ADR-0022 ile on türü tek Inspector akışına ve model sınırından fizik kurulumuna bağlar; korunmuş taslak, çoklu seçim ve native görünürlük denetimi kapsamdadır. 0.6.0-dev.4 ADR-0023 ile ayrı Sahne/Oyun, Play sırasında kaynak dışı kamera incelemesi ve Stop sonrası seçim geri dönüşünü uygular. Sonraki bağımlı işler ve kabul ölçütleri [resmi motor karşılaştırmasında](../02-engineering/EDITOR_COMPARISON.md) sıralıdır. Bu dilim D1/M2/M3'ü bütünüyle kapatmaz; insan atanmaz.

## 2. Fazlar, içerik ve exit gates

### M0 — Product + Architecture Foundation (**henüz kapatılmadı**)

**Amaç:** Doğru ürünü tanımlamak; çalışma ilkelerini, private repo ve izlenebilirliği kurmak.

Deliverables: PRD ve kapsamsal onay; stack ve veri modeli ADR'leri; AI trust boundary; threat model; gereksinim matrisi; backlog/risk; branch/release policy; private repository; CODEOWNERS; basic CI docs checks; benchmark rig kararı.

**Exit:** Repo gerçekten `private`, `main` ve `docs/v0.1.0` tag'i remote'da; kritik ADR'ler onaylandı; her P0 rolünün atanan gerçek sahibi var; P0 gereksinim/tracing eksiksiz; ilk milestone issue'ları yaratıldı. **Bu paketin varlığı M0'ın tamamlandığı anlamına gelmez.**

M0 yalnız ürün/mimari tasarımı ve test planını kabul eder. Çalışan PoC renderer M1'in, Core transaction testleri M2'nin çıkış kanıtıdır. İlk motor uygulama commit'i M0 sonrasındadır; belge doğrulayıcısı ve regresyon testleri M0 hazırlığında geliştirilebilir. Rol alanları bu düzeltmede taslak kalır; gerçek atama yapılmadan M0 kapatılmaz.

**08.11.2026 istisnası:** Kullanıcı doğrudan Rust kurulumu ve ilk çalışan GPU motorunu istemiştir; [ADR-0015](../05-governance/ADR-0015_AI_FIRST_BOOTSTRAP.md) M1 bootstrap başlangıcını yetkilendirir. M0 formal olarak açık kalır, kimse atanmaz ve bununla tam release onayı verilmez.

### M1 — GPU Renderer / Boot Slice

**Amaç:** Bağımsız GPU render ve pencere döngüsü.

Deliverables: Rust project/toolchain; window & events; surface/device; kamera; 3B primitive; transform; depth; GPU fallback ve profiler, resize.

**Exit:** REF-DEV üzerinde beklenen sahne, 20x resize, GPU support error ve profiled frame raporu. Render smoke ve basic crash testleri geçer.

### M2 — Canonical Scene / Command Kernel

**Amaç:** Editör/ajanın güvenebileceği veri ve işlem modeli.

Deliverables: Entity UUID, hierarchy, typed components, scene schema, validation, transaction, undo/redo, serializer, golden corpus, deterministic contract, journal ve kayıt kurtarma temeli.

**Exit:** 100 inject edilmiş bozuk batch kısmi mutasyon bırakmaz; ref/cycle, interrupted-save recovery ve save/reopen golden corpus geçer.

### M3 — Studio Editor + Headless Agent Gateway

**Amaç:** İnsan ve AI'nın aynı motor komutlarını güvenilir kullanması.

Deliverables: Yerleştirilebilir Studio panelleri, viewport, hierarchy, gizmo, inspector, asset browser temeli, command palette, çoklu seçim, autosave/recovery; headless ve canlı MCP query/apply, permission+revision, dry-run, semantic diff, audit, offline support. Dış ajan ayrı bağlantı süreciyle açık projeye bağlanır; yeniden bağlantı Studio'yu ve scene state'i sıfırlamaz. İnsan/AI araç yüzeyi birlikte doğrulanır.

**Exit:** D1 profesyonel Studio demo akışı; iki dış istemci ve yeniden bağlantı; dry-run→apply→undo, stale conflict, tool injection, gerekli risk sınıflarında onay/iptal; UI mutasyonları ve araç keşfinin eşliği. Normal yetkilendirilmiş proje işlemlerinde sürekli confirm diyaloğu açılmaz.

### M4 — Runtime + Interactive Slice

**Amaç:** Editörün sahnesinden ayrı çalışan basit oyun.

Deliverables: Game loop, input mapping, tick ordering, play/stop izole world, oyun davranışı API'si ve seçilecek script izolasyonu, interactive sample. Script teknolojisi seçimi ilgili ADR/spike ile bu uygulamadan önce kesinleştirilir.

**Exit:** Input ile etkileşim; FPS varyansında simülasyon testleri; play mode sahneye izinsiz kalıcı yazmaz.

### M5 — Asset Import + Windows Export

**Amaç:** Dış varlıkla oynanabilir Windows paket.

Deliverables: Model/texture/ses importer, provenance, importer limitleri, PBR/temel gölge/ton eşleme, shader/resource cache; fizik/ses entegrasyonu, Windows package/export ve build manifest. Asset, behavior, Play/test ve build araçları dış AI yüzeyinden erişilir.

**Exit:** D2 örnek oyunda imported assets, kontrol edilebilir karakter, çarpışma/ses ve oyun kuralı; AI üzerinden davranış düzenle→Play/test→log incele→hata düzelt→Windows build; editör kapalıyken oynanabilen artifact. Secret/license canary bloklu, artifact sürümü/kaynak izi bulunur. Gerçek clean-install koşulu ayrıca test edilir.

### M6 — Production Alpha / AI Development Evaluation

**Amaç:** Gerçek kullanıcılar ve birden fazla provider senaryosunda tutarlı ilk prototip.

Deliverables: D3 üretim alpha akışı, skeletal animation/state geçişleri, gerçek dış AI istemcileriyle doğal dil görevleri ve AI-30 benchmark; importer/recovery/profiler ve kullanıcı pilotu. İsteğe bağlı model adapter/billing özelliği temel harici araç bağlantısını zorunlu olarak değiştirmez.

**Exit:** 30 senaryo test raporu, görev isabeti ve yanlış mutasyon verileri, 5 kullanıcı onboarding, güvenlik gate signoff, maliyet sınırı, desteklenen donanım listesi.

### M7 — Beta Hardening / SDK / Cross-platform

**Amaç:** Kararlı dokümantasyon, platform uyumu ve kontrollü genişleme.

Deliverables: Stable plugin SDK candidate, script sandbox proof, project migration, Linux/macOS feasibility, core accessibility, crash recovery, visual regression, dependency/SBOM, deprecation docs.

**Exit:** RC smoke platform matrix; migration geri kazanım; SDK compatibility; kritik/yüksek issue triage. Yalnızca destek kanıtlı platformlar pazarlama metninde yer alır.

### M8 — 1.0 Readiness / General Availability Decision

**Amaç:** Ticari/gerçek kullanıcı sorumluluklarını alabilecek ürün kararı.

Deliverables: Stable public API contract, license/support policy, release operations, terms/privacy as applicable, docs/tutorial, performance guarantee scope, incident process, monetization model.

**Exit:** Ürün sahibi + tech lead + security/release onayı; S0/S1=0; compatibility guarantees written; açık riskler kabul edildi; 1.0 release candidate signoff.

## 3. Bağımlılık grafı

```mermaid
flowchart LR
  M0[M0: Foundations] --> M1[M1: Renderer]
  M0 --> M2[M2: Scene / Commands]
  M1 --> M3[M3: Editor / Agent]
  M2 --> M3
  M3 --> M4[M4: Runtime]
  M3 --> M5[M5: Import / Export]
  M4 --> M5
  M5 --> M6[M6: Private Alpha]
  M6 --> M7[M7: Beta]
  M7 --> M8[M8: 1.0]
```

Paralel çalışma ancak modül sınırları/contract testleri netleştiğinde planlanır. Dış AI bağlantısı M3'ün birincil teslimatıdır; M6'ya ertelenmez. Gateway içinde özel bir model çalıştırmak gerekmez. Runtime/asset/build yeteneği geldikçe aynı teslimatta ajan aracı ve kanıtı eklenir; M6 bu akışların üretim alpha değerlendirmesidir.

## 4. Kritik yol ve öncelik

En kritik mimari yol: `scene IDs & schema` → `validated command bus` → `GUI=headless parity` → `AI scope/approval` → `runtime isolation` → `asset export provenance`. GPU renderer paralel geliştirilir; ancak editör vertical slice için gereklidir.

## 5. Resourcing (karar bekliyor)

| Rol | İlk kritik dönem | Gereklilik | Plan |
|---|---|---|---|
| Product / Technical Director | M0+ | Roadmap, scope, release decisions | Atanacak |
| Rust Core/Runtime Engineer | M1–M5 | Scene/transaction/scheduler | Atanacak |
| Graphics Engineer | M1–M7 | wgpu/graphics/bench | Atanacak |
| Editor UX/Frontend Engineer | M2–M6 | Native UX, gizmo/inspector | Atanacak |
| AI Tooling / Security Engineer | M2–M7 | Tool contracts, permission, provider | Atanacak |
| QA / Release Engineer | M0+ | Test matrix, CI, regression | Atanacak |
| Security/Legal advisers | Milestone gates | Risk, IP, privacy & license | Gerektiğinde |

Tek kişiyle başlanması mümkündür fakat teslim takvimi/özellik kapsamı buna göre azaltılır; burada kapasite tahmini yapılmamıştır.

## 6. Kapsam yönetimi

M0/M1–M3 kapsamını ‘büyük strateji oyunu’, multiplayer, bulut proje marketi veya 3D üretim servisleriyle genişletmek **otomatik değildir**. Yeni işler `RFC → user value → risk/ROI → PRD/ADR → milestone` kontrolünden geçer.
