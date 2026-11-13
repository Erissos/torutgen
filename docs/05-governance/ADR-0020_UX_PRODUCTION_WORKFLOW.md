# ADR-0020 — AI merkezli üretim deneyimi

2026-11-08. Kullanıcı beş UX alanının %20 tasarımcı + %20 programcı + %60 motor eleştirmeni ağırlıklı ortalamasını 8,6'nın üzerine çıkarmayı istedi. Uygulama/test/dağıtım yetkilidir; isim/insan ataması yapılmaz. Yeni motor lisansı ve sağlayıcı hesabı değişmez.

Bağlar: PRD-EDT-001–010, PRD-SCN-007/009/012, PRD-AI-001/003/005/007/008/009/010/014/015/018, PRD-AST-001–005, PRD-ENG-003/006/008, PRD-EXP-001–003. Ürün kapsamı D1–D3; bütün formal milestone'lar ayrı kalır.

Sıra: doküman/taslak güvenliği ve doğru durumlar → AI bağlantı/görev/değişiklik akışı → başlangıç/proje/varlık/şemalı formlar → transform/yerleşim/kısayollar → native/klavye/ölçek ve insan görev testleri. Her mutasyon aynı core/tool doğrulamasına gider. Arayüzde gösterilen iş ilerlemesi gerçek yürütme verisine dayanır; dosya kayıt, sahne mutasyonu ve test doğrulaması ayrı durumdur. Kullanıcının seçtiği normal proje kapsamı içinde ajanlar tekrar tekrar onay almadan çalışabilir.

Riskler: kaydedilmemiş script taslağını seçim/proje değişiminde kaybetme; arka plan işinin eski revision'a commit etmesi; iptali tamamlanmış rollback gibi gösterme; nested seçimde çift transform; focus kaybında yanlış kısayol; ölçeklemede erişilemeyen kontroller. Taslaklar proje/source hash ile ayrılır, kaynak çatışmasında korunur. İptal güvenli adım sınırında durur; tamamlanmış adımları doğru raporlar. Geri alma araya giren insan değişikliklerini sessizce ezemez.

Kabul: [UX_ACCEPTANCE_8_6](../04-design/UX_ACCEPTANCE_8_6.md). Kodu/otomasyonu geçen kriterler ile insan kullanım kanıtları ayrı tutulur. Hedef puan mevcut puan diye yazılmaz. Kullanıcı testi yapılmadan süre/başarı/memnuniyet sonucu üretilmez.

Geri dönüş: paket kökündeki planning-snapshots/pre-ux-0.5.0-dev.1.zip kaynak baz çizgisidir. 0.4.0-dev.2 binary/ZIP/kanıtları değişmeden korunur. Yeni sürüm 0.5.0-dev.1 altında hazırlanır; kaynak projeler otomatik düşürülmez veya silinmez. Dosya formatı gerekmedikçe schema 4 kalır.


0.5.0-dev.3 ek uygulama: özellik paneli yarım düzenlemeleri de kapsam içidir. Yerel günlük v2 Entity kayıtlarını ekler ve v1 script/bileşen günlüklerini okumaya devam eder. Eski Studio v2 günlüğünü okuyamaz; dosya korunur, kaynak sahne şeması 4 kalır. Geri dönüş eski binary ile kayıtlı sahneye yapılır; yeni taslaklar yeni Studio ile geri alınabilir. Alan bazlı üç yönlü denetim farklı sonraki değişiklikleri korur; aynı alan veya dönüşüm ebeveyni çatışmasında tüm işlem reddedilir.

0.5.0-dev.4 düzeltmesi: bozuk özellik taslağının kaynak paneline dönüşte yanlışlıkla temizlenmesi engellendi; açık incele/kopyala/bırak menüsü eklendi. 0.5.0-dev.3 binary/ZIP ve tam kaynak snapshot korunur. Aynı native kurtarma senaryosu eski adayda hatayı yeniden üretir, yeni adayda korunmayı sınar.


0.5.0-dev.5 planı (PRD-AI-007/008/009/015/018, M3/M6 uygulama dilimi): dış ajanın alan farkları içeren teklifi önce canlı oturumda tutulur; kullanıcı veya yetkili istemci seçilen alanları atomik uygular ya da teklifi iptal eder. Teklif insan onayı verilmiş gibi işaretlenmez. En fazla 64 inceleme alanı ve 1 MiB teklif; doğrudan scene_apply büyük sahne işleri için sürer. Kısmi seçimde bağımlılık ve kaynak denetimleri yeniden çalışır. Aynı alan çatışması bütün seçimi reddeder; farklı alan değişiklikleri korunur. Zaten başka işlemle aynı değere gelmiş alanlar bu görevin geri alma kaydına sahiplenilmez.

Motorun görev doğrulaması gerçek, izole runtime adımları ve açık beklentilerle ayrı tutulacaktır. Ajandan gelen serbest başarı metni kanıt sayılmaz; kaynak örneği değişirse önceki sonuç güncel doğrulama olarak gösterilmez. Yerel kaynak, aktif Play dünyası ve disk kaydı test çalışmasından etkilenmez. Risk: bekleyen teklifin eskimesi, kısmi seçimde eksik bağımlılık, sahne kontrolünü oyun davranışı testi gibi sunma, uzun kontrolün arayüzü dondurması. Kabul: public MCP/headless ve native GPU testinde teklif→kısmi seçim→araya giren düzenleme→çakışma/iptal/geri alma; ayrı doğrulamada başarı/hata/iptal/eskime ve UI yanıt süresi. Geri dönüş: testli 0.5.0-dev.4 paket ve tam kaynak snapshot değişmeden korunur; schema 4 ve günlük v2 değişmez. Formal milestone kapanışı veya insan pilotu sonucu değildir.

0.5.0-dev.6 düzeltmesi (PRD-EDT-001–010, PRD-AST-001/003): tarayıcıdaki Türkçe tür etiketi arama dizininde yoktu. Etiket ve arama ortak tür eşlemesini kullanır; I/İ/ı ve Türkçe/ASCII karakterler normalize edilir, eski İngilizce tür araması korunur. Risk: ilgisiz satır eşleşmesi veya aramanın kaynak durumu değiştirmesi. Kabul: gerçek egui metin girdisinde DAVRANIŞ yalnız ilgili satırları gösterir; dört tür/ad/yol karşılıkları sınanır; kaynak/undo değişmez. Geri dönüş: 0.5.0-dev.5 binary/ZIP ve tam kaynak snapshot korunur. Schema 4, günlük v2 ve 62 MCP aracı değişmez.


0.6.0-dev.1 — 08.11.2026 gerçek kullanıcı geri bildirimi (PRD-EDT-001–010, PRD-SCN-007/009/012, PRD-AI-007/009, M2/M3/D1): ebeveyn ilişkisinin keşfedilememesi, editör içi sürükle-bırak eksikliği, sağ sürükleme+tekerlek kamera çakışması, görsel tema ve 56–57 FPS sınırı bildirildi. İnsan denemesi yapılmadığı iddiası artık bu geri bildirim için geçerli değildir; görev süresi/başarı veya pilot sonucu hâlâ ölçülmedi.

Yetkili uygulama: görünür ağaç/ebeveyn ve bağlam komutları; dünya dönüşümünü koruyan atomik ebeveyn değiştirme ve köke bırakma; model/davranış sürükleme; tek kamera gezinti işlemi; kare başlangıcından hedeflenen zamanlama ve ayrı VSync/FPS seçimi; yoğun, tutarlı grafit editör teması. Ayrıntılı rakip incelemesi resmi Unity/Unreal/Godot/VS Code kaynaklarıyla raporlanır. Bağımsız Rust motoru korunur; başka motor içine gömme yapılmaz.

Risk: döngü, iç içe seçimde çift dönüşüm, TRS ile temsil edilemeyen shear, sürükleme sırasında başka düzenleme, kamera hareketinde eski revizyon, sınırsız FPS'te gereksiz GPU kullanımı. Kabul: gerçek egui sürükleme/tekerlek girdileri ve paylaşılan kernel testleri, parent/local/world/undo/cycle/conflict, native GPU tema ve FPS ölçümü, Vulkan/DX12 ve bağımsız oyun release kapısı. Native OS girdi otomasyonu yeniden başlatılmaz; widget girdisi ile gerçek kullanıcı denemesi karıştırılmaz. Geri dönüş 0.5.0-dev.6 binary/ZIP/tam kaynak snapshot; schema 4 ve günlük v2 korunur. İnsan/sorumlu ataması yapılmaz.
