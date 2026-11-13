# Change Log — TÖRÜTGEN

Tüm önemli değişiklikler burada kayıt altına alınır. Motor sürümleri ile dokümantasyon sürümleri birbirinden ayrılır. Biçim: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); sürüm semantiği [SemVer](https://semver.org/spec/v2.0.0.html).

## [docs/0.8.3] — 2026-11-08 — Scene/Game view contracts

- Sahne/Oyun kameraları, kaynak dışı Play incelemesi, oyun odak mandalı, belgeye bağlı seçim restore ve editor_focus'un Play sırasında view-only sözleşmesi belgelendi. ADR-0023 ve native/exported kabul eklendi.

## [0.6.0-dev.4] — 2026-11-08 — Scene/Game workflow

- Ayrı Sahne/Oyun sekmeleri ve show_game komutu; stopped primary kamera önizlemesi, runtime Game HUD ve salt okunur canlı Scene incelemesi. Play sahne kamerası, gezinti ve odak kaynak/undo/replay'e yazmaz.
- Play otomatik Game açar, klavyeyi almaz. Açık viewport tıklaması, Esc/dış tık/sekme/modal/metin/OS odağı ve duraklatma kuralları; F ve public editor_focus ile canlı Scene odağı.
- Stop başlangıç seçimi/primary ve önceki sekmeyi geri getirir; runtime despawn kaynak seçimini kaybettirmez. Belge yolu/proje kimliği yanlış restore'u engeller. Kompakt Play ve okunur salt okunur Inspector.
- Gerçek egui pointer/key, live revision boyunca yörünge, kaynak/replay/undo izolasyonu; native GPU/UIA %200 ve hareketli primary kamera ile bağımsız oynanabilir export kabulü. UIA doğrulaması mutlak sistem PowerShell yolunu kullanır. 62 araç/schema 4/günlük v2 korunur; insan kabulü açık.

## [docs/0.8.2] — 2026-11-08 — Inspector and shared physics recipes

- On bileşenin ortak Inspector akışı, typed/nullable UUID formları, çoklu seçim, tekil primary kamera, korunmuş Component taslağı ve source-only scene_save ayrımı belgelendi. ADR-0022 ve iki backend native/kopya paket kabulü eklendi.

## [0.6.0-dev.3] — 2026-11-08 — Complete component Inspector

- Transform dahil on kayıtlı bileşen doğrudan Inspector'da; tür filtreli model/script seçimi, varlık sürükleme, davranış koduna ve gelişmiş JSON'a geçiş. Nullable alanlar görünürken sahte UUID veya gereksiz override oluşturulmaz.
- Model sınırından statik/dinamik/karakter hazır kurulumu; Character bağımlılıkları ve çift input önlemi birlikte uygulanır. AI aynı configure_physics reçetesini kullanır; farklı model boyutları ve bir undo korunur.
- Grup eklemesi mevcut bileşenleri ezmez; primary kamera rolü tekil kalır. Bozuk/eski/çakışan çalışma kopyaları korunur; geçersiz form inline hata verir. Görünüm komutunun frame-local editöre ulaşamaması ve %200 yeniden yerleşimde seçili başlığın kaybolması düzeltildi.
- Player replay görüntüsünün canlı R/hareket girdisiyle değişmesi engellendi; doğrulanmış son durum duraklatılır, normal oyun girdisi korunur.
- Gerçek egui widget olayları, native GPU/UIA görünürlük, gerçek karakter çarpışması ve eski günlük korunumu release kapısına eklendi. Schema 4/günlük v2/62 araç korunur; kullanıcı yeni adayı henüz denemedi, UX puanı üretilmez.

## [docs/0.8.1] — 2026-11-08 — Physics hierarchy contracts

- Yerel/dünya fizik otoritesi, bileşik collider, yeni Rhai dünya/temas alanları, kaynakta geometri denetimi ve eski örtük sabit collider davranışının değişimi belgelendi. ADR-0021 ve native/portable kabul eklendi.

## [0.6.0-dev.2] — 2026-11-08 — Playable physics inside the hierarchy

- Karakter ve dinamik/kinematik gövde kök zorunluluğu kaldırıldı; pozlar dünya uzayında çözülüp nihai ebeveyne göre yerele yazılır. Pozitif uniform üst ölçek gerekir; bağımsız Rigidbody'ler fizik eklemi sayılmaz.
- Ayrı Rigidbody'si olmayan alt collider en yakın üst Rigidbody'nin bileşik şeklidir. Gövde boş nesnede bulunabilir. Temaslar collider ve gövde kimliklerini, gövde davranışı alt collider temaslarını alır. Eski örtük sabit alt collider için Fixed Rigidbody açıkça eklenebilir.
- Karakter sorgu yenilemesinin diğer kinematik gövdelerin hedeflerini sıfırlaması düzeltildi; düzenlenmeyen fizik pozu Rapier'den korunarak döndürülmüş gruptaki sayısal sürüklenme engellendi.
- Rhai world_position/world_rotation, actors.world_position, temas gövde metadata'sı ve davranış başına 1024 temas sınırı; runtime fizik sayaçları ve inspector bağlantı açıklaması eklendi. Geçersiz dünya collider şekli kaynak/undo değişmeden reddedilir.
- Gerçek parented Harvest Run + bileşik sensör public AI araçlarıyla oluşturulur, kazanılır, replay doğrulanır ve bağımsız GPU Player'a çıkarılır; iki backend release kapısına eklenir. Schema 4, günlük v2 ve 62 araç korunur. UX insan kabulü açık kalır.

## [docs/0.8.0] — 2026-11-08 — Editor interaction and official competitor analysis

- Kullanıcının gerçek kullanım geri bildirimi, ebeveyn/sürükleme/kamera/FPS sözleşmesi ve resmi kaynaklarla Unity/Unreal/Godot karşılaştırması kaydedildi. Süreli insan pilotu ile nitel geri bildirim ayrıldı.

## [0.6.0-dev.1] — 2026-11-08 — Hierarchy, drag/drop, navigation and presentation

- Dünya TRS dönüşümünü koruyan çoklu `reparent`, kök/ebeveyn bırakma hedefleri, bağlam menüsüyle gruplama/alt nesne/ayırma, görünürlük ve seçili dalı açma. Döngü, shear, eski revizyon ve başka belge sürüklemesi reddedilir; tek undo.
- Modeli sahneye/ebeveyne, davranışı boş behavior bileşenli nesneye sürükleme. `asset_instantiate.parent` aynı kernel üzerinden desteklenir.
- Sağ sürükleme ve tekerlek tek kamera işleminde birleşir; odak kaybında işlem iptal edilir. Gerçek egui pointer/wheel regresyonları eklendi.
- Studio ve Player çizimleri sonuna eklenen 16 ms bekleme kaldırıldı. VSync ve 0/sınırsız veya 15–1000 FPS sınırı kullanıcı profilinde ayrılır; sunum modu durumdan okunur. Çizim olmayan/minimize pencerede bekleme korunur.
- Grafit yüzeyler, mavi seçim/vurgu, küçük köşeler, daha sıkı kontroller ve çizilmiş ağaç simgeleri. İki backend native FPS/ebeveyn/tema kontrolü release kapısına eklendi. Önceki paketler, schema 4 ve günlük v2 korunur.

## [docs/0.7.5] — 2026-11-08 — Localized asset search

- Varlık türü/adı/yolu aramasının Türkçe ve ASCII davranışı, regresyon kapsamı ve açık insan kabulü güncellendi.

## [0.5.0-dev.6] — 2026-11-08 — Search the displayed asset types

- Davranış/Doku/Ses etiketlerinin İngilizce-only filtreyle bulunamaması düzeltildi. İngilizce karşılıklar korunur; Türkçe I/İ/ı ve ASCII karakter eşlemesi eklenir.
- Arama metni 256 karakterle sınırlı; boş sonuç açıklaması görünür. Gerçek egui metin girdisi hatayı eski mantıkta yeniden üretir, düzeltmede doğru satırı bulur. Kaynak sahne değişmez.
- Önceki paketler/kaynak snapshot korunur; yeni sürüm bütün release kapısından geçer. İnsan görevleri ve 8,6 üstü kabul hâlâ ayrıdır.

## [docs/0.7.4] — 2026-11-08 — Review and engine-run task checks

- 62 araç; alan indeksi seçimi, bekleyen teklif ve izole denetim sözleşmesi, kaynak güncelliği ve açık kapsam sınırları belgelendi.

## [0.5.0-dev.5] — 2026-11-08 — Inspect, partially apply and verify AI tasks

- İncelenebilir 64 alanlık teklifler, gerçek checkbox seçimi, atomik kısmi uygulama ve iptal. Başka işlemle zaten aynı değerdeki alanlar geri alma kaydına sahiplenilmez.
- Gerçek Rhai/fizik adımları ve açık beklentilerle arka plan görev denetimi; güvenli iptal ve kaynak değişince eskimiş başarı ayrımı. Açık Play, kaynak, disk ve undo korunur.
- Bağlı oturumda kurulum rehberi katlanır; görev doğrudan açılır. Yeni MCP/native ve headless widget kontrolleri release kapısına eklenir. Schema 4/günlük v2 değişmez; 0.5.0-dev.4 binary/ZIP/kaynak snapshot korunur. İnsan UX kabulü açık kalır.

## [docs/0.7.3] — 2026-11-08 — Malformed working-copy recovery

- Taslak inceleme/bırakma davranışı, v2 kurtarma sınırları ve native regresyon kanıtı güncellendi.

## [0.5.0-dev.4] — 2026-11-08 — Preserve malformed inspector drafts

- Bozuk özellik taslağının kaynak değerleri gösterilirken temiz sayılması düzeltildi; seçim/çıkış ve günlük yazımı engellenmeden kayıt korunur.
- Özellik panelinde sınırlı salt okunur inceleme, tam metni kopyalama ve açık bırakma menüsü eklendi. Menü açıkken otomatik uygulama yapılmaz.
- Eski adayda yeniden üretilen native regresyon yeni sürüm kapısına eklendi; 0.5.0-dev.3 tam kaynak/binary/ZIP kanıtı korunur.

## [docs/0.7.2] — 2026-11-08 — Asset and behavior workspace contracts

- Güncel araç sayısı 57; önizleme/başlangıç kodu, taslak v2 ve açık insan kabulü sözleşmeleri eşleştirildi.

## [0.5.0-dev.3] — 2026-11-08 — Preview, scripts and durable inspector drafts

- Gerçek model/doku önizlemesi; MCP image yanıtı, sahneyi değiştirmeyen GPU render ve büyük görünüm.
- Davranış sekmeleri, sandbox'ta çalışan üç başlangıç kodu, kod renklendirme ve doğrudan behavior bağlama.
- Nesne/grup taslaklarını koruyan günlük v2; alan bazlı çakışma, idempotent grup uygulaması ve birlikte kaydet ön denetimi.
- Yeni özelliklerin native GPU/MCP kontrolleri Vulkan/DX12 release kapısına eklendi; önceki paketler korunur. 8,6 üstü insan kabulü açık kalır.

## [docs/0.7.1] — 2026-11-08 — Isolated project creation contract

- Native/MCP yeni proje adı ayrı kök oluşturur; gerçek sonuç yolu açılış yanıtından okunur.

## [0.5.0-dev.2] — 2026-11-08 — Template source isolation

- Farklı örnekleri aynı konumda oluştururken aynı adlı kaynakların çakışması giderildi: MyGame.scene.json seçimi MyGame/game.scene.json oluşturur. Var olan klasör reddedilir; hiçbir kaynak ezilmez.
- 0.5.0-dev.1 paket/kanıtı korunur; yeni sürüm yeniden tüm release kapısına girer. UX >8,6 kabulü hâlâ ayrıdır.

## [docs/0.7.0] — 2026-11-08 — UX implementation and explicit open acceptance

- ADR-0020, UX_ACCEPTANCE_8_6 ve UX_RUN_REPORT: uygulama, makine kanıtı ve insan görevleri ayrıldı.
- Güncel aday 0.5.0-dev.1; 0.4.0-dev.2 testli tarihsel kanıtları korunur.

## [0.5.0-dev.1] — 2026-11-08 — UX development candidate

- Yerel script/bileşen çalışma kopyaları, kayıpsız proje geçişi ve ayrı sahne/kurtarma durumları.
- Başlangıç şablonları/son projeler/native seçici, dosya/drop için kaynakları koruyan bounded hazırlık ve arka plan import.
- 55 araç, adlandırılmış sahne işleri, okunabilir alan farkı ve sonraki farklı alanları koruyan üç yönlü geri alma.
- Şema tabanlı formlar, hata satırı odağı, doğal/virtual hiyerarşi, yerleşim/komutlar, üç transform gizmosu ve nested seçim düzeltmesi.
- %150–200 dar yerleşim, kontrast/animasyon tercihleri, Windows AccessKit ve yalnız-okuma UIA doğrulayıcısı.
- Ayrı UX kabulü >8,6 hedefini henüz kapatmaz; insan kullanım sonucu veya puan uydurulmaz. Makine kanıtı UX_RUN_REPORT/release kayıtlarına bağlıdır.

## [0.4.0-dev.2] — 2026-11-08 — Player HUD correction

- Son görsel kontrolde bulunan Island Relay sayaç çakışması: status alanına sabit/ekrana bağlı genişlik ve tek wrap edilen metin satırı.
- 0.4.0-dev.1 dağıtımı değişmeden korunur; güncel kaynak, executable, örnek sürümü ve kanıtlar dev.2 olarak yeniden doğrulanır.

## [0.4.0-dev.1] — 2026-11-08 — Playable development release

- Schema 4 asset katalogu, glTF/GLB/PBR/texture/script/WAV import, hash/dependency/provenance, reimport ve proje kopyalama.
- Bounded Rhai davranışı, kullanıcı verisi, olaylar, Rapier çarpışma/sensor/karakter, HUD, kazan/kaybet/restart ve deterministik replay.
- 44 sağlayıcı bağımsız araç: script oluştur/düzenle, context/query/diff, yapılandırılmış hata konumu, audit ve bağımsız oyun export.
- Sabit model/texture GPU cache, dirty instance transferi, normal/metallic/roughness, directional PCF gölge, ton eşleme ve Studio sRGB düzeltmesi.
- İçerik/behavior panelleri, karakter preset'i, grup dönüşümü/grid, asset sınırlarıyla seçim/odak ve GPU'suz egui etkileşim testleri.
- İki farklı oyun public AI araçlarıyla boş projeden oluşturulur; Vulkan/DX12, source dışı/System32-only PATH, tekrarlı export ve 1k/5k ölçüm tek release kapısına bağlanır.
- Kaynak/girdi/binary/kanıt/paket sürümü doğrulaması; yeni paketler staging'de sınanır, tarihsel dağıtımlar korunur. Formal ürün kapısı veya uzak CI kapanışı yoktur.

## [docs/0.6.0] — 2026-11-08 — Local implementation record

- Uygulanan SDK, çalışma raporu, 10 alan değerlendirme ölçeği ve 50 işin güncel kısmi durumu; gelecek tasarım ile çalışan özellikler ayrılır.

## [0.3.0-dev.1] — 2026-11-08 — Runtime development build

- Schema 3 tipli bileşenler, schema-1/2 migration/yedek/recovery.
- İzole 60 Hz runtime, Play/Pause/Step/Stop, hızlı tuş tamponu, yeniden eşlenebilir klavye/AI girdisi ve bağımsız Player.
- 29 araç; typed component/runtime komutları, source/session koruması.
- 40 Rust testi, iki backend GPU runtime ve bağımsız Player senaryosu.
- Önceki teslimatta eksik kalan VERSION/belge/paket tutarlılığı; yeni sürümlü release kapısı ve bütünlük regresyonları.
- Asset/script/physics/tam export ve her alanda 6/10 kabulü halen uygulama hedefidir.

## [docs/0.5.0] — 2026-11-08 — Unreleased

- Runtime çalışma raporu, güncel araç/kapsam, 50 iş sırası ve 10 alan kabul kriterleri; kaynak/paket sürümü eşitliği ve metadata düzeltmesi.

## [0.2.0-dev.1] — 2026-11-08 — Local Studio development build

### Added
- Gerçek GPU viewport, hiyerarşi, inspector, proje/sahne tarayıcısı, konsol, AI oturumları, profiler ve komut paleti; boyutlandırılabilir/gizlenebilir paneller ve yerel profil kaydı.
- Schema 2: proje UUID'si, parent/child, görünürlük, cube/sphere/plane/empty, alt ağaç kopyalama/silme; paylaşılan seçim ve undo/redo.
- Studio'dan bağımsız MCP stdio köprüsü ve yerel named pipe; birden fazla istemci ve yeniden bağlanma; 19 araç, proje/revizyon koruması ve canlı işlem tekrar önleme.
- Atomik kayıt, disk çakışması kontrolü, schema-1 yedeği ve orijinali değiştirmeyen kurtarma dosyası.
- 27 Rust testi; Vulkan/DX12 gerçek GPU, iki istemci, bağlantı kesilmesi, 20 resize ve zorla kapatıp kurtarma testleri.

### Fixed
- Önizleme iptalinde GPU geometri önbelleği; renk widget'ının boşta yuvarlama kaynaklı mutasyonu; hızlı gizmo sürüklemesi; gömülü Türkçe yazı tipleri.

### Limitations
- D1 kısmen uygulanmıştır. Genel ECS/bileşen eklentileri, tam docking, döndürme/ölçek gizmosu, kalıcı işlem günlüğü, rol bazlı yetki, Play/runtime, asset import, PBR/gölge, fizik/ses/animasyon ve oyun export'u henüz yoktur. Formal kapı veya yeni Git etiketi kapatılmadı.

## [docs/0.4.0] — 2026-11-08 — Unreleased

- Studio uygulama kararı, canlı araç sözleşmesi, gerçek çalışma raporu, mevcut kapsam ve test izleri güncellendi. M1 kanıtları ve binary'si korundu; kişi ataması yapılmadı.

## [0.1.0-dev.1] — 2026-11-08 — Local development build

### Added
- Bağımsız Rust workspace: torutgen-core, torutgen-render, torutgen-studio.
- Native Windows penceresi, indexed GPU 3B küp, WGSL ışıklandırma, depth, kamera ve grid.
- Sağlayıcı bağımsız MCP stdio: canlı sahne sorgu/düzenleme, dry-run, revision, undo/redo, save ve gerçek GPU PNG görüntüsü.
- Rust testleri ve gerçek pencere/GPU/MCP smoke akışı; çalışma kanıtları M1_RUN_REPORT içinde.

### Limitations
- Tam oyun runtime'ı, gelişmiş editör, fizik, ses, asset pipeline ve export yok. M0/M1 formal kapanışı ve GitHub yayını yapılmadı.

## [docs/0.3.0] — 2026-11-08 — Unreleased

### Changed
- Profesyonel motor kapsamı D1 Studio/AI zemini, D2 oyun geliştirme çekirdeği, D3 üretim alpha'sı ve D4 beta/1.0 teslimatlarına bağlandı.
- AI bağlantısı/görüntü/sağlayıcı bağımsızlığı ve temel Studio recovery/çoklu seçim öne alındı; PBR/gölge M5, scripting M4, animasyon M6 olarak planlandı.
- PRD-AI-019 kalıcı yeniden bağlantı ve PRD-AI-020 uçtan uca AI geliştirme/build gereksinimleri eklendi; PRD/CSV/test/backlog eşlendi.
- Bu kapsam güncellemesinde uygulama kodu veya engine binary'si değiştirilmedi; yeni kabul testleri plan durumundadır.

## [docs/0.2.0] — 2026-11-08 — Unreleased

### Changed
- Kullanıcının AI-first ve çoklu dış ajan hedefi, M1 başlangıç yetkisi ve sağlayıcı bağımsız bağlantı belgelendi.
- İlk çalışan yerel motor ile planlanan ürün kapsamı ayrıldı; ilk bundle değişmedi.

## [Unreleased] — Engine roadmap

### Planned
- Runtime, gelişmiş editör, asset/export ve tam AI protokolü; PRD'nin tamamı henüz teslimat değildir.

## [docs/0.1.1] — Unreleased

### Fixed
- M0 tasarım kabulü ile M1 renderer / M2 Core test kanıtlarının ayrımı; ilk motor kodu sıralamasındaki döngü giderildi.
- PRD, matris, test ve backlog ilişkilerinin iki yönlü doğrulanması; CSV hata raporları ve bağımlılık kontrolleri.
- Belge doğrulayıcısının negatif regresyon testleri docs CI akışına eklendi.
- Başlangıç işlerinin bağımlılıkları ve tahminlerin taslak niteliği netleştirildi; insan ataması yapılmadı.

Bu sürüm yerel çalışma değişikliğidir; yeni Git etiketi veya motor release'i oluşturulmadı.

## [docs/0.1.0] — 2026-11-07

### Added
- TÖRÜTGEN ürün vizyonu ve ilk PRD baz çizgisi (review bekliyor).
- Teknik mimari tasarımı, protokoller, veri formatı, test/tehdit modeli ve yayın yönetimi.
- Uçtan uca gereksinim matrisi, başlangıç backlog'u, risk ve kontrol listeleri.
- Private GitHub repository başlatma talimatları, yönetim şablonları ve ilk Git etiketi.

### Known limitations
- Motor ürün sürümü **0.0.0**; çalışma, test, güvenlik ve performans iddiaları yok.
- GitHub uzak deposu ve sunucu tarafındaki ayarlar yerel paketle oluşturulamaz; ayrıca doğrulanmalıdır.
