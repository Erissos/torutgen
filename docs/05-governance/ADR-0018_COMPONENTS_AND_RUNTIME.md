# ADR-0018 — bileşen çekirdeği ve bağımsız runtime başlangıcı

2026-11-08. Kullanıcı 50 önerinin öncelik sırasıyla uygulanmasını istedi. İlk teslimat 1–5'in temelidir: tipli bileşenler, bağımsız runtime/player, izole Play/Pause/Step/Stop, sabit tick ve klavye/AI girdi eylemleri. Gamepad, script dili ve diğer öneriler sonraki teslimatlardır; 50 maddenin tamamlandığı iddia edilmez. İnsan ataması yoktur.

Schema 3 entity bileşenlerini kanonik `components` alanına taşır. Transform zorunlu; MeshRenderer, Camera, DirectionalLight ve Motion eklenebilir/çıkarılabilir tipli bileşenlerdir. İlk kayıtlı türlerdir; dinamik native plugin ABI'si değildir. Şema/varsayılan/validasyon aynı registry'den AI'a sunulur. Eski spawn/transform/color komutları uyumluluk adaptörleridir. Schema 1/2 salt okunur migrate edilir; açık Save öncesinde kaynak sürümün özgün yedeği alınır. Eski recovery de dönüştürülür. Schema 3 eski uygulamayla açılmaz.

Runtime crate GUI/GPU/taşıma bağımlılığı olmadan sahne kopyasını çalıştırır. Kaynak world, undo ve disk kayıtları simülasyondan ayrıdır. 60 Hz sabit tick, sınırlı catch-up, açık pause/step ve izlenebilir düşürülen zaman kullanılır. Step yalnız paused durumda geçerlidir. Her Play benzersiz oturum UUID'si üretir; eski runtime komutları reddedilir. Oyun modu sırasında kaynak mutasyonları engellenir; Stop kaynak sahneyi aynen geri getirir. Klavye girdisi oyun viewport'u odaktayken alınır; odak kaybı/pause/stop girdiyi temizler. AI eylem girdisini ayrı runtime araçlarıyla yönetir.

Motion, doğrulanabilir ilk yerleşik hareket sistemidir; script dili/physics değildir. Bağımsız player aynı runtime ve renderer'ı kullanır, egui/Studio bağımlılığı taşımaz. Bu, tam varlık pişirme/oyun export hattı değildir.

Bağlar: PRD-SCN-001/004/005/006/008/009; PRD-RNT-001/002/003/004/006/007; PRD-AI-001/002/019/020. Etkilenenler: Core, Renderer, Studio, yeni Runtime/Player, şema, araç keşfi, kayıt/kurtarma, sürüm ve test belgeleri.

Test planı: migration/backup/invalid components/undo; aynı komut ve tick'te aynı world; pause/step/stop izolasyonu, catch-up ve yanlış input/session; headless MCP ve gerçek GPU Play görüntüleri; bağımsız player ve eski Studio akışlarının regresyonu. Sonuçlar uygulamadan sonra çalışma raporuna yazılır.

Riskler: RISK-005 eşzamanlılık, RISK-006 migration/veri kaybı, RISK-008 büyük dünya maliyeti, RISK-028 platform desteği. Geçersiz runtime tick atomik reddedilir; kaynak dünya değişmez. Tam dünya kopyaları bu ilk sürümün ölçek sınırıdır.

Geri dönüş: `planning-snapshots/pre-components-runtime-0.2.zip` uygulama öncesi kaynak/metaveriyi; mevcut `dist/torutgen-studio` 0.2 binary'sini korur. Yeni dağıtım ayrı dizindedir. Kullanıcı dosyaları veya eski binary üzerine otomatik geri yükleme yapılmaz; schema-1/2 yedekleri ayrı kopyada eski sürümle açılır. Formal milestone/release kabulü verilmez.
