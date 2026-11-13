# TÖRÜTGEN — Sistem mimarisi (önerilen, onay bekleyen)

| Alan | Değer |
|---|---|
| Belge | TRG-ARCH-001 |
| Statü | Design proposal / ADR onayı bekliyor |
| Referans | PRD §§ 3, 7, 9, 11–13; ilgili ID'ler `PRD-ENG-*`, `PRD-SCN-*`, `PRD-AI-*`, `PRD-REN-*` |

**Gerçek uygulama kapsamı:** 0.4.0-dev.2; `torutgen-core` (schema 4/reflection/transaction), `torutgen-assets` (project-scoped import/immutable kaynak), `torutgen-runtime` (60 Hz Rhai/Rapier), `torutgen-render` (instanced PBR/gölge), `torutgen-audio` (host WAV önizleme), `torutgen-studio` ve `torutgen-player` workspace'idir. UI ve MCP aynı komut çekirdeğini paylaşır; model payload'ları Arc kaynak kütüphanesindedir. Runtime her tick'te dünyayı klonlamaz. Grafik sabit model buffer'ları ve değişen instance buffer'larını kullanır. Yeni içerik/script/fizik/export kararı [ADR-0019](../05-governance/ADR-0019_PLAYABLE_PRODUCTION_SLICE.md), sözleşme [PLAYABLE_SDK](PLAYABLE_SDK.md), kanıt [PLAYABLE_RUN_REPORT](PLAYABLE_RUN_REPORT.md) içindedir. Aşağıdaki tam modül mimarisi hedef tasarımdır; tamamı uygulanmış değildir. Formal M0/D1/D2 kapanışı ilan edilmez.

## 1. Kapsam ve mimari sınır

**Bağımsız oyun motoru** demek Windows pencere sistemi, grafik sürücüsü, ses codec veya matematik fonksiyonunu yeniden yazmak **demek değildir**. Motorun ana mimari sorumlulukları — sahne, runtime, render pipeline/scene representation, editör, AI command gateway, build/export, proje formatları — TÖRÜTGEN'e ait olur. Rust dili ve düşük seviyeli, lisans uyumlu kütüphaneler kullanılabilir.

Önerilen teknolojiler: Rust; GPU soyutlama için `wgpu`; pencere/olay için `winit`; matematik için seçilecek düşük düzey math crate; serialization için Serde sınıfında şema-doğrulamalı sistem. **Uygulanan dilimin gerçek sürümleri Cargo.lock içindedir; kalan subsystem seçimleri taslaktır.** Bu dilimde glTF 1.4.1, image 0.25.10, Rhai 1.27.0, Rapier 0.36.1 ve egui 0.37.0 uygulanmıştır; kilitli tam graph Cargo.lock içindedir. Bevy/Godot/Unity/Unreal motor çekirdeği bağımlılığı mimari hedefle çelişir.

## 2. C4 benzeri konteks

```mermaid
flowchart LR
  H[İnsan geliştirici] --> S[TÖRÜTGEN Studio]
  A[AI ajanı / sağlayıcı] --> G[AI Gateway]
  G --> C[Canonical Command Service]
  S --> C
  C --> W[Scene / World State]
  W --> R[Renderer]
  W --> T[Runtime]
  P[Asset importer] --> C
  W --> E[Build / Export]
  X[Project files] <--> C
```

**Sistem güven sınırı:** Harici ajan, harici model ve asset dosyaları güvenilmeyen girdidir; `Command Service` ve `Policy Engine` kontrolü atlatılamaz.

## 3. Logical container / module yapısı

| Modül (önerilen klasör) | Sorumluluk | Dışarı verilen API | Asla yapmamalı |
|---|---|---|---|
| `core-scene` | Entity IDs, component registry, hierarchy, state, schema | Scene query + validated mutation result | GPU veya LLM çağrısı |
| `command-kernel` | Transactions, optimistic revision, redo/undo, diff, idempotency | Validate/dry-run/apply/undo | Rastgele proje dosyasına bypass yazmak |
| `project-io` | Manifest, serializer, migration, journal | Load/save/upgrade preview | Sürüm belirsiz dosyayı sessiz dönüştürmek |
| `render` | GPU device/surface, render graph, shader/resource cache, camera | Frame/viewport output + profiler counters | Sahne hakikatini sahiplenmek |
| `runtime` | Tick, input, game state, play/stop, system scheduling | Start/step/stop | Editör world'ünü izinsiz kalıcı değiştirmek |
| `editor-studio` | Docking UI, scene view, inspector, AI plan UX | Sadece `command-kernel` istemcisi | Dosyaya doğrudan sahne yamamak |
| `agent-gateway` | Model-independent tool registry, RBAC, approval, budgets, MCP adapter | Tool calls/results/events | Dış model prompt'unu yönetici komutu saymak |
| `asset-pipeline` | Import/canonical asset/derived cache/provenance | Typed asset transaction | Lisans belirsiz veriyi release'e geçirmek |
| `build-export` | Artifact pipeline, platform packaging, manifest/provenance | Platform build report | Secrets ve editor audit loglarını paketlemek |
| `observability` | Test event/tracing/telemetry opt-in | Sanitized diagnostics | Veriyi rıza olmadan buluta göndermek |
| `sdk-extension` | Contract versioning, plugin capabilities, sandbox | Controlled extension APIs | Native plugin'i güvenli saymak |

## 4. Kritik veri akışı: tek yazıcı, çok istemci

1. UI/agent/CLI bir `CommandEnvelope` üretir: `project`, `scene`, `base_revision`, `actor`, `role/scope`, `operation`, `idempotency_key`.
2. Gateway aracın şemasını, sınırları ve izinlerini doğrular; kullanıcı plan/öngörülen etkiyi görür.
3. `Command Kernel` referans ve invariantları doğrular; mutasyon **yalnızca kanonik** sahne modeline gider.
4. Gerekli onaylar, revision karşılaştırması ve kilit kontrolü yapılır; hata hâlinde hiç değişiklik uygulanmaz.
5. Commit, monotonic scene revision ve audit olayını üretir. Renderer/inspector değişimi okuyarak güncellenir.
6. Undo komutu ters operasyon veya snapshot restore üzerinden aynı kontrollere tabi tutulur.

**Karar gerektiren konu:** Tek process içinde transaction serializasyonu ile multi-writer IPC concurrency tutarlılığı; M3'te en az tek yazıcı sıra garantisi verilmelidir.

## 5. Sorumluluk izolasyonu ve fault containment

- GPU device kaybı, renderer yeniden kurmayı gerektirir; kanonik scene verisi kaybolmamalıdır.
- Asset importer veya script modülleri dıştan gelen veriyle çökebilir; güvenilmeyen işler mümkün olduğunca izole worker process'te gerçekleştirilir.
- AI agent gateway bağımsız kapatılabilir; editörün temel düzenleme kabiliyeti sürer.
- Native DLL/plugin yüklemek **process içi yetki izolasyonu değildir**. Güvenli uzantılar için sandboxed process veya değerlendirilmiş WASM benzeri izolasyon gerekir.
- Crash recovery kaydı özel journaling/recovery alanına yazılır; ilk önce veri bütünlüğü, sonra geri kazanım UI.

## 6. Renderer tasarımı (aşamalı)

- **M1:** Window/surface; device; swapchain; kamera; transform; cube/mesh; depth; resize; event loop; frame profiler.
- **M5:** PBR material, temel yönlü gölge ve ton eşleme; instancing/culling, shader/resource cache ve imported mesh/texture. D2 örnek oyunun görsel temelidir.
- **M7:** Render graph ve genişletilmiş material/lighting profilleri, taşınabilir shader ve kapsamlı regresyon testleri. Temel PBR ilk kez M7'de başlamaz.
- **Daha sonra:** Streaming LOD, terrain, editor gizmo optimizasyonu, advanced lighting.

İç ağlar ve hedef platform API'leri, wgpu backend desteği ve GPU adapter kabiliyetiyle müzakere edilir; **tüm cihazlarda özellik eşdeğerliği varsayılmaz**.

## 7. Runtime tasarımı

- Editör world ve play world ayrı ömür / snapshot ile yönetilir.
- Fixed-step simulation (ör. 60 Hz öneri), frame render adımı, input polling ve yüksek seviyeli game logic ayrıdır.
- Belirli ve test edilebilir sistem sıralaması; değişen FPS altında simulation invariants.
- Fizik/audio hizmetleri soyut arabirim; bağımlılık kararları denetimli ADR.
- Scripting/extension sandbox olmadan güvenilmeyen kod çalıştırılmamalı.

## 8. Sahne ve proje dosyaları

- Project manifest (engine/schema/protocol/sdk versions), scene manifests, asset provenance, derived cache (gitignore), migration backups.
- Component ID + property schema, stable entity UUID, canonical ordering ve typed references.
- Sürüm uyumsuzluğu hata/preview, silent downgrade **yok**.
- M2 için JSON benzeri insan tarafından incelenebilir format tercih; üretim formatı benchmark sonrası kesinleşir.

## 9. AI entegrasyonu ve provider modeli

`AI Tool Gateway` sağlayıcı-bağımsız bir sözleşmedir. Model plan üretir; motor yazma yetkisini devretmez. MCP köprüsü **bir adapter**dır; temel protokol değildir. Provider failure, rate limit, latency ve ücretli çağrı önce komut maliyet/onay katmanında kontrol edilir.

**M3 ürün hedefi:** Studio/motor sürecinden ayrı istemci köprüsü, açık projeye bağlanır. İstemci kaybı motorun ömrünü sonlandırmaz; reconnect aynı proje/revision'ı okur. Tek kanonik yazıcı yarışları yönetir. AI kullanımı yalnız model adapter eklemek değildir: registry, project/scene/asset/runtime/build yeteneklerini geldikçe keşfedilebilir araçlara açar. Scene API motor çekirdeğidir; standart MCP bu API'ye dış ajan erişimidir. Ayrıntı [ADR-0016](../05-governance/ADR-0016_PROFESSIONAL_PRODUCT_SCOPE.md).

## 10. Platformlar ve kullanıcı arayüzü

Windows 11 x64 birincil smoke/benchmark hedefi; Linux/macOS sonraki milestone. UI toolkit kararı ayrıca ADR: egui prototipinin varlığı uzun vadeli bağlayıcı değildir. Desteklenmeyen GPU, zorunlu yükseltme veya cihaz kaybı için açık hata yolu bulunmalıdır.

## 11. Sınırlandırılmış olmayan riskler

**Riskli alanlar:** Portability, asset parser fuzzing, native plugin izolasyonu, sürüm göçü, AI harcama limitleri, build imzalama ve yayımlama telif denetimi. Varsayımlar onaylanmadan ‘tamamlandı’ raporu yazılmaz.

## 12. Mimari kabulün çıkış koşulları

**M0 — tasarım baz çizgisi:** PRD ve kritik ADR'ler (grafik API, scene/command modeli, AI gateway güven sınırı) onaylanır; modül sorumlulukları, import yönleri, tek mutasyon kapısı ve threat model belge üzerinde tutarlıdır. Cycle, mutation-bypass, renderer ve transaction doğrulamalarının girdileri, beklenen sonuçları ve hedef kapıları tanımlıdır. Referans donanım kararı ve risk kayıtları hazırdır; M0 signoff için gereken insan atamaları ayrıca yapılır. Bu düzeltme kimseyi atamaz veya herhangi bir onayı verilmiş saymaz.

**M1 — renderer fizibilitesi:** Motor uygulaması M0 sonrasında başlar. PoC renderer, resize ve desteklenmeyen GPU senaryoları referans donanımda çalıştırılır; profiler ve smoke-test kanıtı üretilir.

**M2 — Core fizibilitesi:** Transaction atomicity, undo/redo, şema ve save/reopen golden testleri çalıştırılır. Uygulamadaki modül bağımlılıkları ve mutation-bypass incelemesi ilgili kod geldikçe kanıtlanır; UI/headless eşitliği M3'te tamamlanır.

M0 kabulü **motor uygulamasına başlama iznidir**, teknik fizibilite kanıtı değildir. M1/M2 başarısızsa ilgili ADR ve riskler yeniden değerlendirilir; M0'ın kapanışı bu testleri atlama hakkı vermez. İlk motor kodundan önce çalışan PoC istemek M0 koşulu değildir.
