# Runtime 0.3.0-dev.1 — uygulama ve doğrulama

2026-11-08 tarihsel 0.3 raporu; o dilimin sahne şeması 3 idi. Güncel 0.4 uygulaması [PLAYABLE_RUN_REPORT](PLAYABLE_RUN_REPORT.md) içindedir. Önceki M1 ve Studio 0.2 dağıtımları tarihsel olarak korunur. Formal M0/M1/M2/M3 kapanışı, insan ataması veya uzak CI iddiası yoktur.

Uygulananlar: zorunlu Transform ve eklenip çıkarılabilen MeshRenderer, Camera, DirectionalLight, Motion; registry/araç şeması/validasyon; schema-1/2 salt okunur migration ve açık Save sırasında özgün yedek; eski recovery geçişi. Studio/AI ortak komut çekirdeği, undo ve kaynak sahne korunur.

Bağımsız `torutgen-runtime` GUI/GPU/taşıma içermez. Play kaynak sahnenin kopyasında başlar, Pause girdi ve biriken zamanı temizler, Step yalnız paused durumda tam tick çalıştırır, Stop kaynak sahneyi aynen gösterir. Her Play oturum UUID'siyle korunur. Simülasyon 60 Hz, en fazla 8 catch-up tick; atılan zaman status'ta raporlanır. Hareket yerel uzaydadır. Klavye ve AI girdisi ayrı birleşir. Hızlı bas/bırak en az bir tick için tamponlanır. Haritalama yeniden atanabilir; mouse/gamepad ve profil UI henüz yoktur.

`torutgen-player` Studio/egui/MCP bağımlılığı olmadan aynı runtime ve renderer'ı kullanır. Headless tam tick/replay temeli ve native GPU penceresi vardır. Bu sürümde Motion yerleşik hareket sistemidir; kullanıcı scripti, collision, import veya tam oyun export hattı henüz yoktur.

Doğrulama: 40 Rust testi (Core 13, Renderer 1, Runtime 8, Studio 18), fmt/clippy. [Vulkan senaryosu](../../evidence/runtime/auto/report.json) ve [DX12 senaryosu](../../evidence/runtime/dx12/report.json): 29 araç/5 bileşen keşfi, migration/yedek, invalid component atomic rollback, 60 tick hareket, pause, source/disk izolasyonu, play sırasında kaynak mutasyonunu engelleme, stale session/input, bridge reconnect, resume/stop, headless MCP–Player eşdeğerliği, bağımsız GPU Player 90 kare ve PNG. Her rapor test edilen executable/lock hash'ini taşır; son release kapısı farklı binary için bu kanıtı yeniden üretir.

[Önceki Studio iş akışı regresyonu](../../evidence/runtime/studio-regression/report.json): iki istemci, kaynak sahne komutları, undo/redo, 20 resize, 300+ kare, zorla kapatma/recovery. [GPU Studio görüntüsü](../../evidence/runtime/auto/studio-paused.png). İlk arayüz gözleminde Play ve birincil kamera çalıştı. Son kısa tuş tamponu düzeltmesinin ek manuel doğrulaması kullanıcı Esc ile durdurduğu için tamamlanmadı; otomatik regresyonu vardır. Bu durum manuel Passed olarak gösterilmez.

Ölçek sınırları: tam dünya kopyalama/doğrulama, tüm sahne revizyonunda geometri yeniden üretimi; büyük sahne ölçümü henüz yoktur. Sonraki çalışma [10 alan kabulünde](../03-delivery/ACCEPTANCE_6.md) ve [50 geliştirme sıralamasında](../03-delivery/DEVELOPMENT_50.md) izlenir. Teknik karar/rollback: [ADR-0018](../05-governance/ADR-0018_COMPONENTS_AND_RUNTIME.md).
