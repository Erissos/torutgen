# Engine subsystem specification — modül matrisi

**Güncel uygulama:** 0.4 statik textured mesh/PBR/gölge, Rhai, Rapier, host WAV, HUD ve bağımsız Windows export içerir. Aşağıdaki geniş matris tamamlanmış özellik listesi değildir. [Uygulama ve sınırlar](PLAYABLE_RUN_REPORT.md).

**Statü:** Teknik tasarım; PRD ID'leri ve ilgili ADR'lerle karar verilir.

## Grafik / render

| Alt sistem | V1 minimum | Üst seviye | Risk & kabul |
|---|---|---|---|
| GPU surface / adapter | İlk platformda güvenli init, resize, device lost | Çoklu adapter seçimi | Adapter support test |
| Mesh | Statik mesh + indeksler | Skinning, morphs, streaming | Bounds, bozuk format ve shader test |
| Kamera | Perspective, near/far, aspect | Ortho, 2D, post effects | Görsel regression |
| Depth | Temel depth test | Stencil, more passes | Occlusion / z-fighting testi |
| Materials | M5 PBR materyal ve texture kanalları | Genişletilmiş materyal/shader araçları | Shader compile cache/invalidation |
| Lights | M5 temel yönlü/ambient ve gölge | Genişletilmiş lighting/kalite profilleri | Performans ve görsel kalite |
| Culling / batch | Ölçüm ve basit frustum | Instancing, LOD, occlusion | Frame budget |
| Profiling | CPU/GPU frame timing | RenderDoc/diagnostics hook | Test kanıtı |

## Runtime ve simülasyon

- Game loop: fixed sim step, variable presentation frame, pause/step, input mapping, game-state transitions.
- Entity/component: hafif veri düzeni, güçlü UUID referansı ve sistem update sırası; belirli oyun mimarisine lock-in yok.
- Eventing: sync/async sınırı, garantili event sırası, tekrar/çift event önleme; crash raporu.
- Scripting: teknoloji seçimi **karar bekliyor**, fakat davranış API'si ve izole çalışma M4 teslimatıdır; uygulanmadan önce ADR/spike ile seçilir. Native plugin'leri güvenli çalıştırıyor varsayılmaz.
- Physics: kutu/primitive collision, rigid body sonra; backend bağımsız arabirim ve determinism sözleşmesi ayrı.
- Audio: basit playback/mixing, platform backend ve codec lisansı ADR.
- Animation: rig, clip ve state geçişleri M6 üretim alpha'sı; performans/hedef örneklerden doğrulanır.
- Networking: P2+ araştırma; default motor alpha'da multiplayer sözü yok.

## Scene ve transform

World/local transform, coordinate convention (right-handed/left-handed), units (meter tercih adayı), rotation representation ve hierarchy singularities ADR ile sabitlenir. Transform zinciri döngüsü ve fiziksel olarak geçersiz ölçekler test senaryolarında yakalanır.

## Asset pipeline

Kaynak dosya → doğrulanmış importer → canonical intermediate representation → derived cache → sahne asset ref → release manifest. Importer işlemleri boyut ve derinlik limitleriyle çalışır; symlink/path traversal engellenir. Model üretilmişse provenance bilgisi ve ticari kullanım kontrolü asset katalogunun parçasıdır.

## Editor / tools

Gizmo transform işlemleri command kernel'i kullanır. Çoklu seçim atomic batch'e dönüşür. Play/stop dünya izolasyonu vardır. Editor viewport engine renderer'ın offscreen render hedefini görüntüler. Asset inspector ve AI diff ekranı komut sonuçlarını görselleştirir.

## Export

Windows x64 önce; Linux/macOS sonra. Build grafı bağımlılıkları ve kullanım haklarını doğrular, son artifact manifesti; kaynak commit, platform, toolchain ve hash'i kaydeder. Sürümde release candidate'tan final'e promotelenen binary yeniden üretilebilir veya imzalanıp değişmez tutulur.

## Desteklenmeyen/ertelenen özelliklerin görünürlüğü

Ray-tracing, advanced foliage, live multiplayer networking, console runtime, VR/AR, animation retargeting, cinematic renderer, source porting, film-quality NPC generation ve cloud collaboration yalnızca ayrı RFC/ROI ile backlog'a girer. Bu dosya hiçbir özelliğin teslim edildiği iddiasını taşımaz.
