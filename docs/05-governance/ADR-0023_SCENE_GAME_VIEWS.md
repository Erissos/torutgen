# ADR-0023 — Ayrı Sahne / Oyun görünümü ve Play denetimi

08.11.2026; 0.6.0-dev.4. PRD-EDT-001/002/007/008/010, PRD-RNT-008, PRD-AI-020; M2–M4, D1–D2. Kullanıcının profesyonel editör ve beş UX alanı talebine göre uygulanır. İnsan atanmaz; önceki 0.6.0-dev.3 korunur.

Sorun: tek viewport Play'de zorunlu oyun kamerasını kullanır. Simülasyon silmeleri düzenleme seçimini kaybettirir. Sahneye bakmakla oyun girdisi vermek aynı yüzeydedir.

Karar: görünür Sahne / Oyun sekmeleri ve aynı public görünüm komutları. Play Oyun'a geçer fakat klavyeyi kendiliğinden ele almaz. Oyun girdisi yalnız görünür Oyun'a açık tıklama ve modal/metin odağı yokluğunda kabul edilir; Esc, sekme/modal/odak kaybı girdiyi bırakır. Sahne Play sırasında canlı dünyayı salt okunur, ayrı geçici editör kamerasıyla gösterir. Kamera gezinmesi/odaklama kaynak/undo/replay'i değiştirmez. Oyun stopped iken kaynak primary kamerayı önizler; Play'de runtime primary kamerayı ve HUD'ı kullanır. Oyun'da seçim/gizmo/sahne gezinmesi yoktur.

Play başlangıcındaki seçim/primary ve önceki sekme belge yolu+proje kimliğiyle korunur; Stop'ta geri döner. Simülasyonun sildiği nesne kaynakta duruyorsa seçimi kaybolmaz. Düzenleme kamerası kaynakta değişmez; geçici runtime kameraları Stop'ta atılır. Çalışırken kaynak düzenleme kilidi korunur. Frame-local UI ve doğrudan MCP start/stop aynı yaşam döngüsünden geçer.

Kabul: gerçek egui sekme/pointer/wheel ve odak bırakma; runtime değişirken kesilmeyen sahne kamera işlemi; kaynak/disk/undo/replay korunumu; runtime despawn sonrası seçim/primary geri dönüşü; durdurulmuş ve canlı primary kamera eşliği; native Vulkan/DX12 görüntü/UIA %100/%200-dar pencere ve public AI Play/Step/Stop; bağımsız Player/export regresyonları. Fiziksel Windows girdisi veya insan görev başarısı iddia edilmez.

Risk: bir kare geciken görünüm, takılı girdi, viewport dışı odak, runtime revizyonuyla iptal olan kamera ve yanlış belgeye seçim geri yükleme. Geri dönüş önceki binary/ZIP/tam kaynak snapshot. Kaynak schema 4 ve günlük v2 değişmez; 8,6 üstü insan kabulü ayrıca açıktır.
