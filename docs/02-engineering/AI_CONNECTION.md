# Dış AI bağlantısı — 0.6.0-dev.4

Motor modelden bağımsızdır. MCP istemcisi planlar; Studio/core tipli komutları doğrular. Hesap/sağlayıcı kurulumu değiştirilmez, varlıklar sağlayıcıya yüklenmez. Yerel istemci güvenilir kabul edilir; çok kullanıcılı kimlik doğrulama/RBAC uygulanmış değildir.

```json
{"mcpServers":{"torutgen":{"command":"C:/path/torutgen.exe","args":["--mcp","--project","C:/my-game/game.scene.json","--output-dir","C:/my-game/captures"]}}}
```

Bridge aynı proje için açık Studio'yu bulur; yoksa açar. Bridge kapanınca Studio açık kalır. `--mcp --connect ENDPOINT` belirli oturumu seçer. `--mcp --headless` GPU'suz bağımsız süreçtir; Pause/Step ile ilerler. `--read-only` sunucu modunda mutasyon/kayıt reddedilir; bağlantı ipucu mevcut sunucunun yetkisini değiştirmez.

`tools/list` **62 aracın** güncel JSON şemasını verir. Kesin araç isim/parametreleri için bunu ve `component_types` sonucunu okuyun. Sahne işlemleri project/revision, runtime işlemleri session kimliğiyle eskimeye karşı korunur. `scene_apply` atomik transaction/dry-run ve undo geçmişini paylaşır. [SDK](PLAYABLE_SDK.md) script/physics/data sözleşmesini açıklar.

Yeni içerik araçları: `asset_list`, `asset_import`, `asset_reimport`, `asset_instantiate`, `asset_remove`, `script_create`, `script_validate`, `script_update`, `project_build`. Yeni analiz/test araçları: `scene_query`, `scene_diff`, `scene_context`, `runtime_restart`, `runtime_replay`, `runtime_verify_replay`. Önceki sahne, Studio, render ve Play/Pause/Step/Stop araçları korunur.

Yeni script `assets/*.rhai` altında `script_create` metin argümanıyla derlenip oluşturulur. Var olan dosya ezilmez. `script_update` beklenen kaynak hash'i ister. Play sırasında kaynak düzenleme reddedilir. Hatalar makine kodu ve varsa script/entity/line/column diagnostic alanlarıyla döner. Dosya oluşturma/düzenleme sahne Save işleminden ayrıdır.

İşlem günlüğü JSONL; aktör/tool, önce/sonra hash ve hata tutar. Tam dosya/prompt içeriği loglanmaz. Günlük yazma hatası status'ta görünür. Tekrar koruması canlı sürece bağlı ve sınırlıdır; restart sonrası kalıcı idempotency vaadi yoktur.

```powershell
python quality/create_playable_examples.py --directory C:/fresh-games --output C:/game-evidence
python quality/smoke_playable.py --projects C:/fresh-games --backend auto --output C:/play-evidence
```

Üretici var olan oyun sahnesini ezmez. İki oyun boş sahneden public tool çağrılarıyla gerçek model/ses import eder, script/character/collision bağlar. Testler kazan/kaybet/restart, replay ve bağımsız export'u yürütür. Bu programlanmış MCP istemci akışıdır; farklı sağlayıcı hesaplarında bağımsız sertifikasyon değildir.

[Üretim kanıtı](PLAYABLE_RUN_REPORT.md), [SDK](PLAYABLE_SDK.md), [tarihsel 0.3 raporu](RUNTIME_RUN_REPORT.md).


UX adayı: [uygulama ve kabul sınırları](UX_RUN_REPORT.md). `asset_import_async` / `job_status` / `job_cancel` UI’ı bloke etmeyen import içindir. `scene_apply` isteğine anlamlı `task_title` ekleyin; `task_list`, `task_inspect` ve `task_revert` sahne alanlarını seçici olarak geri alır. Kaynak dosyaların geri yazılması bu kapsamda değildir. Native Başlangıç/AI paneli açık Studio bağlantı ayarını kopyalar; Görünüm ve Ctrl+P yerleşim/ölçek komutlarını bulur.


`asset_preview` model/doku için en fazla 512×512 PNG ve MCP image içeriği döndürür. Model için GPU'lu Studio gerekir; doku headless çalışır. Bu okuma kamera, sahne, seçim veya undo geçmişine yazmaz. `script_templates` Studio ile aynı üç başlangıç kodunu, gereksinimlerini ve açıklamalarını verir; dosya oluşturmaz. `script_create` ile oluşturun, behavior bağlayın ve Play/Pause/Step ile sınayın. `editor_command` isteğinde `show_assets` / `show_asset_preview` için `asset_id`, `show_behavior` için `script_id` kullanılabilir. Bunlar görünüm seçimidir; oyun verisi mutasyonu değildir.


0.6.0-dev.2: `task_propose` / `task_apply` / `task_cancel` ile alan bazlı teklif; `task_validate` / `task_cancel_validation` ile gerçek izole denetim eklendi. [Görev, kısmi seçim, beklenti ve güncellik sözleşmesi](AI_TASK_WORKFLOW.md). `editor_command.task_id` show_agents/layout_ai görünümünde doğrudan görevi açar.
