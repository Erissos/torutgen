# Her alanda en az 6/10 — kanıt ve kabul koşulları

Kullanıcının 2026-11-08 talimatıdır. Değerlendirme 0–10; her alan tasarımcı %20 + programcı %20 + motor geliştiricisi %60. Alanlar eşit ağırlıklıdır. Tek genel ortalama yetmez; her satır en az 6 olmalıdır. Önceki eleştirideki ölçek korunur: 5 dar kapsamda kullanılabilir, 6 tekrar kullanılabilir küçük oyun geliştirme iş akışı, 8 üretimde güvenilebilir kapsamlı motor. Yol haritasındaki özellik adları puan getirmez. Bağımsız profesyonel denetçi incelemesi henüz yapılmamıştır; mühendislik değerlendirmesi kanıtlarıyla sunulur.

| Alan | En az 6 için gerekli somut kanıt | Başlangıç |
|---|---|---|
| Oyun üretimi | AI'ın boş projeden import edilmiş varlık, davranış, collision, HUD, kazan/kaybet/yeniden başlat ile iki farklı örneği kurması; bağımsız paketlerin çalışması | 1,2 |
| Sahne/bileşen | Tipli/reflected özellikler, kullanıcı tanımlı veri/behavior, hiyerarşi/asset referansı, atomik komutlar, undo, büyük sahne testi | 4,0 |
| Runtime | Düzenlenebilir bounded script, olaylar, input, collision/karakter, pause/step/restart, kaynak izolasyonu ve deterministik replay | 2,8 |
| Studio | Asset/behavior düzenleme, log/hata konumu, transform/çoklu seçim/snap, proje/Play/build akışının UI ve AI'da işlevsel olması | 3,2 |
| Grafik | İçe aktarılmış textured mesh, materyal parametreleri/PBR temeli, ışık/gölge, kamera, ton eşleme ve iki backend görüntü regresyonu | 2,2 |
| İçerik hattı | glTF/GLB ve texture/script/ses import, sabit asset kimliği, içerik hash'i, dependency/reimport/cache, bozuk/path dışı kaynak reddi | 0,8 |
| AI | Query/context/diff/structured error/audit, bağlanma/yeniden bağlanma, import–behavior–test–build araçları, otomatik görev bankası ve gerçek ajan yürütme kanıtı | 5,0 |
| Ölçek | Tam dünya/geometri yeniden üretimi yerine değişen veriyi güncelleme; 1.000/5.000 entity CPU/GPU/bellek ölçümü ve bütçe regresyonu | 2,2 |
| Güvenilirlik | Golden migration, interrupted save/recovery, adversarial import/script testleri, yanlış/yetkisiz komut reddi, uzun seans ve oyun sonuçları | 4,2 |
| Dağıtım/genişleme | Belgeli davranış/component API'siyle ikinci oyun; tek sürüm kaynağı, temiz bağımsız paket, lisans/envanter/hash, source dışı dizinde launch, çalışan yerel release gate | 2,0 |

Sıra: sürüm/paket düzeltmesi → gerçek içerik/behavior/collision → Studio/render/ölçek/kalite eksikleri → iki uçtan uca oyun ve tekrar değerlendirme. Her yeni özellik aynı dilimde typed AI aracıyla sunulur. Hiçbir puan gerekli kanıt olmadan yükseltilmez. Formal ürün milestone'ları ve tüm 50 özellik bu kabul ile otomatik kapanmaz. Native plugin ABI, multiplayer, ileri terrain/animation 6 kabulünü yapay biçimde tamamlandı göstermek için kullanılamaz.

Güncel uygulama ve inceleme: [PLAYABLE_RUN_REPORT](../02-engineering/PLAYABLE_RUN_REPORT.md), [ASSESSMENT_0_4](ASSESSMENT_0_4.md). Sadece güncel kaynak/binary hash ile Passed makine kabulü bu hedefin kapanış kanıtıdır.
