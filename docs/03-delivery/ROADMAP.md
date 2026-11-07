# TÖRÜTGEN — Stage-gated ürün ve teknik yol haritası

**Durum:** Önerilen faz sıralaması, takvim veya kişi-gün taahhüdü değildir. Scope, kapasite ve benchmark verisi olmadan tarih ilan edilmez.

## 1. Temel teslimat stratejisi

Aynı anda renderer, physics, asset store, AI image pipeline ve multi-platform export geliştirmek yerine **ölçülmüş dikey kesitler** teslim edilir. Her fazın sonunda kullanıcı görünür demo, otomatik test, doküman, regresyon raporu ve karara bağlanmış risk listesi aranır. Sadece commit sayısı başarı metriği değildir.

## 2. Fazlar, içerik ve exit gates

### M0 — Product + Architecture Foundation (**henüz kapatılmadı**)

**Amaç:** Doğru ürünü tanımlamak; çalışma ilkelerini, private repo ve izlenebilirliği kurmak.

Deliverables: PRD ve kapsamsal onay; stack ve veri modeli ADR'leri; AI trust boundary; threat model; gereksinim matrisi; backlog/risk; branch/release policy; private repository; CODEOWNERS; basic CI docs checks; benchmark rig kararı.

**Exit:** Repo gerçekten `private`, `main` ve `docs/v0.1.0` tag'i remote'da; kritik ADR'ler onaylandı; her P0 rolünün atanan gerçek sahibi var; P0 gereksinim/tracing eksiksiz; ilk milestone issue'ları yaratıldı. **Bu paketin varlığı M0'ın tamamlandığı anlamına gelmez.**

### M1 — GPU Renderer / Boot Slice

**Amaç:** Bağımsız GPU render ve pencere döngüsü.

Deliverables: Rust project/toolchain; window & events; surface/device; kamera; 3B primitive; transform; depth; GPU fallback ve profiler, resize.

**Exit:** REF-DEV üzerinde beklenen sahne, 20x resize, GPU support error ve profiled frame raporu. Render smoke ve basic crash testleri geçer.

### M2 — Canonical Scene / Command Kernel

**Amaç:** Editör/ajanın güvenebileceği veri ve işlem modeli.

Deliverables: Entity UUID, hierarchy, typed components, scene schema, validation, transaction, undo/redo, serializer, golden corpus, deterministic contract, journal tasarımı.

**Exit:** 100 inject edilmiş bozuk batch kısmi mutasyon bırakmaz; ref/cycle testleri ve save/reopen golden corpus geçer.

### M3 — Studio Editor + Headless Agent Gateway

**Amaç:** İnsan ve AI'nın aynı motor komutlarını güvenilir kullanması.

Deliverables: Viewport, hierarchy, gizmo, inspector, asset placeholder, command palette başlangıcı, headless query/apply, permission+revision, dry-run, semantic diff, audit, offline support.

**Exit:** AI tool dry-run→confirm→apply→undo, stale conflict, default-deny, tool injection, onay iptal senaryoları; GUI ve headless contract parity.

### M4 — Runtime + Interactive Slice

**Amaç:** Editörün sahnesinden ayrı çalışan basit oyun.

Deliverables: Game loop, input, tick ordering, play/stop sandbox world, simple interactive sample.

**Exit:** Input ile etkileşim; FPS varyansında simülasyon testleri; play mode sahneye izinsiz kalıcı yazmaz.

### M5 — Asset Import + Windows Export

**Amaç:** Dış varlıkla oynanabilir Windows paket.

Deliverables: Asset importer, provenance manifest, importer security limits, resource cache, package/export, build manifest, SHA, CI artifact attestation tasarımı, küçük demo.

**Exit:** Windows clean install→demo export→play; secret/license negative canary bloklu; artifact sürümü/commit izi bulunur.

### M6 — Private Alpha, AI Planning / Provider Test

**Amaç:** Gerçek kullanıcılar ve birden fazla provider senaryosunda tutarlı ilk prototip.

Deliverables: Limited natural-language workflow, model adapter, cost/permission UI, snapshot verification, AI-30 benchmark, importer/legal review, profiler ve başlangıç recovery.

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

Paralel çalışma ancak modül sınırları/contract testleri onaylandığında kabul edilir. AI bağdaştırıcısı M6'ya kadar **görev planı** seviyesinde, M3'teki gateway ise tek başına AI modelini çalıştırmak zorunda değildir.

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
