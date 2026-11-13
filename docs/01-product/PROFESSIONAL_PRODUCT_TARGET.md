# TÖRÜTGEN — profesyonel ürün hedefi ve teslimatlar

**Tarih:** 08.11.2026. **Durum:** Kullanıcının kapsamlı, profesyonel oyun motoru talebine göre güncellenmiş ürün planı. Aşağıdakiler teslim edilmiş özellik listesi değildir. Kaynak 0.5.0-dev.2 UX adayı, önceki testli UX adayı 0.5.0-dev.1 düzeyindedir; gerçek alt kapsam PLAYABLE_RUN_REPORT ve UX_RUN_REPORT içindedir. 8,6 UX kabulü ayrıca izlenir.

## Ürün tanımı

TÖRÜTGEN, dış AI ajanlarının gerçek bir oyun projesini tasarlayabildiği, içerik ve oyun davranışını değiştirebildiği, çalıştırıp inceleyebildiği ve bağımsız oyun paketi üretebildiği kapsamlı bir Rust oyun motorudur. İnsan için profesyonel Studio bulunur. Codex, Claude ve başka istemciler aynı motor araçlarına bağlanır; özel bir modele bağlı kalınmaz.

Küp demosu yalnız GPU/pencere/araç bağlantısının ilk kanıtıdır. Profesyonel ürün kabulü, bir özelliğin menüde görünmesine veya bir araç adının listelenmesine dayanmaz; gerçek oyun projesi, hata senaryosu ve bağımsız build üzerinden yapılır.

## Temel ürün kapsamı

| Alan | Hedeflenen profesyonel kapsam | Gereksinim bağları |
|---|---|---|
| Studio | Yerleştirilebilir paneller, viewport, hierarchy, inspector, asset browser, çoklu seçim, transform gizmo, kısayollar, komut paleti, console, profiler, proje aç/kaydet/kurtar | PRD-EDT-001–010, PRD-ENG-006 |
| Sahne çekirdeği | Genel entity/component modeli, UUID, ebeveyn-çocuk dönüşümleri, typed references, sahne sorguları, prefab/tekrar kullanılabilir yapılar, atomik değişiklikler ve ortak undo | PRD-SCN-001–012 |
| Render | Gerçek mesh/texture/material, PBR, yönlü ışık/gölge, ton eşleme, kamera, instancing/culling, shader cache ve ölçüm noktaları | PRD-REN-001–006 |
| Oyun runtime'ı | Editörden ayrı play world, Play/Pause/Step/Stop, fixed tick, input mapping, oyun durumları, değiştirilebilir fizik, collider/rigid body, ses ve animasyon | PRD-RNT-001–008 |
| Oyun mantığı | Kullanıcının ve AI'ın ekleyip düzenleyebileceği davranışlar; dokümante runtime API, kod doğrulama/çalıştırma ve izole script yürütme | PRD-RNT-003/007, PRD-SDK-001/002/005 |
| Varlık hattı | Başlangıç 3B formatı, texture/ses import, referans takibi, metadata, yeniden import/cache, eksik varlık tanısı ve provenance | PRD-AST-001–008 |
| AI geliştirme ortamı | Açık Studio'ya yeniden bağlanma, tam araç keşfi, scene/asset/behavior işlemleri, görüntü, playtest, hata/log inceleme, build ve doğrulama | PRD-AI-001–020 |
| Dağıtım ve kalite | Editörden bağımsız Windows oyun paketi, manifest/hash, debug/release ayrımı, test/benchmark, recovery, şema migration ve SDK uyumluluğu | PRD-EXP-001–006, PRD-OPS-001–008, PRD-SDK-003 |

Fizik/animasyon/scripting/GUI kütüphanesi seçimleri ayrıca teknik karara bağlanır. Bu tablo hazır tam oyun motoruna geçme, lisans değiştirme veya kullanıcı adına dış servis kullanma kararı değildir. Çok oyunculu, konsol, gelişmiş terrain/streaming ve ileri render teknikleri ayrıca ürün/teknik değerlendirme gerektirir; temel profesyonel iş akışının yerine geçmez.

## Ürün teslimatları

Teknik M0–M8 kapıları korunur; kullanıcıya gösterilecek sonuçlar aşağıdaki bütünlerdir. Her teslimatta AI ve insan aynı Core üzerinden çalışır.

### D1 — Studio ve AI çalışma zemini (M2–M3)

Profesyonel panel düzeni, hierarchy/inspector/gizmo, genel sahne bileşenleri, çoklu seçim, kayıt ve recovery; açık motora bağlanan bağımsız ajan köprüsü. Ajan bağlantısı kapanıp yeniden açıldığında Studio ve projenin durumu korunur. Ajan işlem yaptığında insan aynı değişikliği görür ve geri alabilir.

**Demo kabulü:** Bir örnek sahneyi Studio ve dış istemci sırayla düzenler; hiyerarşi ve çoklu nesne işlemleri, yeniden bağlanma, undo ve çökme/kayıt kurtarma kanıtlanır. Boş paneller ve yalnız buton yerleştirmek kabul değildir.

### D2 — Oynanabilir oyun geliştirme çekirdeği (M4–M5)

Oyun döngüsü, Play/Stop izolasyonu, input, davranış API'si/script yürütme, model/texture import, PBR/temel gölge, collider/fizik ve ses; bağımsız Windows build. AI yalnız nesne yerleştirmez, oyun davranışını da düzenler ve test eder.

**Demo kabulü:** İçe aktarılmış varlıklar kullanan, kontrol edilebilir karakter, çarpışma, ses ve en az bir kazanma/kaybetme kuralı olan örnek oyun hazırlanır. Ajan Play başlatır, sonucu/logları inceler, davranış hatasını düzeltir ve editör süreci olmadan çalışan Windows oyun paketi üretir. Her alt yetenek kendi PRD testiyle de doğrulanır.

### D3 — Üretim alpha'sı (M6)

Skeletal animation ve state geçişleri; daha kapsamlı asset/scene araçları, recovery ve hata ayıklama; gerçek kullanıcı akışları ve dış AI istemcileriyle değerlendirme. İşin bitmiş sayılması, demo oyunun sürekli daha fazla küp göstermesine dayanmaz; farklı içerik ve davranışlardan oluşan projelerle sınanır.

**Demo kabulü:** En az bir animasyonlu karakter akışı, kayıt/yeniden açma, asset yeniden import, AI ile hata düzeltme ve bağımsız build aynı projede çalışır. AI-30 görev bankası ve kullanıcı pilotu raporlanır.

### D4 — Beta ve 1.0 olgunluğu (M7–M8)

Prefab, plugin/SDK uyumluluğu, migration, gelişmiş render profilleri, erişilebilirlik, belgeler, uzun süreli performans ve platform testleri. 1.0 kararı kararlı API, veri koruma, dağıtım ve destek sorumluluğuyla verilir.

## AI birincilliğinin kabulü

- Önce editöre özellik ekleyip AI araçlarını belirsiz bir geleceğe bırakmak kabul edilmez. Kullanıcıya açılan scene/asset/runtime/build işlemi için aynı teslimatta typed tool karşılığı veya açık, izlenen eksik kaydı bulunur. Kritik yol üzerinde UI-only işlem varken AI uçtan uca teslimatı geçmez.
- Çekirdek projeyi yönetir; AI sağlayıcısı oturum kimliği veya projeye sahiplik getirmez. Yeniden bağlantı, desteklenen komut şemaları ve hata sonuçları test edilir.
- Normal proje içi işlemler için sürekli diyalog açılmaz. Revision, undo ve doğrulama, uzun ajan görevlerinin tutarlı çalışmasını sağlar. Sonsuz bellek/hesaplama garantisi verilmez; kaynak limitleri ölçülerek geliştirilir.

## Sonraki uygulama paketi

**D1 tek ürün hedefidir:** Studio kabuğu + genel sahne modeli + kalıcı ajan bağlantısı + kayıt/kurtarma. Alt görevler küçük PR'lara ayrılabilir; kullanıcıya yalnız bağlantı soketi veya tek panel gösterilip D1 tamamlandı denmez. Teknik işler, demo ve kabul kanıtı aynı teslimat altında takip edilir. Ekip/kapasite verisi olmadan tarih verilmez; kimse bu güncellemede sorumlu atanmaz.
