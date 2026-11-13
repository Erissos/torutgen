# Oynanabilir oyun SDK'sı — 0.6.0-dev.4

Bu belge uygulanmış Windows dilimini anlatır. Daha geniş native plugin/SDK tasarımı [EXTENSIBILITY_AND_SDK](EXTENSIBILITY_AND_SDK.md) içindedir. Motor herhangi bir model sağlayıcısına bağlı değildir. AI istemcisi MCP araçlarını, insan Studio'yu kullanır; sahne mutasyonları aynı tipli çekirdeğe gider.

## Proje ve oyun üretim döngüsü

1. Studio'da yeni proje açın veya `--mcp --headless --project C:/my-game/game.scene.json` ile GPU'suz proje oturumu başlatın. Proje kökü sahne dosyasının dizinidir.
2. `component_types`, `scene_inspect`, `scene_query` ve `scene_context` ile şema, kimlik, revizyon ve varlıkları okuyun. İsimler etiket, UUID'ler kimliktir.
3. Sahneye model eklemek için proje altındaki glTF/GLB'yi `asset_import` ile içe aktarın, sonra `asset_instantiate` çağırın. Kaynak modeli ezmeden immutable türev oluşturulur.
4. `script_create` ile `assets/*.rhai` altında davranışı doğrudan metinden oluşturun. `fn tick(ctx)` derlenmeden dosya oluşturulmaz. Var olan dosya değiştirilmez. `script_update` kaynak hash'iyle korunan düzenlemedir.
5. `scene_apply` ile `behavior`, `user_data`, `rigid_body`, `collider`, `character` gibi bileşenleri bağlayın. `behavior.script` bir script asset UUID'sidir. `behavior.parameters` ve `user_data.values` oyununuza ait veridir.
6. `runtime_play` → `runtime_pause` → `runtime_set_input` → `runtime_step` ile test edin. Her Play/Restart yeni `session_id` verir. Native Studio'da oyun alanına tıklayıp WASD/Space/R kullanın.
7. `runtime_inspect` ve `runtime_status` canlı dünyayı/oyun sonucunu okur. `runtime_replay` girdileri ve son durum hash'ini verir; `runtime_verify_replay` ayrı bir dünyada sonucu doğrular.
8. Stop'tan sonra düzenleyin, `scene_save` ile kataloğu/sahneyi açıkça kaydedin. Yeni script oluşturma/düzenleme dosyayı yazar; bu, sahne kaydıyla aynı işlem değildir.
9. `project_build` ile yeni bir dizine bağımsız Player, sahne, canonical varlıklar, hash manifesti ve lisans kayıtları çıkarın. Aynı girdinin tekrar export'u aynı içerik manifestini üretir; çıktı dizini farklı olabilir.

Çalışan iki örnek `examples/playable/harvest-run` ve `examples/playable/island-relay` içindedir. Tam istemci akışı [üretici](../../quality/create_playable_examples.py) ve [oynanabilirlik testi](../../quality/smoke_playable.py) üzerinden tekrar yürütülebilir. Üretici, oyun davranışlarını `script_create` çağrılarının metin argümanlarıyla yazar; motor oyun kurallarını sabitlemez.

## Davranış sözleşmesi

Script canonical UTF-8 Rhai kaynağıdır; runtime başlarken AST'ye derlenir. Export, gizlenmiş/native makine kodu iddiası taşımaz. Her davranış sabit 60 Hz adımda `tick(ctx)` çağrısı alır ve bir map döndürür:

```rhai
fn tick(ctx) {
    let count = if ctx.tick == 0 { 0 } else { ctx.state.count };
    return #{
        state: #{ count: count + 1 },
        actions: [#{ op: "rotate", degrees: [0.0, 45.0 * ctx.dt, 0.0] }]
    };
}
```

| Bağlam | Anlam |
|---|---|
| `id`, `tick`, `dt` | Entity UUID, başarıyla tamamlanan tick sayısı, 1/60 saniye |
| `position`, `rotation`, `grounded` | Tick başındaki yerel konum/dönüş ve karakter zeminde mi |
| `world_position`, `world_rotation` | Tick başındaki dünya konumu ve dönüş; shear içeren görsel hiyerarşide dönüş `null` olur |
| `input` | `move_x/y/z` eksenleri; `jump`, `interact`, `restart` düğmeleri |
| `params`, `data` | Behavior parametreleri ve entity `user_data.values` |
| `state` | Bu entity davranışının kendi önceki map'i; çıktı verilmezse korunur |
| `game` | Ortak oyun verisi; `phase`, `score`, `health`, `time`, `hud`, isteğe bağlı `title` |
| `contacts` | Önceki fizik adımının temasları: `collider`, `body`, `other`, `other_body`, `name`, `tags`, `other_body_name`, `other_body_tags`, `entered`, `exited`, `sensor` |
| `events` | Önceki tick'te `emit` ile yayınlanan olaylar |
| `actors` | Tag'i olan en fazla 256 entity'nin kimlik/yerel `position`/`world_position`/tag/veri özeti |

Oyun kodu `ctx.contacts` içindeki `entered && tags.contains("player")` ile toplama/hasar/kapı gibi kuralları kurabilir. Temaslar bir sonraki script adımında görünür. Her davranış UUID sırasıyla çalışır; sonraki davranış aynı tick'teki önceki `game` güncellemelerini görür. Döndürülen source-world mutasyonu yoktur.

| Action `op` | Alan | İşlev |
|---|---|---|
| `move` | `delta: [x,y,z]` | Kendi yerel konumuna fark ekler; karakterde fizik hareket çözümünden geçer |
| `position` | `value: [x,y,z]` | Hedef konum; karakter süpürmesi korunur, dinamik cisimde explicit yeniden konumlandırmadır |
| `rotate` | `degrees: [x,y,z]` | Yerel Euler dönüş farkı |
| `velocity` | `value: [x,y,z]` | Dinamik cisme doğrusal hız |
| `despawn` | isteğe bağlı `id` | Kendi entity'sini veya verilen entity ve alt ağacını çalışan dünyadan kaldırır |
| `game` | `values: map` | Ortak oyun alanlarını günceller; `time` salt okunurdur |
| `emit` | `topic`, `data` | Bir sonraki tick'e olay yayınlar |
| `sound` | `asset: UUID` | İçeri alınmış PCM WAV'ı host önizlemesine gönderir |
| `color`, `visible` | `value` | Mesh rengi veya görünürlük |

`phase` değerleri `playing`, `won`, `lost` olur. Won/lost simülasyonu dondurur; R veya `runtime_restart` kaynak oyunu yeniden oluşturur. Standalone HUD score/health/time/title/hud alanlarını gösterir. HUD şu an genel bir widget tasarım sistemi değildir.

Script işlem sınırı 30.000/çağrı; çağrı derinliği 24, kaynak 128 KiB, metin 8 KiB, map 128, array 512; toplam çıktı/veri sınırları ayrıca uygulanır. En fazla 256 aktif davranış, tick başına 4.096 action, 128 olay ve 16 sound action kabul edilir. Bağlam 256 KiB ile sınırlıdır. Import/eval/module erişimi kapalıdır; filesystem, shell ve ağ host fonksiyonu verilmez. Derleme/çalıştırma hataları satır/sütun ve entity/script kimliğiyle döner. Bunlar kaynak sınırlarıdır; bütün native kütüphaneler için güvenlik sertifikası iddiası değildir.

## Fizik ve çalışma zamanı

Rapier ile box/sphere/capsule ve sabit triangle-mesh collider; fixed/dynamic/kinematic body, sensor, friction/restitution, layer/mask ve karakter süpürmesi uygulanır. Character; kinematic body + solid primitive collider ister, gravity/jump/slope/step parametrelerini kullanır. Hareketli gövde pozitif uniform üst dünya ölçeğiyle hiyerarşide bulunabilir; ayrı Rigidbody'si olmayan alt collider en yakın üst gövdenin bileşik şeklidir. Ayrıntılar aşağıdaki fizik hiyerarşisi sözleşmesindedir. Sphere uniform scale, capsule eşit X/Z scale ister; fizik shear veya runtime ölçek değişimi kabul etmez. Mesh collider için imported model ve fixed body gerekir.

Tick sırası: girdi → Motion ve script planları → plan/oyun verisi doğrulama → fizik/karakter → temaslar → değişen dönüşümler, görünürlük/renk ve silmelerin commit'i. Tam dünya kopyası/validasyonu her tick'te yapılmaz. Play başlangıcı kaynak sahneyi ayırır. Step çok tick içeriyorsa başarıyla biten önceki tick'ler korunur; hatalı tick görünür dünyaya kısmen yazılmaz. Hata pause eder. Fizik iç durumu geçersiz adımda kaldıysa Resume yerine Restart/Stop gerekir; sessiz hız sıfırlaması yapılmaz.

Headless oturum duvar saatinden ilerlemez; testler Pause/Step kullanır. Native mod en fazla 8 catch-up adımı çalıştırır ve atılan zamanı raporlar. Pause/Stop/odak kaybı girdiyi temizler; kısa bas-bırak en az bir tick tutulur. Replay kaynak hash'i, artan tick girdileri ve dünya/oyun/custom-state hash'iyle doğrulanır. Bu, ağda rollback veya bütün platformlarda bit düzeyinde determinizm vaadi değildir.

## Varlık ve paket sözleşmesi

Sahne şeması 4'tür. Asset kaydı UUID, tür, kaynak/bağımlılık hash'leri, lisans, revizyon ve istatistik/sınır taşır. Artifact yolu `.torutgen/assets/<UUID>/<SHA256>.<kind-extension>` biçimindedir. Hash ve model metadata'sı yüklemede doğrulanır; sahne içinde model/image payload'ı klonlanmaz.

glTF/GLB statik triangle geometry ve core PBR: base color, normal strength, metallic/roughness, emissive ve alpha mask. PNG/JPEG decode en fazla 4096×4096; import varsayılanı 2048'e normalize eder. Model en fazla 500k vertex/1.5M index; kaynak 128 MiB, artifact 256 MiB, proje resident artifact bütçesi 512 MiB. URI'ler proje kökünü aşamaz; ağ kaynakları, required extension, skin/morph ve BLEND reddedilir. Optional extension, animation ve sampler sınırlamaları import uyarılarında görünür. Filtreleme repeat/linear; mipmap yoktur. Script ve PCM16 mono/stereo WAV (8–96 kHz, en fazla 60 saniye) ayrıca içe alınır. Ses host'u tek voice Windows önizlemesidir; mixer/3B ses yoktur.

Reimport UUID'yi korur; yeni artifact eskiyi silmez. Undo eski canonical davranış/model kaydını geri getirir; düzenlenmiş kaynak dosyasını silmez veya geçmiş sürüme yazmaz. Save As başka klasöre giderse referanslanan kaynak/bağımlılık/artifact dosyaları kopyalanır; farklı içerikli hedef dosya ezilmez. Çalışan dünya kaynak sahne dosyasını değiştirmez.

`project_build` yanındaki Player'ın engine sürümünü doğrular, sadece runtime dosyalarını/varlıkları çıkarır; çalışma logu/anahtar/kaynak GLB'yi toplamaz. Canonical script metni runtime verisidir ve pakette bulunur. `Start-Game.cmd` ile Rust, Python, Studio veya AI hesabı olmadan çalışır. Kanıt, kaynak dizininden ayrı klasör ve sadece System32 içeren PATH üzerindedir; başka/temiz bir Windows makinesinde kabul testi yapılmış sayılmaz.

## Bilinen kapsam sınırları

Native plugin/component ABI, prefab sistemi, skeletal animation, pathfinding, multiplayer, terrain/streaming, gamepad/mouse-look, tam docking ve geniş OS matrisi bu sürümün dışında kalır. Bunlar [50 iş listesinde](../03-delivery/DEVELOPMENT_50.md) sürer. API ve dosya formatı 0.x geliştirme sözleşmesidir. [Üretim kanıtı](PLAYABLE_RUN_REPORT.md) ve [10 alan değerlendirmesi](../03-delivery/ASSESSMENT_0_4.md) kapsamı ayrı ayrı gösterir.


UX adayı: [uygulama ve kabul sınırları](UX_RUN_REPORT.md). `asset_import_async` / `job_status` / `job_cancel` UI’ı bloke etmeyen import içindir. `scene_apply` isteğine anlamlı `task_title` ekleyin; `task_list`, `task_inspect` ve `task_revert` sahne alanlarını seçici olarak geri alır. Kaynak dosyaların geri yazılması bu kapsamda değildir. Native Başlangıç/AI paneli açık Studio bağlantı ayarını kopyalar; Görünüm ve Ctrl+P yerleşim/ölçek komutlarını bulur.


0.6.0-dev.2 üretim deneyimi: varlık tarayıcısı seçili model/doku için önizleme, büyük görünüm ve script kaynağına geçiş sunar. `asset_preview` aynı görüntüyü dış ajana da verir. Davranış editörü en fazla 12 açık sekmeyi ve her proje için bir yeni davranış taslağını korur; boş/dönüş/temas-puan şablonları `script_templates` ile de keşfedilir. Kod renklendirme yalnız görseldir; derleme ve satır hatası gerçek Rhai sandbox'ından gelir. Ctrl+S bütün taslakları doğrular; F5 öncesi kaydedilmemiş çalışma kopyaları için kaydet/koru/iptal akışı açılır.

Özellik panelinin nesne/grup taslakları yerel günlük v2'de korunur. Farklı sonraki alan değişikliğiyle birleşir, aynı alan veya dönüşüm ebeveyni çatışmasında korunarak reddedilir. Tümünü kaydet, nesne/bileşen taslaklarını birlikte ön denetimden geçirip tek undo adımıyla uygular. Script dosyaları sıralı yazılır; bütün dosya sistemi için atomiklik vaadi yoktur. Önceki günlük v1 okunur; eski Studio v2 günlüğünü açamaz. Kaynak sahne şeması 4 değişmez.


0.6.0-dev.2: `task_propose` / `task_apply` / `task_cancel` ile alan bazlı teklif; `task_validate` / `task_cancel_validation` ile gerçek izole denetim eklendi. [Görev, kısmi seçim, beklenti ve güncellik sözleşmesi](AI_TASK_WORKFLOW.md). `editor_command.task_id` show_agents/layout_ai görünümünde doğrudan görevi açar.

## 0.6 editör etkileşimi

`scene_apply` komutu `{"op":"reparent","ids":["UUID"],"parent":null,"keep_world":true}` ile seçimin köklerini tek işlemde taşır. `parent` bir nesne UUID'si de olabilir. Varsayılan `keep_world=true`; döngü ve TRS olarak korunamayan shear hata verir. Eski `set_parent` yerel dönüşüm sözleşmesini korur. Karakter/hareketli gövde pozitif uniform ölçekli, shear içermeyen bir üst dünyaya bağlanabilir; fizik bileşenleri sessizce kaldırılmaz.

`asset_instantiate.parent` isteğe bağlı UUID/null'dır; transform yeni ebeveyne göre yereldir. Studio'da modeli varlık satırından sahneye bırakmak y=0 düzleminde, nesneye bırakmak onun yerel başlangıcında örnek oluşturur. Davranış nesneye bırakılır; var olan behavior sessizce değiştirilmez. Sürükleme belge yolu, proje UUID ve revizyonuyla sınırlandırılır.

`editor_preferences` isteğe bağlı `vsync: bool` ve `max_fps: 0 | 15..1000` alır. 0 ek yazılım sınırı koymaz; VSync ekran/sürücü sunumunu sınırlayabilir. VSync kapalı Immediate, yoksa Mailbox, yoksa Fifo seçilir. `engine_status.gpu.presentation` gerçek/sunulan modları, `editor_inspect.ui.presentation` istenen profili bildirir. Bu bir GPU işlem süresi ölçümü değildir.

[Resmi motor karşılaştırması ve öncelikler](EDITOR_COMPARISON.md), [mevcut kapsam ve kanıt sınırı](UX_RUN_REPORT.md).

## Fizik hiyerarşisi ve kaynak doğrulama

Fizik dünya pozunda simüle edilir, sonuç nihai ebeveyne göre yerel transform'a yazılır. Karakter girdisi/gravity ve `velocity` dünya eksenlerindedir; `move`/`position`/`rotate` ile Motion alanları yereldir. Hareketli gövdenin üst dünyası pozitif uniform ölçekli TRS olmalıdır. Sphere uniform dünya ölçeği, capsule eşit dünya X/Z ölçeği ister; collider shear ve sınır dışı konum kaynak işlemi sırasında reddedilir. Runtime fizik ölçeği değiştirme hâlâ desteklenmez.

Ayrı Rigidbody'si olmayan alt collider en yakın üst Rigidbody'ye bileşik şekil olarak bağlanır; boş bir grup da Rigidbody taşıyabilir. Ayrı Rigidbody taşıyan alt nesne bağımsız simüle edilir. Bu ilişki eklem/weld değildir; fizik adımında ebeveynin hareketi diğer bağımsız gövdeyi kaynaklamaz. Yerel/script/animasyon üst dönüşüm değişikliği adım başında dünya hedefini değiştirir.

Gövde davranışı kendi alt collider temaslarını da alır. `collider`/`other` gerçek şekil nesnesi, `body`/`other_body` gövde sahibidir. `name`/`tags` diğer collider'a, `other_body_name`/`other_body_tags` sahibine aittir. Her davranış için en fazla 1024 temas ve mevcut 256 tagged actor sınırı vardır; aşım açık hata verir ve script/oyun/sahne commit'i yapılmaz. `runtime_status.physics` gerçek `rigid_bodies`, `colliders`, `compound_colliders` sayaçlarını bildirir.

**Davranış değişimi:** 0.6.0-dev.1'in ayrı gövdesi olmayan alt collider'ı örtük sabit gövde olarak ele alması düzeltildi. Eski bağımsız sabit davranış isteniyorsa child'a mevcut Fixed Rigidbody açıkça eklenir. Kök örnekler değişmez; kaynak schema 4 aynı kalır, export kendi sürümünün Player'ını taşır. Eski binary/ZIP/tam kaynak snapshot korunur. [Karar, kabul ve geri dönüş](../05-governance/ADR-0021_PHYSICS_HIERARCHY.md).

Profiler'daki Kare p95 ölçümü runtime, UI/çizim hazırlığı ve sunum beklemelerini içeren duvar saati süresidir. `engine_status.frame_wall_p95_ms` bu kapsamı bildirir; geriye uyumlu `cpu_render_submit_p95_ms` aynı değerdir, ayrı CPU/GPU süresi diye yorumlanmamalıdır.


## 0.6.0-dev.3 — ortak Inspector ve fizik hazır kurulumları

Transform dahil on kayıtlı bileşen Özellikler panelinden düzenlenir. Bileşen ekle menüsü, tipli alanlar, sıfırlama/kaldırma ve gelişmiş JSON geçişi aynı kaynağa bağlıdır. Model/script referansları tür filtreli seçim ve belgeye bağlı varlık sürükleme ile atanır; nullable alanlar açılırken sahte UUID veya gereksiz malzeme override'ı üretilmez. Davranış eklerken script açıkça seçilir; kodu aç bağlantısı aynı davranış çalışma alanını açar.

Statik / Dinamik / Karakter hazır kurulumları mevcut modelin yerel sınırlarına göre collider boyutu/merkezi üretir. Karakter, kinematik gövde ve katı kapsülle birlikte eklenir; çift WASD hareketini önlemek için Motion input_speed sıfırlanır. Nesnenin transform'u korunur. Kapsül, modelin yaklaşık fizik sınırıdır; ayrıntılı mesh çarpışmasının eşdeğeri değildir. Character gereksinimi olan gövde/collider kaldırılırken Character da açıkça birlikte kaldırılır. Sahne doğrulamasına uymayan kurulum taslakta hata gösterir, kaynak/undo değişmez.

AI aynı reçeteyi mevcut `scene_apply` içinde kullanır:

```json
{"op":"configure_physics","ids":["ENTITY_UUID"],"preset":"character"}
```

`preset` static/dynamic/character, ids 1–1024 benzersiz nesnedir. Farklı model sınırları nesne başına hesaplanır; bütün sonuç tek atomik sahne işlemi/undo olur. Mevcut sürtünme, sekme, katman ve maske korunur. static/dynamic Character'ı kaldırır. Çoklu Inspector eklemesi yalnız eksik bileşeni ekler; mevcut bileşenin özel değerlerini ezmez. Primary kamera rolü tekildir; gruba true çoğaltılmaz.

`editor_command` show_components doğrudan Inspector'ı, show_component_json gelişmiş JSON çalışma alanını açar; isteğe bağlı component odağı %200/dar görünümde de görünür alana kayar. `editor_inspect.ui.inspector` erişilebilir türleri, seçimi, görünürlük/validasyon ve çakışan gelişmiş taslakları bildirir. Aynı bileşende korunmuş eski Component taslağı varsa Inspector ikinci düzenlemeyi engeller ve gelişmiş görünüme yönlendirir; ters yönde de Entity taslağı korunur.

MCP `scene_save` uygulanmış kaynak sahneyi kaydeder; editörün uygulanmamış çalışma kopyalarını uygulamaz. Studio Ctrl+S / Tümünü kaydet bu çalışma kopyalarını ayrıca doğrulayıp uygulama akışını yürütür. Bozuk eski günlük, kaynak kaydı veya görünüm değişimiyle sessizce temizlenmez. Schema 4, günlük v2 ve araç sayısı 62 korunur. [Karar ve kabul](../05-governance/ADR-0022_UNIFIED_INSPECTOR.md).

Player `--replay PATH` doğrulanmış son durumu duraklatılmış gösterir; canlı hareket/R girdisi ve duvar saati bu sonucu değiştirmez. Esc pencereyi kapatır. Normal oyun çalıştırmada WASD/R davranışı korunur.

## 0.6.0-dev.4 — Sahne / Oyun araç sözleşmesi

`editor_command` show_scene / show_game görünür sekmeyi açar; kaynak sahneyi değiştirmez. Play otomatik Oyun'a geçer, girdiyi almaz. Oyun stopped iken kaynak primary kamera önizlemesidir; Play'de runtime primary kameradır. Sahne Play'de canlı dünyayı salt okunur ve geçici editör kamerasıyla gösterir. Kaynak/global kamera, kaynak nesneler, undo veya replay gezinmeden etkilenmez. Stop başlangıç seçimini/primary ve önceki sekmeyi geri getirir; simülasyon silmeleri kaynak seçim kaybına yol açmaz. Proje yolu/UUID yanlış belgeye restore'u engeller.

`editor_focus` stopped iken eski undo'lu kaynak kamera işlemidir. Play'de native Studio ve açık Sahne gerekir; canlı nesne sınırlarına geçici kamerayı odaklar, yanıtta view_only:true verir. Game'de veya GPU'suz oturumda açık hata döner. Kaynak mutasyonu açılmaz. `editor_inspect.primary`, `ui.viewport.mode/running/scene_camera/rendered_camera`, `ui.game_input.focused/accepted` ve üst viewport.mode/camera gerçek görünüm durumunu bildirir. viewport_capture seçili görünümün kamerasını kullanır; Game'de grid/seçim çizgileri yoktur. GPU olmadan capture için mevcut GPU_REQUIRED hatası korunur.

Oyun girdisi çalışan, görünür Game'e açık tıklama ister. Esc, dış tık, sekme/görünüm komutu, duraklatma ve modal/metin/OS odak kaybı bırakır; yeniden tıklanmalıdır. AI runtime_set_input bu yerel klavye mandalından bağımsız, session_id ile korunan açık test girdisidir. Kamera sekmeleri bu komutu veya deterministik replay'i kapatmaz. Yeni araç eklenmez (62); schema 4 ve günlük v2 korunur.

Dar görünümde davranış/araç panelinden gerçek Play başlatılırsa görünür Oyun sayfası açılır; Stop önceki kompakt sayfayı geri getirir. editor_inspect.viewport.visible gerçek çizimi bildirir; gizli sayfada physical_rect null olur ve oyun girdisi kabul edilmez. Eski viewport dikdörtgeni görünürlük kanıtı sayılmaz.
