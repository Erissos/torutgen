# ADR-0017 — çalışan Studio, kalıcı AI bağlantısı ve sahne kurtarma

**Tarih:** 2026-11-08. **Durum:** Kullanıcının profesyonel motor talebi ardından “geliştir” talimatıyla D1'in bu dilimi yerelde uygulandı. Formal M0/M2/M3 veya D1 kabulü değildir. İnsan ataması yoktur.

## Karar

Mevcut bağımsız Rust Core/Renderer/Studio sınırları korunur. `egui/egui-winit/egui-wgpu 0.37.0`, `wgpu 30.0.1` ve `winit 0.30.13` üstünde native araç arayüzü sağlar; gömülü fontlar açıkça etkinleştirilir. Tam oyun motoru bağımlılığı eklenmez. Panel boyutları/görünürlüğü proje dışında saklanır; serbest docking bu sürümde yoktur.

Studio sahnenin tek canlı sahibidir. Dış istemci yalnız MCP stdio köprüsüne sahip olur; `interprocess 2.4.7` ile yerel named pipe'a bağlanır. Köprü kapanınca Studio kapanmaz. CLI proje yolundan endpoint türetir; sahne açma/farklı kaydet endpoint'i değiştirmez. Böyle durumlarda aynı açık Studio için `--connect` veya `engine_status.endpoint` kullanılır. Ayrı headless süreç canlı Studio'ya bağlanmaz. TCP, model SDK'sı, kimlik bilgisi veya bulut aktarımı yoktur.

Schema 2, proje UUID'si ve tipli primitive/empty entity, parent, görünürlük taşır. Bu, henüz genel ECS/bileşen eklenti sistemi değildir. Eski schema 1 dosyası salt okunarak migrate edilir; ilk açık kayıtta özgün dosyanın benzersiz yedeği oluşturulur. Şema 2'den 1'e otomatik dönüş yoktur.

UI ve AI mutasyonları aynı Core atomik batch/validate/revision/undo çekirdeğinden geçer. Seçim ortak editör durumudur. Yerel transform korunarak reparent yapılır. Delete alt ağacı siler; duplicate alt ağacı deterministik alt UUID'lerle çoğaltır. Inspector/gizmo önizlemesi ayrık kopyadadır; bırakma/commit bir işlem üretir. Çakışan taslak reddedilir. Açma/kurtarma canlı revizyonu ileri taşır.

AI mutasyonları `project_id` ve ilgili işlemlerde `base_revision` ister. İsteğe bağlı `idempotency_key`, son 256 başarılı apply isteğini aynı canlı projede tekrar etmeden döndürür. Süreç çökünce bu önbellek ve undo geçmişi kaybolur. Bağlı yerel istemciler eşit yetkilidir; rol/auth/bütçe katmanı tamamlanmamıştır.

## Gereksinim, doğrulama, risk ve geri dönüş

Bağlar: PRD-ENG-004/005/006; PRD-SCN-001–009; PRD-EDT-001–010; PRD-AI-001/002/005/009/010/014/019. [Çalışma raporu](../02-engineering/STUDIO_RUN_REPORT.md) uygulanan alt kapsamı ve açık işleri ayırır. Test/traceability kayıtları kısmi kabulü tam Passed olarak göstermez.

Doğrulama: 27 Rust testi, fmt/clippy; iki backend üzerinde gerçek Studio/MCP smoke; gerçek fareyle nesne ekleme/gizmo ve MCP undo; 35 belge regresyonu. Testlerin ayrıntısı ve hash'leri çalışma raporundadır.

RISK-006 veri kaybı: kaynak dosya yalnız açık Save ile değiştirilir, disk fingerprint çatışması reddedilir; bozuk veya bekleyen geçerli recovery otomatik ezilmez. Recovery 2 saniyelik en iyi çaba kontrol noktasıdır; son kontrol noktasından sonraki değişiklikler kaybolabilir. Güç kesintisi/dizin metadata dayanıklılığı garantisi yoktur.

RISK-002 kapsam: bu dilim genel runtime/asset/export tamamlandı demek değildir. RISK-027: klavye/ekran okuyucu kabulü bitmedi. RISK-028: yalnız Windows x64/tek GPU sınandı. RISK-031: toolchain, lock ve executable hash'leri kaydedilir. Üçüncü taraf lisanslarının dağıtım incelemesi henüz tam SBOM kabulü değildir.

Geri dönüş: paket kökündeki `planning-snapshots/pre-studio-implementation.zip` uygulama öncesi kaynak/metaveriyi saklar. Önceki `dist/torutgen-m1` korunur. Eski motor yeni schema-2 dosyasıyla başlatılmaz; schema-1 yedeği veya eski projenin kopyası kullanılır. Yeni kaynak veya kullanıcı verisi üzerine otomatik rollback yapılmaz. Git bundle ve özgün legacy arşivi değişmedi.
