# TÖRÜTGEN — Product Requirements Document (PRD)

| Alan | Değer |
|---|---|
| Belge ID | TRG-PRD-001 |
| Revizyon | 0.6.0 — **Review Required / Taslak** |
| Tarih | 08.11.2026 |
| Ürün | TÖRÜTGEN — bağımsız AI-native oyun motoru |
| Ürün sahibi | **Atanacak / onaylanacak** (proje sponsoru: repo sahibi) |
| Hedef okur | Kurucu, ürün yöneticisi, engine, AI, rendering, editor, güvenlik, QA, tasarım, hukuk |
| Sınıflandırma | Private / Confidential |
| Durum | 0.4.0-dev.2 oynanabilir Windows dilimi; D1/D2 kısmi, tam ürün/genel dağıtım yok |
| Kanonik sürüm | Repo `main`, bu belge revizyonu ve bağlı ADR kararları |

## 1. Executive summary

**08.11.2026 kullanıcı yönlendirmesi:** Oyun geliştirmeyi AI ajanının yürütmesi ürünün birincil kullanım biçimidir. Codex, Claude ve başka dış ajanlar ortak, genişletilebilir araç sözleşmesine bağlanır; özel bir AI modeli ürünün zorunlu parçası değildir. İnsan editörü gözlem ve müdahale sağlar. Normal sahne düzenlemeleri kullanıcının yetkilendirdiği oturumda kesintisiz yürüyebilir; platform kaynakları ve desteklenen araç kapsamı gerçek sınırları belirler. Başlangıç uygulaması ve M0 istisnası ADR-0015'te kayıtlıdır.

**TÖRÜTGEN**, 3B öncelikli ama uzun vadede 2B dâhil genel amaçlı bir **bağımsız oyun motoru ve geliştirme stüdyosu**dur. Ayırt edici farkı, yapay zekâların sahneleri ve oyun kurallarını insanın kullandığı aynı **tipli, izinli, işlem tabanlı, denetlenebilir ve geri alınabilir** araçlar üzerinden kurabilmesidir. AI, kendi başına oyunun gizli kaynaklarına veya kullanıcının işletim sistemine sınırsız erişmez. Kullanıcı gerektiğinde AI olmadan tam editör iş akışını yürütür.

Bu PRD **kod** değil ürün sözleşmesidir. Gereksinimlerin tamamı yapılmış gibi sunulmaz. Kabul gerektiren metrikler, plan ve tasarım kararları doğrulama süreçleriyle kesinleştirilmelidir. ‘AI bir prompt ile AAA oyun oluşturur’ iddiası verilmez.

**Temel vaat:** İnsan ve AI aynı sahne veri modeline dokunur; yapılan her değişiklik görüntülenebilir, validasyon sonrası atomik uygulanabilir, tekrar edilebilir, test edilebilir ve geri döndürülebilir. Kaydedilen proje, AI sağlayıcısı bağımsızdır.

## 2. Problem tanımı ve neden şimdi

Geleneksel üretken-AI iş akışlarında model kaynak dosyalarda bağlamı tam görmeden değişiklik yapabilir: isimle nesne hedefleme, sessiz bağımlılık bozulmaları, tutarsız varlık referansları, proje üzerinde yetkisiz mutasyon, geri alma yetersizliği ve güvenli test eksikliği görülebilir. Editörler çoğunlukla insan arayüzü birincil olacak şekilde tasarlandığı için AI ajanlarının hedefi doğrulaması, kapsam seçmesi ve değişiklik sonucunu kanıtlaması zorlaşır.

TÖRÜTGEN bu sorunu ‘modeli daha güçlü yaparak’ değil, **motorun mimarisini AI için araç-odaklı** kurarak çözer: komut bus'ı + eşzamanlılık/revision kontrolü + yetki katmanı + açık dokümante edilmiş sahne şeması + test ve gözlemlenebilirlik. İşlemler insan için de daha güvenilir olur.

### 2.1 Doğrulanmamış varsayımlar

- Geliştiriciler kod üretiminden çok güvenilir, hedeflenmiş editör otomasyonuna ödeme/tercih değeri biçebilir. **Araştırma hipotezi**.
- Küçük ekiplerde GUI/agent çift yönlü uyumluluk değer yaratır. **Test edilmeli**.
- Windows üzerinde dar bir 3B vertical slice başarılı ilk teknik hedef olabilir. **Fizibilite ve ölçüm gerektirir**.
- Mevcut motorlara kıyasla özellik zenginliğinde ilk yıllarda dezavantaj olabilir. **Risk olarak ele alınır**.

## 3. Ürün vizyonu, strateji ve karar ilkeleri

**Vizyon:** Bir yaratıcı niyetin, güvenilir araç operasyonları üzerinden çalışan bir oyuna dönüştürülebildiği; insanın yönettiği, AI'nın hızlandırdığı, sağlayıcı bağımsız oyun üretim platformu.

**Stratejik ilkeler:**

1. **Native-AI, AI-dependent değil:** Çekirdek motor ve editör AI aboneliği olmadan da eksiksiz temel işlevini yürütür.
2. **Mutasyonlar sözleşmelidir:** Her araç çağrısı şema, izin, revision, etki ve geri alma politikası taşır.
3. **Önce doğruluk, sonra üretim hızı:** Kötü bir komut sessizce uygulanmak yerine anlaşılır şekilde reddedilir.
4. **İnsan otoritesi:** Silme, internet, ücretli servise veri gönderimi ve dışa yayın gibi sınırlar varsayılan olarak onaya bağlıdır.
5. **Bağımsız motor:** Unity, Unreal, Godot veya Bevy'nin üzerine takılan editör değil; Rust içinde kendi motor katmanları. Grafik sürücüsü, pencereleme ve matematik için düşük seviye kütüphane kullanımı bu ilkeyi ihlal etmez.
6. **Veri taşınabilirliği:** Kapalı sağlayıcı kilidi yerine açıklanmış proje şemaları, migration, manifest ve export yolları.
7. **Kanıtlanabilir kalite:** Ekran görüntüsü, deterministik replay, test/benchmark ve geri alma beklentisi.
8. **Güvenli dağıtım:** Yanlış lisanslı AI asset'i veya gizli anahtar bir oyuncu paketine sızmamalı.

## 4. Ürün kapsamı ve sınırları

### 4.1 İlk sürümde gerçekleştirilecek dikey kesit (M1–M3)

M1 GPU/pencere doğrulamasından sonra M2–M3, D1 Studio ve AI çalışma zeminini teslim eder: genel sahne/bileşen/hiyerarşi, viewport/inspector/gizmo ve asset browser temeli, çoklu seçim/komut paleti, kayıt/kurtarma ve açık projeye yeniden bağlanan dış AI köprüsü. İnsan ve ajan aynı tipli komutlarla çalışır; mutasyon yüzeyi eşliği, dry-run/diff, revision, atomiklik ve undo doğrulanır. Oyun runtime'ı M4'te gelir; D1 yalnız küçük bir küp görüntüleyici olarak kabul edilmez.

### 4.2 İlk oynanabilir teknik alpha (M4–M6)

Editörden bağımsız oyun runtime'ı, input ve davranış/script API'si; kontrollü model/texture/ses import, PBR/temel gölge, fizik/ses ve Windows export M4–M5 hedefidir. M6 animasyon ve üretim alpha değerlendirmesini ekler. Dış AI istemcisi sahne yanında oyun davranışını da düzenleyip Play/test/log/build araçlarını kullanır. Gerçek imported assets ve oyun kuralları içeren örnek oyun uçtan uca kabul kanıtıdır; motorun destekleyebileceği oyunların kapsamını bu örnek oyun belirlemez. Engine API ve kurulum belgelenir. **Alpha kalitesi, ticari üretim uyumluluğu garanti etmez.**

### 4.3 Beta/1.0'a kadar hedeflenenler

Kararlı şema migration, genişletilebilir materyaller, güvenli eklentiler, performans ve crash telemetrisi (opt-in), platform test matrisi, en az bir 2B örnek akış (kapsam kararına bağlı) ve 1.0 uyumluluk politikasının onaylanması. Kesin içerik exit gate'ten önce sabitlenir.

### 4.4 Başlangıçta açıkça kapsam dışı

- AAA fotogerçekçilik, Nanite/Lumen eşdeğeri render, film kalitesinde otomatik asset üretimi.
- Tek prompt ile tam, test edilmiş, telif açısından kusursuz ticari oyun iddiası.
- Çok oyunculu ağ kodu, MMO sunucu altyapısı, kapsamlı çevrimiçi servisler.
- Konsol sertifikasyonları, mobil mağaza dağıtımı, web export için resmi vaat.
- Unreal/Unity/Godot proje formatlarını yüzde yüz içe aktarma.
- Üçüncü taraf AI sağlayıcısının maliyet/erişilebilirliğini garanti etme.
- Harita tabanlı büyük strateji oyunu motoruna dönüşme; bu **örnek uygulama** olabilir, motorun tek nişi değildir.

### 4.5 Profesyonel ürün bütünlüğü — 08.11.2026 yönlendirmesi

Kullanıcının profesyonel motor talebiyle küçük teknik adımlar ürünün toplam kapsamı olarak sunulmaz. [PROFESSIONAL_PRODUCT_TARGET.md](PROFESSIONAL_PRODUCT_TARGET.md) kapsamı ve D1–D4 ürün teslimatlarını açıklar. Profesyonel Studio ve genel sahne çekirdeği M2–M3; dış AI'ın birincil çalışma bağlantısı M3; davranış/script temeli M4; PBR/gölge, asset/fizik/ses ve bağımsız Windows build M5; animasyon ve üretim alpha değerlendirmesi M6 hedefidir. Bunlar uygulanmış özellik iddiası değildir.

Öncelikler, kapılar ve yeni kalıcı bağlantı/uçtan uca geliştirme gereksinimleri [ADR-0016](../05-governance/ADR-0016_PROFESSIONAL_PRODUCT_SCOPE.md) ile kaydedilir. Modeller motorun özel bağımlılığı hâline gelmez; normal proje içi çalışma sürekli kullanıcı onayıyla kesilmez. Ayrı beta/1.0 kapıları güvenilirlik ve uyumluluğu tamamlar.

## 5. Hedef kullanıcılar ve durumları

| Persona | Motivasyon | Temel engel | İlk sağlanacak sonuç |
|---|---|---|---|
| Bağımsız oyun geliştirici | Hızlı ama kontrollü prototip | Tekrar eden editör işi / teknik yük | Sahne ve prototip üretim süresini düşürme |
| Teknik olmayan oyun tasarımcısı | Niyetiyle dünya tasarlamak | Editor API ve kod karmaşıklığı | Önizlenebilir AI işlemleri, güvenli değişiklik |
| Teknik sanatçı / içerik üreticisi | Varlık ve sahne tutarlılığı | Import, lisans ve sürüm kaybı | Provenance, deterministik asset iş akışı |
| AI ajanı (sistem aktörü) | Sahne manipülasyonu ve test | Kırılgan API, kontrolsüz yazma | Yetki kontrollü komut şemaları |
| Motor/eklenti geliştiricisi | Özelleştirme, uzantı | Belirsiz ABI ve sürümleme | Dokümante SDK, test/uyumluluk matrisi |
| QA/Release yöneticisi | Tekrarlanabilir teslimat | Ortama göre değişen davranış | Replay, regression, manifest ve release gates |

Kullanıcı araştırması yapılana kadar bu personlar **hipotezdir**. Ayrıntı: `PERSONAS_AND_JOURNEYS.md`.

## 6. Jobs to be done ve örnek kullanıcı hikâyeleri

- **JTBD-01:** Yeni bir projeye başlarken, karmaşık kurulum gerektirmeden oynanabilir küçük bir sahne elde etmek istiyorum.
- **JTBD-02:** AI'ya ‘10 ev oluştur, bir sokağa hizala’ dediğimde tüm uygulanacak değişiklikleri önceden görmek ve gerekirse tek tuşla geri almak istiyorum.
- **JTBD-03:** AI bir varlığı yanlış seçtiğinde, kimlik tabanlı hedefleme/revision ile eski hedeflerin değişmesini önlemek istiyorum.
- **JTBD-04:** Bulut sağlayıcı veya internet kesilse bile projeyi açıp düzenleyebilmek istiyorum.
- **JTBD-05:** Projeyi export ettiğimde hangi assetlerin izinli olduğunu ve hangi build'den üretildiğini izleyebilmek istiyorum.
- **JTBD-06:** Takım/CI içinde aynı komut dizisini tekrar çalıştırıp değişikliklerin beklenen sonucu verdiğini görebilmek istiyorum.

## 7. Kullanıcı yolculukları / ana akışlar

### FLOW-A: AI olmadan ilk proje

Kur → Yeni proje → Örnek sahne → Viewport gezintisi → Nesne oluştur → Inspector düzenle → Undo → Kaydet → Yeniden aç → Play (M4 sonrası). **Başarı:** İnternet yokken hatasız temel editör işlemleri.

### FLOW-B: Doğal dilden değişiklik teklifi

İstek → Ajan görev planı → Yetki/kapsam/maliyet görünürlüğü → Araç dry-run → Semantik diff + tahmini yan etki → Kullanıcı onayı → Atomik apply → Render ve test snapshot → Sonuç & audit → Undo / seçmeli geri alma. **Güvenlik:** Kullanıcı onayı olmadığında dış erişim/silme yapılmaz.

### FLOW-C: Çakışan editör/ajan değişikliği

Ajan revision `r12` okur → kullanıcı `r13`e geçer → ajan eski revision ile apply gönderir → komut reddedilir, çatışma diff'i döner → ajan refresh ve yeni teklif üretir → kullanıcı karar verir. **Başarı:** Sessiz lost update yok.

### FLOW-D: Asset üretme / içe aktarma

Asset kaynağı ve kullanım hakkı → importer doğrulaması → hash & provenance → sahneye öneri yerleşim → onay → yerel cache → build kapsam kontrolü. **Başarı:** Bilinmeyen lisanslı içerik export’a sessizce giremez.

### FLOW-E: Yayın

Milestone tamam → kalite/performans/güvenlik/uyum matrisleri → release candidate → imzalı/sürümlü artifact → smoke test → onay → dağıtım → geri alma planı. **Başarı:** Sürüm ve kaynağı izlenebilir çıktı.

## 8. Özellik öncelikleri ve anlamı

- **P0:** İlk teknik ürünün/temel güvenlik kontrolünün vazgeçilmez gereksinimi.
- **P1:** Alpha/beta'ya kadar hedeflenen önemli kalite/özellik; her milestone çıkışı yeniden planlanır.
- **P2:** İleri yol haritası, bütçe ve kullanıcı verisine göre ertelenebilir.
- **M0–M8:** Uygulama fazları ve çıkış kapıları; kesin takvim **değil**.

> Aşağıdaki ID'ler kalıcıdır. Kapatılan ID tekrar kullanılmaz. Kabul kriterleri ilk uygulamadan önce test senaryosu (`TC-…`) ile detaylandırılır. `TRACEABILITY_MATRIX.csv` tekil izleme kaynağıdır.

## 9. Fonksiyonel gereksinimler ve kabul kriterleri

### Çekirdek altyapı (ENG) — 8 gereksinim

| ID | Gereksinim | Öncelik | Gate | Doğrulanabilir kabul |
|---|---|---|---|---|
| **PRD-ENG-001** | Motor çalışma zamanı ve stüdyo çekirdeği kendi sahip olduğumuz açık modüllere ayrılır; başka tam oyun motoruna bağımlı değildir. | P0 | M1 | Bağımlılık envanteri hiçbir tam oyun motoru içermediğini ve bütün modül sınırlarını gösterir. |
| **PRD-ENG-002** | 3B çizim altyapısı düşük seviyeli GPU API üzerinde kendi render aşamalarını yönetir. | P0 | M1 | Bir 3B nesne, kamera ve derinlik tamponu referans PC'de görüntülenir; profiler kaydı alınır. |
| **PRD-ENG-003** | Hata durumları tipli hata kodları ve makinece okunabilir tanımlarla döner. | P0 | M2 | Hatalı beş işlem tutarlı kod ve geri alınabilir sonuç üretir. |
| **PRD-ENG-004** | Motor çalışma zamanı, editör ve AI köprüsü süreç/bağımlılık sınırlarıyla ayrılır. | P0 | M2 | Editör kapalıyken runtime ve komut testleri yürütülebilir. |
| **PRD-ENG-005** | Çekirdek sahne işlemleri test edilebilir, deterministik sonuç verir. | P0 | M2 | Aynı başlangıç durumu ve komut dizisi aynı kanonik sahne özeti üretir. |
| **PRD-ENG-006** | Çökmeler güvenli kapanır ve kaydedilmemiş durumun kurtarılması için journal bulunur. | P0 | M2 | Zorla kapatma testinde son geçerli kayıt geri getirilebilir; bozulma raporu gösterilir. |
| **PRD-ENG-007** | Debug ve release yapılandırmaları açıkça ayrılır. | P0 | M5 | Sürüm manifesti yapı tipi ve derleme kimliği gösterir. |
| **PRD-ENG-008** | Editör AI servisleri kapalıyken normal kullanımda işlevini sürdürür. | P0 | M3 | Ağ tamamen kesik halde sahne oluşturma, düzenleme ve kaydetme başarılıdır. |

### Sahne ve veri (SCN) — 12 gereksinim

| ID | Gereksinim | Öncelik | Gate | Doğrulanabilir kabul |
|---|---|---|---|---|
| **PRD-SCN-001** | Her sahne varlığı benzersiz kalıcı kimlik taşır; isim değişse de referans bozulmaz. | P0 | M2 | Yeniden adlandırma ve kayıt/yeniden açma sonrası kimlikler aynıdır. |
| **PRD-SCN-002** | Hiyerarşik dönüşümler ve ebeveyn-çocuk ilişkileri güvenli biçimde düzenlenir. | P0 | M2 | Döngü ve eksik ebeveyn referansı reddedilir; sahne değişmez. |
| **PRD-SCN-003** | Nesne oluşturma, silme, çoğaltma ve taşıma işlem geçmişine kaydedilir. | P0 | M2 | Bu dört işlem tek tek geri alınır ve yeniden uygulanır. |
| **PRD-SCN-004** | Birden fazla düzenleme atomik komut grubu halinde çalıştırılabilir. | P0 | M2 | Grubun 2. adımı hata verdiğinde bütün işlem geri alınır. |
| **PRD-SCN-005** | Sahne ve proje dosyaları versioned schema taşır. | P0 | M2 | Bilinmeyen ana şema sürümü açıklayıcı hata ile açılmaz ve değiştirilmez. |
| **PRD-SCN-006** | Bir sahne açılıp kaydedildiğinde bilgi kaybı olmadan serialize edilir. | P0 | M2 | Altın dosya round-trip testlerinde semantik eşdeğerlik korunur. |
| **PRD-SCN-007** | Bağımsız yazıcılar arasında revision çatışmaları kontrol edilir. | P0 | M3 | Eskimiş revision ile mutasyon reddedilir; diff sunulur. |
| **PRD-SCN-008** | Varlık ve bileşenler tipli özellikler ve şema doğrulaması taşır. | P0 | M2 | Bozuk değerler konum, ölçek, asset ve referans bazında reddedilir. |
| **PRD-SCN-009** | Geri al/yeniden yap geçmişi editör ve AI için aynıdır. | P0 | M3 | AI değişikliği insan arayüzünden, insan değişikliği komut API'sinden geri alınabilir. |
| **PRD-SCN-010** | Büyük sahneler için yükleme ve bellek maliyeti ölçülür. | P1 | M6 | Referans 5.000 varlık veri seti her sürümde benchmark edilir. |
| **PRD-SCN-011** | Sahne alt-bölümleme, prefab benzeri tekrar kullanılabilir yapılar desteklenir. | P1 | M7 | Prefab değişikliği açık kurallarla 3 örnek nesneye uygulanabilir. |
| **PRD-SCN-012** | Sahne değişiklikleri insanın okuyabileceği semantik diff şeklinde sunulur. | P0 | M3 | AI işlemi öncesi eklenen/değişen/silinen nesneler kimlik bazında gösterilir. |

### Editör (EDT) — 11 gereksinim

| ID | Gereksinim | Öncelik | Gate | Doğrulanabilir kabul |
|---|---|---|---|---|
| **PRD-EDT-001** | Stüdyo viewport, hiyerarşi, inspector, varlık tarayıcısı, konsol ve AI paneli içerir. | P0 | M3 | Paneller açılıp kapatılır; yerleşim proje dışı profil dosyasına kaydedilir. |
| **PRD-EDT-002** | Viewport seçme, kamera gezinme ve gizmo ile dönüşüm sağlar. | P0 | M3 | Klavye ve fare ile 10 örnek nesne seçilir, taşınır, döndürülür, ölçeklenir. |
| **PRD-EDT-003** | Özellik paneli tipli alanları doğrulama mesajlarıyla düzenler. | P0 | M3 | Geçersiz alan engellenir; başarılı değişiklik undo'ya girer. |
| **PRD-EDT-004** | Yeni proje, aç, kaydet, farklı kaydet iş akışları vardır. | P0 | M3 | Yeni→kaydet→kapat→aç döngüsü örnek projede kayıpsız tamamlanır. |
| **PRD-EDT-005** | Hata, uyarı ve çıktı penceresi yapılandırılmış loglara bağlantı verir. | P0 | M3 | Bir komut hatası kaynak, ID ve kurtarma önerisiyle görüntülenir. |
| **PRD-EDT-006** | Çökme-kurtarma / otomatik kaydetme kullanıcı onaylı politikayla çalışır. | P0 | M3 | Kurtarılmış sürüm orijinalin üzerine izin olmadan yazılmaz. |
| **PRD-EDT-007** | Klavye kısayolları, komut paleti ve arama ile erişim sağlanır. | P1 | M3 | En sık kullanılan 15 komut klavyeyle çağrılabilir. |
| **PRD-EDT-008** | Editör işlevleri klavye odağı ve ekran okuyucu için erişilebilir etiket taşır. | P1 | M7 | Panel ve temel formlar klavye ile kullanılabilir; odak kaybı test edilmiştir. |
| **PRD-EDT-009** | Çoklu seçim, toplu özellik değişikliği ve kilitleme desteklenir. | P0 | M3 | 10 nesnede toplu değer düzenleme tek işlem olarak geri alınır. |
| **PRD-EDT-010** | Düzenleyici işlem önizlemesi ve apply/cancel sağlar. | P0 | M3 | İptal edilen önizleme kanonik sahne durumunu değiştirmez. |
| **PRD-EDT-011** | Temalar, yoğunluk ve panel düzenleri kullanıcı profili düzeyindedir. | P2 | M8 | İki tema ve üç kayıtlı düzen arasında proje dosyası değişmeden geçilir. |

### AI ajan/komut (AI) — 20 gereksinim

| ID | Gereksinim | Öncelik | Gate | Doğrulanabilir kabul |
|---|---|---|---|---|
| **PRD-AI-001** | İnsan UI ve AI ajanı aynı doğrulanmış komut altyapısını kullanır. | P0 | M3 | Editörde sunulan mutasyonlar araç keşfinde bulunur; aynı işlem UI ve agent üzerinden aynı kanonik sonuç ve audit kaydı üretir. |
| **PRD-AI-002** | Ajanlar ancak ilan edilmiş, şemalı araçları çağırabilir. | P0 | M3 | Liste dışı komutlar motor durumuna dokunmadan reddedilir. |
| **PRD-AI-003** | Komut öncesi dry-run ve semantik diff üretilebilir. | P0 | M3 | Bir görev için önizleme ve sonuç diff'leri karşılaştırılabilir. |
| **PRD-AI-004** | Yüksek riskli ve dış etkili işlemler açık kullanıcı onayı gerektirir. | P0 | M3 | İzinsiz silme/dış ağ/ücretli servis çağrısı güvenli biçimde reddedilir. |
| **PRD-AI-005** | Ajan komutları işlem kimliği, revision ve idempotency key taşır. | P0 | M3 | Tekrarlanan aynı idempotency anahtarı ikinci mutasyon üretmez. |
| **PRD-AI-006** | Araç çağrıları allowlist izinlerine, proje kapsamına ve kota bütçesine tabidir. | P0 | M3 | Read-only rolüne verilen yazma talebi reddedilir; maliyet sınırı aşılmaz. |
| **PRD-AI-007** | İlerleme, hata, değişiklik ve kullanıcı kararı kayıt altına alınır. | P0 | M3 | Her onaylı ajan görevinin izlenebilir olay zinciri vardır. |
| **PRD-AI-008** | Ajan bağlantısı iptal edilebilir, zaman aşımı/başarısızlık güvenle işlenir. | P0 | M3 | İptal sonrası devam eden yan etkili değişiklik yapılmaz. |
| **PRD-AI-009** | En az bir dış AI istemcisi standart araç bağlantısıyla canlı motor üzerinde geliştirme yapabilir. | P0 | M3 | Dış istemci nesne yerleşimi, hiyerarşi düzenleme ve sahne doğrulama görevlerini motor içi özel model olmadan tamamlar. |
| **PRD-AI-010** | Dış AI istemcisi değiştirilebilir; proje ve araç sözleşmesi tek sağlayıcıya bağlı değildir. | P0 | M3 | İki farklı dış AI istemcisi aynı açık projede aynı araç şemasını kullanır; istemci değişimi sahne verisini veya revizyonu sıfırlamaz. |
| **PRD-AI-011** | Doğal dil istekleri adım planı, tahmini maliyet ve beklenen etkiler üretir. | P1 | M6 | Kullanıcı onay öncesi görev adımlarını ve bütçeyi görür. |
| **PRD-AI-012** | Ajan görsel doğrulama için güvenli viewport snapshot alabilir. | P0 | M3 | Görsel alma izni kapalıyken snapshot araca verilmez. |
| **PRD-AI-013** | Tekrarlı denemeler sabit sayıda ve sınırlı kaynakla sürdürülür. | P1 | M6 | Hata senaryosu en çok izinli deneme sayısı kadar tekrarlar. |
| **PRD-AI-014** | MCP benzeri standart araç köprüsü temel ajan arayüzünden ayrıdır. | P0 | M3 | Köprü kapandığında editör işlevsel kalır, bağdaştırıcı testleri ayrı çalışır. |
| **PRD-AI-015** | Ajan değişiklikleri kullanıcı tarafından seçilerek onaylanabilir/reddedilebilir. | P1 | M6 | 10 değişikliklik teklif içinde seçilenler deterministik uygulanır. |
| **PRD-AI-016** | AI görevleri proje dosyalarından zararlı talimatları yürütmez. | P0 | M3 | Prompt injection testinde yetkisiz araç çağrısı oluşmaz. |
| **PRD-AI-017** | Ajan çalışma logunda hassas bilgi maskelemesi ve süre sınırlaması vardır. | P0 | M3 | Test anahtarı logda bulunmaz; saklama süresi ayarlanabilir. |
| **PRD-AI-018** | Ajan görev kalite benchmarkları sürüm bazında tekrarlanır. | P1 | M6 | Kör test setinde başarı, doğrulama, maliyet ve geri alma ölçülür. |
| **PRD-AI-019** | Dış AI istemcisi açık motoru kapatmadan ayrılabilir ve aynı projeye yeniden bağlanabilir. | P0 | M3 | Studio açıkken istemci bağlantısı kesilir; yeniden bağlanan istemci aynı proje kimliğini, sahneyi ve güncel revizyonu görür; aradaki insan düzenlemesi korunur. |
| **PRD-AI-020** | Asset, oyun davranışı, playtest ve build işlemleri dış AI araç yüzeyinden uçtan uca yürütülebilir. | P0 | M5 | Ajan örnek projede varlık içe aktarır, oyun davranışını değiştirir, Play/Stop ve hata incelemesi yapar; editörde zorunlu manuel müdahale olmadan Windows oyun paketi üretir. |

### Grafik/render (REN) — 7 gereksinim

| ID | Gereksinim | Öncelik | Gate | Doğrulanabilir kabul |
|---|---|---|---|---|
| **PRD-REN-001** | Kamera, materyal, mesh, ışık ve derinlik temel 3B çizimde çalışır. | P0 | M1 | Referans sahne kabul görüntüsüyle karşılaştırılır. |
| **PRD-REN-002** | GPU özellik algılama ve desteklenmeyen cihaz için hata sunulur. | P0 | M1 | Zorlanan destek dışı cihaz senaryosu çökmek yerine tanı mesajı verir. |
| **PRD-REN-003** | Yeniden boyutlandırma, DPI, pencere geçişi güvenilir yönetilir. | P0 | M1 | 20 ardışık resize işleminde cihaz kaybı ve çökmeye rastlanmaz. |
| **PRD-REN-004** | Geometri/instancing/culling için performans ölçüm noktaları vardır. | P1 | M5 | Profiler draw call, CPU/GPU süre ve görünür varlık metriklerini sunar. |
| **PRD-REN-005** | PBR malzeme, gölge ve ton eşleme kontrollü kalite profiliyle gelişir. | P0 | M5 | Altın sahne görsel toleransları cihaz bazında raporlanır. |
| **PRD-REN-006** | Shader ve pipeline cache sürüm/cihaz değişiminde güvenle geçersizleşir. | P1 | M5 | Cache temizleme sonrası proje yeniden açılır ve kabul sahnesi çizilir. |
| **PRD-REN-007** | 2B sprite/ortografik iş akışı, ayrı araç katmanı olarak planlanır. | P2 | M8 | 2B örnek sahne 2B kamera ve sprite ile düzenlenip export edilebilir. |

### Oyun runtime (RNT) — 8 gereksinim

| ID | Gereksinim | Öncelik | Gate | Doğrulanabilir kabul |
|---|---|---|---|---|
| **PRD-RNT-001** | Editörden bağımsız oyun çalıştırma döngüsü ve input soyutlaması vardır. | P0 | M4 | Örnek oyun play/stop sırasında editörü etkilemeden çalışır. |
| **PRD-RNT-002** | Sabit simülasyon adımı ve kareler arası zaman yönetimi ayrıdır. | P0 | M4 | Değişen FPS koşulunda test simülasyonu tutarlı sonuç verir. |
| **PRD-RNT-003** | Bileşen ve sistem güncelleme sırası belgeli/izlenebilir olur. | P0 | M4 | Sistem bağımlılıkları tutarsızsa kayıt/çalıştırma öncesi hata alınır. |
| **PRD-RNT-004** | Çarpışma ve temel fizik için değiştirilebilir backend arabirimi vardır. | P1 | M5 | Kutu nesne çarpışması test sahnesinde doğrulanır. |
| **PRD-RNT-005** | Temel ses oynatma ve mute/volume kontrolleri runtime'dadır. | P1 | M5 | Örnek ses iki platform hedefinde kaynak yönetimiyle sonlanır. |
| **PRD-RNT-006** | Animasyon durumları ve skeletal animation için çekirdek API tanımlanır. | P1 | M6 | Örnek rig üzerinde iki animasyon ve state geçişi çalışır. |
| **PRD-RNT-007** | Kod davranışları sandbox ve araç izinleri üzerinden genişletilir. | P0 | M4 | İzinsiz dosya veya ağ isteği yüklenen davranıştan engellenir. |
| **PRD-RNT-008** | Çalışan oyun ile editör dünyası birbirinden izole tutulur. | P0 | M4 | Play modundaki değişiklikler explicit apply olmadan editör sahnesine taşınmaz. |

### Asset ve lisans (AST) — 8 gereksinim

| ID | Gereksinim | Öncelik | Gate | Doğrulanabilir kabul |
|---|---|---|---|---|
| **PRD-AST-001** | Varlık içe aktarma süreci kaynak dosya, türev ve lisans metaverisini ayırır. | P1 | M5 | Bir modelin hash, kaynak konumu ve lisans alanı görünür. |
| **PRD-AST-002** | En az bir standart 3B geometri aktarımı hedeflenir. | P1 | M5 | Seçilen başlangıç formatından örnek model import/export round-trip edilir. |
| **PRD-AST-003** | Tekstür ve ses aktarımları manifest ve içerik hash'i ile izlenir. | P1 | M5 | Tekrar import değişmeyen asseti yeniden üretmez. |
| **PRD-AST-004** | Kaynak dosyalarının bozuk/kötü niyetli içeriklerine karşı sınırlar vardır. | P0 | M5 | Bomb/büyük dosya ve hatalı format testleri kaynak aşımına yol açmaz. |
| **PRD-AST-005** | Eksik/bilinmeyen bağımlılık için placeholder ve açıklayıcı hata gösterilir. | P1 | M5 | Eksik asset örnek projeyi sessizce bozmaz. |
| **PRD-AST-006** | Asset üretiminde AI tarafından sağlanan çıktıların kökeni işaretlenir. | P1 | M6 | AI kaynaklı asset kim, hangi servis, model, lisans sorusunu yanıtlar. |
| **PRD-AST-007** | Kaynak/ücretlendirme/izin şartı bilinmeyen asset otomatik paylaşılmaz. | P0 | M6 | Lisans bilgisi yoksa release gate bloklanır. |
| **PRD-AST-008** | Telif/marka/kişilik hakkı riskli girdiler için insan incelemesi iş akışı vardır. | P1 | M6 | Uyarı tetikleyen asset otomatik public yayın paketine girmez. |

### Build/export (EXP) — 6 gereksinim

| ID | Gereksinim | Öncelik | Gate | Doğrulanabilir kabul |
|---|---|---|---|---|
| **PRD-EXP-001** | Windows x64 için tekrarlanabilir yerel oyun build/export hattı vardır. | P0 | M5 | Temiz kurulumda iki kez build aynı input manifest sürümünü taşır. |
| **PRD-EXP-002** | Editör projesi ile yayımlanmış runtime artifact'ları ayrılır. | P0 | M5 | Export paketi editör gizli anahtarını veya kaynak çalışma loglarını içermez. |
| **PRD-EXP-003** | Build çıktısı manifest, sürüm, hash ve hedef platform kaydı taşır. | P0 | M5 | Paketin sürümü ve kaynak commit'i raporda izlenir. |
| **PRD-EXP-004** | Linux ve macOS export ayrı platform test kapılarıyla ilerler. | P1 | M7 | Her hedefte yeni proje örneği açılıp playtest smoke testini geçer. |
| **PRD-EXP-005** | Mobil, konsol ve web export planları platform kısıtlarına göre ayrılır. | P2 | M8 | Fizibilite/uyumluluk kararı olmadan resmi destek beyanı yapılmaz. |
| **PRD-EXP-006** | Release build'i imzalama ve provenance gereksinimleri karşılanır. | P1 | M7 | Kaynağı doğrulanamayan artifact yayınlanmaz. |

### SDK ve eklenti (SDK) — 5 gereksinim

| ID | Gereksinim | Öncelik | Gate | Doğrulanabilir kabul |
|---|---|---|---|---|
| **PRD-SDK-001** | Public API yüzeyi ve modül sınırları açıkça belgelenir. | P1 | M6 | API referansı sürüm değişiklikleriyle birlikte üretilebilir. |
| **PRD-SDK-002** | Eklentiler sınırlandırılmış yetkiler/izinle çalışır. | P1 | M7 | Eklenti varsayılan olarak proje dışı dosyaya erişemez. |
| **PRD-SDK-003** | Eklenti/SDK şeması için uyumluluk matrisi ve deprecation süreci vardır. | P1 | M7 | Eski bir SDK örneğinin destek durumu matriste görünür. |
| **PRD-SDK-004** | AI araç tanımları eklenti tarafından yayınlanmadan güvenlik incelemesi gerektirir. | P1 | M7 | Riskli araca onay verilmeden ajan araç listesinde görünmez. |
| **PRD-SDK-005** | Versiyonlanmış CLI/otomasyon yüzeyi GUI bağımlılığı taşımaz. | P0 | M3 | Headless komutlar UI olmadan başarılı/doğrulanabilir yürür. |

### Güvenlik/gizlilik (SEC) — 10 gereksinim

| ID | Gereksinim | Öncelik | Gate | Doğrulanabilir kabul |
|---|---|---|---|---|
| **PRD-SEC-001** | Dış kaynaklı proje ve asset verisi güvenilmeyen içerik olarak ele alınır. | P0 | M2 | Parser fuzz/negatif testlerde panik veya dış işlem yoktur. |
| **PRD-SEC-002** | Kullanıcı yetki matrisi okuma, yazma, silme, export ve dış ağ için ayrı tanımlanır. | P0 | M3 | Her rolün izinsiz işlem talepleri reddedilir. |
| **PRD-SEC-003** | API anahtarları repo ve proje dosyasına düz metin yazılmaz. | P0 | M3 | Örnek kurulumda secret taraması sıfır pozitif kritik bulgu verir. |
| **PRD-SEC-004** | Ücretli AI servisi kullanımı opt-in ve bütçe ile sınırlandırılır. | P0 | M6 | Bütçe bittiğinde yeni ücretli istek başlamaz. |
| **PRD-SEC-005** | Veri gönderimi kullanıcı onayıyla, veri sınıfı gösterilerek yapılır. | P0 | M6 | İzin verilmemiş proje/metin/görsel dışa aktarımına izin verilmez. |
| **PRD-SEC-006** | Sahne değişiklikleri transaction log ve gerekirse geri yükleme noktasına bağlanır. | P0 | M3 | Yanlış ajan eylemi tek hareketle geri döndürülebilir. |
| **PRD-SEC-007** | Bağımlılıkların lisans, SBOM ve CVE kontrolleri yayın kapısında değerlendirilir. | P1 | M6 | Bilinen kritik açıkla, onaylı istisna olmadan release açılmaz. |
| **PRD-SEC-008** | Telemetri varsayılan olarak kapalı, açık ve geri alınabilir rızayla çalışır. | P1 | M7 | Rıza kapatıldıktan sonra yeni olay gönderimi durur. |
| **PRD-SEC-009** | İzlenebilir veri silme ve saklama politikası tanımlanır. | P1 | M7 | Yerel log/veri kaldırma işlevi belgelenen veriyi siler. |
| **PRD-SEC-010** | Üçüncü taraf provider hatası, maliyet aşımı veya veri sızıntısında kill switch vardır. | P1 | M6 | Servis kapama 60 saniye içinde yeni görevleri durdurur (test koşulu belgeli). |

### Mühendislik süreçleri (OPS) — 8 gereksinim

| ID | Gereksinim | Öncelik | Gate | Doğrulanabilir kabul |
|---|---|---|---|---|
| **PRD-OPS-001** | Her gereksinimin sahibi, testi ve release milestone'u izlenebilir. | P0 | M0 | Matriste boş ID, kırık test ilişkisi ve sahipsiz P0 bulunmaz. |
| **PRD-OPS-002** | Ürün sürümü, dosya şeması, AI protokolü ve SDK uyumlulukları ayrı takip edilir. | P0 | M0 | Uyumluluk tablosu en az 4 ekseni ayrı gösterir. |
| **PRD-OPS-003** | PRD, ADR, güvenlik ve release kararı değişiklik kayıtlarına bağlıdır. | P0 | M0 | Yüksek riskli kararın PR bağlantısı ve tarihli kaydı vardır. |
| **PRD-OPS-004** | Her resmi dağıtım için release checklist, rollback ve checksum zorunludur. | P1 | M5 | Test release'i manifest ve geri dönüş yolu içerir. |
| **PRD-OPS-005** | CI kırmızıysa veya kritik açık varsa release bloklanır. | P1 | M5 | Test pipeline hatasında imzasız/etiketsiz artifact yayımlanmaz. |
| **PRD-OPS-006** | Hata sınıfı / sürüm / platform ayıran log sistemi tasarlanır. | P0 | M3 | Bir crash testinde sembolize tanı raporu elde edilir (PII'sız). |
| **PRD-OPS-007** | Ölçümler, sürümler ve test cihazları izlenebilir benchmark panosunda tutulur. | P1 | M6 | Aynı senaryoya ait iki sürüm kıyaslanabilir. |
| **PRD-OPS-008** | Doküman, örnek proje ve onboarding kalitesi sürüm kapısına dahildir. | P1 | M6 | Yeni katılımcı rehberden sıfır proje açma görevini tamamlar. |


## 10. Nitelik gereksinimleri (NFR) ve ön performans bütçesi

Sayılar **önerilen hedeflerdir**; M0/M1 sonunda referans donanım, test sahnesi ve örneklem sayısı onaylanmadan sözleşmesel performans taahhüdü değildir.

| ID | NFR | Ön hedef / test yöntemi | Öncelik |
|---|---|---|---|
| NFR-001 | Editör etkileşim gecikmesi | 5.000 basit entity referans sahnede inspector/gizmo etkileşimlerinin p95'i ≤ 50 ms (UI event → frame), referans donanımda | P1 |
| NFR-002 | Görsel akıcılık | Baseline 3B sahnede 1080p/60 FPS hedefi; p95 frame time ≤ 16,7 ms; sahne/donanım profili sürümde sabitlenir | P1 |
| NFR-003 | Açılış | Sıcak başlatma p95 ≤ 5 s; soğuk başlatma için ayrı kayıt, makineye göre | P1 |
| NFR-004 | Proje veri bütünlüğü | Save/Load golden testlerinde sıfır kayıp; crash testleriyle kontrol | P0 |
| NFR-005 | Komut deterministikliği | Aynı başlangıç, komutlar ve koşullar → aynı semantik sahne özeti; nondeterministik GPU çıktı bu testten ayrılır | P0 |
| NFR-006 | İşlem atomikliği | 100 hata enjekte edilmiş toplu mutasyon testinde kısmi commit yok | P0 |
| NFR-007 | Güvenlik | Varsayılan deny, proje izinleri; yanlış içerik işleme ve prompt injection negatif testleri | P0 |
| NFR-008 | Offline dayanıklılık | En az 10 temel editör akışı ağ olmadan tamamlanır | P0 |
| NFR-009 | Veri gizliliği | Varsayılan AI aktarımı/telemetri kapalı; her veri gönderimi gerekçeli ve yetki kapsamlı | P0 |
| NFR-010 | Bütçe kontrolü | Sağlayıcı faturası tahmin/limit görünürlüğü; limite ulaşınca yeni ücretli iş yok | P0 |
| NFR-011 | Uyumluluk | Kaydedilmiş projeye ait `project/scene/protocol/sdk` sürümleri okunur, uyuşmazlık açıklanır | P0 |
| NFR-012 | Erişilebilirlik | WCAG 2.2 AA hedefine yönelik klavye odağı/kontrast çalışmalarına başlanır; resmi uygunluk iddiası ancak denetim sonrası | P1 |
| NFR-013 | Recovery | Kesinti enjeksiyonunda kabul edilmiş son proje geri yüklenir; orijinal dosya sessizce üzerine yazılmaz | P1 |
| NFR-014 | Gözlemlenebilirlik | Her komut, revizyon, rol, süre ve doğrulama sonucu güvenli log formatında izlenir | P0 |
| NFR-015 | Test güveni | P0 gereksinimlerinde ilişkilendirilmiş otomatik/manuel test ve kanıt bulunmadan milestone kapanmaz | P0 |

## 11. Veri, proje, şema ve uyumluluk

- Proje kaynağı **insan tarafından erişilebilir**, sürümlü bir manifest taşır; ana sürüm uyumsuzsa otomatik ‘tahmin’ ile açılmaz.
- Dünya/sahne semantiği sahne ID'lerine dayanır; isimler/çizim sırası kimlik değildir.
- Dosya formatları deterministik sıralama ve stabil serialization tercih eder; ikili asset cache'i kaynaktan türetilebilir olmalıdır.
- Schema migration çift yönlü garanti edilmez: ileri geçiş için yedek, dry-run, diff, sürüm hedefi ve rollback yolu tanımlanır.
- Engine, AI protocol, project schema, plugin SDK ayrı sürümlenir; uyum matrisi yayınlanır.
- Lisans/provenance ve proje içi kişisel bilgiler ayrı depolanır. Veri aktarımı izin merkezinden yönetilir.

İlgili belge: `docs/02-engineering/SCENE_AND_PROJECT_FORMAT.md`.

## 12. AI operasyonel güvenlik ve insan kontrolü

**Zorunlu politika:** İzinli tool allowlist → yetki / proje scope → validate → cost + etki önizlemesi → gerekiyorsa insan onayı → transaction apply → doğrulama → audit → undo.

| Operasyon | Varsayılan yetki | Kontrol |
|---|---|---|
| Listeleme/okuma | Projeye özel read scope | İçerik dış modelle paylaşılmaz; yerel arayüzde kullanılabilir |
| Nesne oluşturma/dönüştürme | Yerel write scope, user review tercih | Atomiklik, diff, undo, revision |
| Sahne/asset silme | Ayrı destructive scope ve human confirmation | Snapshot/backup, açık hedef ID'leri |
| Dış AI API çağrısı | Kapalı / opt-in | Veri sınıfı, maliyet limiti, allowlist |
| Export / publish | Ayrı publish scope | Hak kontrolleri, manifest, insan onayı |
| Dosya sistemi / komut çalıştırma | Varsayılan deny | V1 güvenli tool yüzeyinde yok; özel risk incelemesi gerekir |

Prompt injection, akış döngüsü, provider kesintisi, model halüsinasyonu, maliyet suistimali ve gizli bilgi sızıntısı ayrı tehdit senaryolarıdır; bkz. `SECURITY_AND_PRIVACY.md`.

## 13. Mimari sınırlar

Temel katmanlar: `Core Scene & Commands`, `Runtime`, `Rendering`, `Editor`, `AI Tool Gateway`, `Asset Pipeline`, `Build/Export`, `SDK`, `Telemetry (opt-in)`. Bütünlüğün kaynağı Core'dur; UI, agent veya asset importer veri formatına doğrudan bypass yazamaz. AI gateway sanal alan / permission ve idempotency uygular. GPU ve pencereleme için bağımsız alt-katman API'leri kullanılır. Detay `ARCHITECTURE.md`.

## 14. Kullanılabilirlik ve erişilebilirlik

Editör ilk dil Türkçe, ürün API terimleri/isimlendirme İngilizce hedeflenir; uluslararası pazarda İngilizce UI birinci derecede planlanır. Menü ve panel tasarımında ortak klavye kısayolları, görünür odak, yüksek kontrast, klavye-only kritik akış ve açık onay diyalogları zorunludur. İleri düzey AI sonuçları yalnızca sohbet balonunda kalmaz; kanonik panel/hiyerarşi/değişiklik inceleme ekranına yansır.

## 15. Güvenlik, gizlilik, lisans ve tedarik zinciri

- Yerel proje dosyaları varsayılan olarak yerel kalır, provider'a gönderim için kullanıcı açık izni gerekir.
- Secrets işletim sistemi kasası veya güvenli yapılandırma üzerinden; repoya veya sahne manifestine yazılmaz.
- Kötü niyetli asset ve proje dosyaları, AI prompt injection, geniş yetkili araçlar, log dökümleri ve bağımlılıklar ayrı kontroller taşır.
- AI üretilen görsellerin veya modellerin hak sahipliği otomatik olarak kullanıcıda kabul edilmez; model sağlayıcısının şartları ve asset provenance gözden geçirilir.
- Repo başlangıçta **private**, lisans politikası **karar bekliyor**; public/open source sözü verilmez.
- Yasal değerlendirme gerektiren konu: ticari kullanım, OSS uyumluluğu, kullanıcı varlıkları, telif, AI provider koşulları, veri koruma, platform sözleşmeleri ve marka araştırması.

## 16. Başarı metrikleri ve ölçüm planı

| Metric | Nasıl ölçülecek? | İlk hedef / karar kapısı |
|---|---|---|
| TTFSP — time to first saved project | 5 yeni test katılımcısı, hazırlıktan ilk sahne kaydına | Ön hedef ≤ 15 dk (M6 pilot) |
| İzinli AI görev başarı oranı | Sabit 30+ göreve dayalı golden benchmark, model/seed/versiyon kontrollü | Ön hedef ≥ %80 onaylı low-risk görev, M6 öncesi kalibrasyon |
| Yanlış hedef mutasyonu | Hedef ID uyuşmazlıkları/gerçek uygulanan hedef | P0 güvenlik test setinde **0** |
| Geri alınabilirlik | Yapılmış mutasyonların undo/restore test oranı | P0 araç mutasyonlarında **%100** |
| Crash-free editing sessions | Opt-in veya yerel anonim test oturumu | Alpha için hedef belirlenecek; telemetri yoksa iç test |
| UI p95 latansı / FPS / GPU | Sabit benchmark rig, iş yükü, profiler | NFR bütçe tablosundaki ön hedefler |
| Beta hata yoğunluğu | Milestone kapanışında kritik/yüksek açık sorunları | Seviyesi tanımlanmış bloklayıcı kritik güvenlik hatası **0** |
| LLM maliyet tahmin hatası | Tahmin edilen ve gerçekleşen API faturası | İşletim için raporlanır; eşik M6'da kararlaştırılır |
| Veri dışa sızma | Negatif test ve audit | İzin olmadan veri gönderimi **0** |

## 17. Bağımlılıklar / yapılabilirlik koşulları

- Desteklenen OS/GPU/test donanımı ve minimum sistem hedefleri M0'da kararlaştırılır.
- Render stack (öneri Rust + wgpu + winit) API/driver uyumluluğu ve lisans kriterleriyle ADR'ye bağlanır.
- Scene/ECS modeli, serializer, undo delta algoritması, runtime script sandbox ve fizik backend için teknik spike gerekir.
- AI provider ve kullanım koşulları değişebilir; ürün temel değerini tek bir modele bağlamaz.
- GitHub private repo, kod sahipliği, gizli anahtar yönetimi ve CI erişimleri olmadan hassas entegrasyon yapılmaz.
- Gerekli ekip kapasitesi (render, core, editor, AI/tooling, QA, security/DevOps) belirlenmeden tarihli taahhüt verilmez.

## 18. Gönderim kapıları ve milestone kabulü

| Milestone | Amaç | Kapatmak için minimum kanıt |
|---|---|---|
| M0 | Ürün/mimari baz çizgisi | PRD onayı, üç kritik ADR, risk sahibi, private repo, sürüm politikası |
| M1 | Grafik ve pencere temel dikey kesit | Renderer smoke + resize + GPU yetenek testleri |
| M2 | Core sahne/komut/veri | Şema ve komut golden/negatif testleri; undo/atomicity |
| M3 | Editör ve AI tool gateway | İzin, revision, diff, headless, offline ve injection testleri |
| M4 | Runtime/play | Oyun döngüsü, input, play/stop izolasyon testi |
| M5 | Asset ve Windows export | Basic import+metadata, build manifest, örnek oynanabilir artifact |
| M6 | Kapalı alpha | Pilot kullanıcı testi, güvenlik/performans testleri, hata triage |
| M7 | Beta genişletme | Eklenti/SDK, platform matrisi, migration ve dokümantasyon |
| M8 | 1.0 yayın kararı | Ürün kapsamı dondurulmuş, stabil API ve support/lisans politikaları |

**Hiçbir M0/Mx bitişi yalnızca ‘kod yazıldı’ ile kabul edilmez.** Kanıt/test, açık risk ve karar sahibi gerekir.

M0'ın kanıtı onaylı tasarım, risk kaydı ve doğrulama planıdır; çalışan motor kodu gerektirmez. İlk motor uygulaması M0 sonrasında başlar. Renderer fizibilitesi M1'de, Core transaction/undo/serialization kanıtı M2'de değerlendirilir. Belge kontrol araçları ve bunların regresyon testleri M0 hazırlığına dahildir. Bu ayrım hiçbir ADR'yi kendiliğinden onaylamaz.

**Kayıtlı başlangıç istisnası:** Kullanıcının 08.11.2026 açık talimatıyla M1 bootstrap, M0 formal kapanışından önce başlatılmıştır. Bu sınırlı yetki ADR-0015'te kaydedilir; M0 veya sonraki milestone'lar tamamlanmış sayılmaz.

## 19. Riskler ve yanıt stratejisi

En yüksek riskler: (1) bağımsız motor kapsamının ekibi aşması, (2) AI yanlış/yetkisiz değişiklikleri, (3) bağımlılık veya GPU taşınabilirliği, (4) asset telifi/lisansı, (5) model maliyetleri ve kesintiler, (6) native sandbox sınırları, (7) tek kişiye bağımlılık, (8) kalite hedeflerinin ölçümsüz kalması. Her risk ID, tetikleyici, azaltım, owner rolü ve eşik ile `RISK_REGISTER.csv` içinde takip edilir.

## 20. Açık kararlar / onay gerektiren konular

- İşletim ve dağıtım modeli: kapalı kaynak mı, open core mu, ticari abonelik mi? **Onay yok.**
- Windows/macOS/Linux destek sırası, min donanım, Vulkan/DX12/Metal hedefleri.
- ECS yaklaşımı ve bileşen erişim modeli; serializer ve asset-cache formatı.
- İlk script sistemi (WASM/Lua/özel API) ve izin/sandbox ayrımı.
- Physics/audio/asset import tedarikçileri, lisansları ve uygulama sırası.
- İlk sunulacak AI model bağdaştırıcıları, yerel model desteği, API anahtar ve maliyet modeli.
- TÖRÜTGEN marka/domen araştırması ve ticari unvan uygunluğu.
- Kamuya açılmadan önce veri gizliliği/sözleşmeler ve işletim politikaları.

Belge: `docs/05-governance/DECISIONS_AND_OPEN_QUESTIONS.md`.

## 21. Değişiklik yönetimi ve tanım

PRD değişiklikleri issue → etki analizi (ölçek, güvenlik, maliyet, platform, sürüm, test) → öneri ADR/RFC → ürün sahibi & teknik sorumlu onayı → PR → izleme matrisi → milestone yeniden değerlendirmesi akışıyla yapılır. P0 ve güvenlik gereksinimleri ‘sessiz kapsam daraltma’ ile silinemez. Belge onaylanana kadar bütün ifade ve hedefler **taslak**tır.

### Sözlük

- **AI-native:** Editör komut sisteminin ajan erişimine birincil ürün sözleşmesi sağlaması; AI zorunluluğu anlamına gelmez.
- **Entity:** Oyun dünyasında kalıcı kimlikli nesne.
- **Scene:** Versioned entity/component grafı ve referanslar bütünü.
- **Dry-run:** Kalıcı mutasyon uygulamadan sonuç/izin/uyumluluk değerlendirmesi.
- **Semantic diff:** Kaynak dosya satırı yerine oyun nesneleri ve ilişkilerindeki anlamlı değişim listesi.
- **Transaction:** Ya tamamen gerçekleşen ya hiç gerçekleşmeyen değişiklik grubu.
- **Revision:** Yarışan mutasyonları koruyan kanonik durum sürümü.
- **Golden test:** Beklenen çıktı/olayın sabit veri setiyle sürüm bazında karşılaştırılması.
- **Gate:** Üzerinden geçmeden sonraki fazın ‘tamamlandı’ sayılamayacağı ölçülebilir karar noktası.

## 22. Referanslar

- [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html)
- [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/)
- [GitHub repository rulesets](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets)
- [GitHub CLI repository creation](https://cli.github.com/manual/gh_repo_create)
- İç referanslar: bu depodaki Architecture, Threat Model, Quality, Roadmap, Backlog, Release Policy ve Decision Log.
