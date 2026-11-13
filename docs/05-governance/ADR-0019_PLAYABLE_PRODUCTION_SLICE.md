# ADR-0019 — eleştiri sonrası oynanabilir üretim dilimi

2026-11-08. Kullanıcı sürüm/paket tutarlılığını ilk iş, ardından dış AI ile gerçek varlık/oyun davranışı/çarpışma kullanan bağımsız oynanabilir oyun ve her değerlendirme alanında en az 6/10 istedi. Bu uygulama açıkça yetkilidir. İnsan ataması veya dış hesap/ücretli servis değişikliği yoktur.

İlk adım 0.3 kaynak, VERSION, belgeler, executable ve paket manifestini birleştiren doğrulanabilir release kapısıdır. Tarihsel 0.1/0.2 binary'leri korunur; yeni paketler sürüm dizinindedir. Eksik runtime raporu tamamlanır. Yeniden kullanılan eski test raporlarının hash'i güncel binary'yle uyuşmadan yeni release kanıtı sayılmaz.

Sonraki dilim bağımsız Rust motor sınırları içinde asset crate, doğrulanmış importer/cache/registry, düzenlenebilir sınırlı script, fizik/collision, gerçek model/texture materyali, oyun HUD/sonuçları ve project build araçlarını sağlar. glTF, Rhai ve Rapier adayları resmi belge/yerel spike ile değerlendirilir; tam başka oyun motoru eklenmez. Yeni dependency sürümleri ve teknik sınırlar uygulamayla kaydedilir. Proje verisi sağlayıcıya yüklenmez; dış AI araç istemcisidir.

Bağlar: PRD-AST-001–008, PRD-RNT-001–008, PRD-REN-001–006, PRD-AI-001/002/003/007/009/010/014/019/020, PRD-EXP-001–006, PRD-EDT-001–010, PRD-SCN-001–012. Kabul: [ACCEPTANCE_6](../03-delivery/ACCEPTANCE_6.md); yeni test/kanıtlar çalışma kayıtlarında ve traceability'de tutulur.

Riskler: importer boyut/URI/dependency/path denetimi; script işlem/bellek/derinlik ve host API izinleri; physics senkronizasyonu; shader/asset kaynak ömrü; journal/disk çakışması; paket taşınabilirliği. Rol/işlem kapsamı kullanıcıyı her normal sahne adımında onaya zorlamaz. Boyut veya hata sınırının varlığı sınırsız kaynak garantisi vermez.

Geri dönüş: önceki snapshot ve sürüm paketleri korunur. Şema ilerlerse salt okunur migration ve açık Save'de kaynak yedeği gerekir. Kullanıcı dosyaları üzerinde otomatik rollback/silme yoktur. Yeni içerik, komut yüzeyi ve performans değişiklikleri test edilmeden kabul puanı yükseltilmez. Tek örnek ekran görüntüsü tam oyun/performans kabulü değildir.

Uygulanan seçimler: glTF 1.4.1, image 0.25.10, Rhai 1.27.0, Rapier 0.36.1; Cargo.lock kilitlidir. Source/runtime/schema 4 ve belge 0.6.0 ayrıdır. [SDK](../02-engineering/PLAYABLE_SDK.md), [çalışma raporu](../02-engineering/PLAYABLE_RUN_REPORT.md) ve [değerlendirme](../03-delivery/ASSESSMENT_0_4.md) gerçek sınırlamaları ve geri dönüşü açıklar. Manuel Windows input testi fiziksel Esc ile kesildi; Passed sayılmaz. Yerel release kapısının sonucu makine kanıtıdır; uzak CI veya formal ürün kapanışı değildir.
