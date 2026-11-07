# TÖRÜTGEN — Sistem mimarisi (önerilen, onay bekleyen)

| Alan | Değer |
|---|---|
| Belge | TRG-ARCH-001 |
| Statü | Design proposal / ADR onayı bekliyor |
| Referans | PRD §§ 3, 7, 9, 11–13; ilgili ID'ler `PRD-ENG-*`, `PRD-SCN-*`, `PRD-AI-*`, `PRD-REN-*` |

## 1. Kapsam ve mimari sınır

**Bağımsız oyun motoru** demek Windows pencere sistemi, grafik sürücüsü, ses codec veya matematik fonksiyonunu yeniden yazmak **demek değildir**. Motorun ana mimari sorumlulukları — sahne, runtime, render pipeline/scene representation, editör, AI command gateway, build/export, proje formatları — TÖRÜTGEN'e ait olur. Rust dili ve düşük seviyeli, lisans uyumlu kütüphaneler kullanılabilir.

Önerilen teknolojiler: Rust; GPU soyutlama için `wgpu`; pencere/olay için `winit`; matematik için seçilecek düşük düzey math crate; serialization için Serde sınıfında şema-doğrulamalı sistem. **Bunlar henüz dependency lock değildir.** Fizik, ses, script ve UI kitaplığı ADR ile seçilmelidir. Bevy/Godot/Unity/Unreal motor çekirdeği bağımlılığı mimari hedefle çelişir.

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
- **M5:** Instancing, basit culling, materyal/resource cache, asset stream.
- **M7:** Render graph, PBR/material pipeline, shadow/tonemapping ve taşınabilir shader testleri.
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

## 10. Platformlar ve kullanıcı arayüzü

Windows 11 x64 birincil smoke/benchmark hedefi; Linux/macOS sonraki milestone. UI toolkit kararı ayrıca ADR: egui prototipinin varlığı uzun vadeli bağlayıcı değildir. Desteklenmeyen GPU, zorunlu yükseltme veya cihaz kaybı için açık hata yolu bulunmalıdır.

## 11. Sınırlandırılmış olmayan riskler

**Riskli alanlar:** Portability, asset parser fuzzing, native plugin izolasyonu, sürüm göçü, AI harcama limitleri, build imzalama ve yayımlama telif denetimi. Varsayımlar onaylanmadan ‘tamamlandı’ raporu yazılmaz.

## 12. Mimari kabulün çıkış koşulları

1. En az üç ADR onayı: grafik API, scene/command model, AI gateway güven sınırı.
2. API sahipleri ve import bağımlılık yönleri açık; cycle testi planı var.
3. ‘Mutation bypass' bulunmadığı gösteriliyor; C4 diyagramı + threat model tutarlı.
4. PoC renderer ve Core transaction testleri ile ölçülmüş teknik yapılabilirlik sağlanıyor.
5. Bilinen gizlilik/lisans riskleri kaydediliyor; kalan risk sahipleri atanıyor.
