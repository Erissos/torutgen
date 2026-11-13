# ADR-0021 — Fizik gövdelerinin hiyerarşiyle birlikte çalışması

08.11.2026; 0.6.0-dev.2 geliştirmesi. PRD-SCN-002/003/004/009, PRD-EDT-002/009/010; M2–M3, D1–D2. Kullanıcının ebeveyn sistemi ve profesyonel motor talebinin devamıdır. İnsan atanmaz. 0.6.0-dev.1 ve kanıtları korunur.

Sorun: kök zorunluluğu karakteri/dinamik gövdeyi gruplamayı engeller. Fizik dünya pozunu doğrudan yerel transform'a yazmak bu kontrol kaldırıldığında çift ebeveyn dönüşümü üretir. Ayrı gövdesi olmayan alt collider'ı bağımsız sabit gövde olarak hareket ettirmek de üst fizik gövdesiyle aynı adımda çalışmasını engeller.

Karar: Rapier fizik dünya pozunun otoritesidir. Kaynak/Motion/script transform'u yereldir; adım öncesi dünya hedefi hesaplanır, adım sonrası sonuç nihai ebeveyn dünyasına göre yerele çevrilir. Karakter girdisi/gravity ve velocity dünya eksenlerindedir. Yerel script alanları korunur; ayrıca world_position/world_rotation ve actors.world_position sunulur. Ayrı Rigidbody taşıyan alt nesne bağımsız gövdedir; ebeveyn ilişkisi fizik eklemi veya kaynak değildir.

Ayrı Rigidbody taşımayan collider en yakın üst Rigidbody'nin bileşik şeklidir; temas kimliği collider nesnesidir. Ayrı sabit gövde gerekiyorsa mevcut Fixed Rigidbody açıkça eklenir. Bu, eski örtük sabit alt collider davranışını değiştirir; kaynak formatı/schema 4 aynı kalır, dağıtılan Player motor sürümüne sabitlenir. Eski nested collider davranışına dönüş önceki binary/ZIP/snapshot ile mümkündür. Mevcut kök örneklerin semantiği değişmez.

Hareketli gövde/karakterin üst dünya dönüşümü pozitif uniform ölçekli TRS olmalıdır; shear ve runtime fizik ölçeği değişimi açık hatadır. Sabit/compound şekillerin mevcut sphere/capsule/mesh sınırlamaları sürer. Kaynak/editor hatalı dünya dönüşümünü sessizce yaklaşık yazmaz. Runtime hata kaynak/undo/disk değiştirmez; fizik arızasından sonra Stop/restart gerektiren mevcut sözleşme korunur.

Kabul: döndürülmüş/ölçekli grup altında karakterin duvara çarpması/zemin/zıplama; dinamik gövdenin doğru dünyada düşmesi; ebeveyn hareketi, bağımsız gövdeler ve UUID sırasından bağımsız yerel dönüşüm; bileşik collider temas kimliği/aynı adım hareketi ve silme; deterministic replay/Stop/source izolasyonu. AI/public MCP reparent→Play→kontrol→export→bağımsız Player GPU akışı iki backend'de sınanır. Yeni kontrol mevcut release kapısına girer. Hareketli gövde üstüne bırakma görünür hata yerine işlevsel olur; %200 yerleşim ve önceki regresyonlar korunur.

Risk: kütle/temas değişimi, nonuniform üst ölçek, fizik/yerel otorite karışması, UUID sırası ve parent/child silme. Kabul geçmeden dağıtım aktif sürüme geçirilmez; scope daraltılarak başarılı gösterilmez. Resmi 8,6 UX kabulü insan görev kanıtı olmadan kapanmaz.
