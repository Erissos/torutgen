# Editör karşılaştırması ve uygulama öncelikleri

08.11.2026; 0.6.0-dev.4. İnceleme resmi belgelerdeki iş akışlarına dayanır. Diğer motorlar yerel olarak çalıştırılmadı; performanslarıyla karşılaştırmalı benchmark yapılmadı. Kullanıcının TÖRÜTGEN'de bildirdiği hatalar önceliklidir. Bu rapor bir pazar liderliği veya 8,6 üstü UX puanı iddiası değildir.

## Motorlardan alınan somut dersler

| Referans | Belgelenen davranış | TÖRÜTGEN'e uygulanması ve açık kalan fark |
|---|---|---|
| [Unity Hierarchy](https://docs.unity.com/en-us/engine/6000.0/manual/unity-editor/editor-windows-views-reference/hierarchy-window/hierarchy) | Ağaçta sürükleyerek ebeveyn/çocuk ilişkisi; bağlamdan nesne ve boş ebeveyn oluşturma; seçim ve dal açma; kardeş sıralama | 0.6'da ebeveyne/köke bırakma, çoklu taşıma, gruplama, alt nesne oluşturma ve görünür ebeveyn alanı. Kardeşler hâlâ doğal isim sıralamasındadır; elle araya yerleştirme yok. |
| [Unreal Outliner](https://dev.epicgames.com/documentation/en-us/unreal-engine/outliner-in-unreal-engine) | DnD ile actor bağlama, arama/filtre, bağlam işlemleri, seçimi bulma ve sütunlar | 0.6'da ağaç satırı, görünürlük sütunu, çoklu seçim ve açılan seçili dal. Klasörler, gelişmiş sütun/etiket filtreleri ve seçilebilirlik kilidi sonraki iş. |
| [Unreal viewport controls](https://dev.epicgames.com/documentation/en-us/unreal-engine/viewport-controls-in-unreal-engine?lang=en-US) | RMB ile bakış; RMB+tekerlek hareket hızını değiştirir | TÖRÜTGEN'in mevcut yörünge+yakınlaşma hareketi tutarlı tek işlem olarak düzeltildi. Unreal tarzı RMB+WASD uçuş/hız seçeneği henüz yok; mevcut hareketin Unreal ile aynı olduğu söylenmez. |
| [Godot Node.reparent](https://docs.godotengine.org/en/stable/classes/class_node.html) | Uygun düğüm türlerinde global dönüşümü koruyan reparent | Yeni çoklu `reparent` dünya TRS'sini korur; seçilen üst ve alt nesneyi iki kez dönüştürmez. Döngü/shear reddedilir; tek undo ve AI erişimi aynı kernel'dedir. |
| [Godot editör yerleşimleri](https://docs.godotengine.org/en/stable/tutorials/editor/customizing_editor.html) | Yeniden boyutlandırılabilen, taşınabilen/yüzen dock'lar; kaydedilen çalışma düzeni | Mevcut üç yerleşim ve boyutlandırılan paneller korunur; 0.6 tema yoğunluğu ve profil tutarlılığını düzeltir. Tam docking/yüzen pencere henüz yok. |
| [Godot 3D iş akışı](https://docs.godotengine.org/en/stable/tutorials/3d/introduction_to_3d.html) | Sahne ağacı, inspector, W/E/R ve kilitleme/seçim araçları | Mevcut W/E/R, local/world ve snap üzerine görünür ağaç eklenir. Ortografik yönler, gelişmiş seçim kilidi ve pivot araçları eksik. |
| [VS Code renk sözleşmesi](https://code.visualstudio.com/api/references/theme-color) | Yüzey, kenarlık, metin, odak ve seçime göre anlamlı renk ayrımı | Grafit panel/input yüzeyleri, tek mavi seçim/vurgu, küçük köşe ve sıkı ölçüler. Tam tema yükleme/özelleştirme veya VS Code tema uyumluluğu sunulmaz. |

Çıkarım: profesyonellik yalnız tema değildir. Ağacın düzenlemeyi açıklaması, bırakma sonucunun öngörülebilmesi, gezinmenin kesilmemesi ve geri almanın tutarlı olması günlük üretimi doğrudan etkiler. Diğer motorların onlarca yıllık kapsamı tek sürümde tamamlanmış sayılmaz. AI için de görünür UI ile aynı tipli işlemleri kullanmak gerekir; ekranda yapılabilen bir işlem otomasyona ayrı ve kırılgan bir yol gerektirmemelidir.

## 0.6'da ele alınan kullanıcı sorunları

1. **Ebeveyn keşfi:** ağaç/simgeler, aç/kapat, sabit Sahne kökü hedefi, inspector Ebeveyn, sağ tık gruplama/alt nesne/ayırma. Dünya dönüşümü korunur. 0.6.0-dev.2 hareketli fizik/karakter gruplamasını ve bileşik colliderı gerçek dünya/yerel çözümüyle destekler; uniform üst ölçek gerekir.
2. **Sürükle-bırak:** nesne → ebeveyn/kök; model → viewport/ebeveyn; script → behavior içermeyen nesne. Önizleme mavi/geçersiz kırmızı; yalnız bırakıldığında işlem yapılır. Belge/revizyon değişirse reddedilir. Dış dosya → mevcut içe aktarım hazırlığı devam eder.
3. **Kamera:** RMB dönüş ve tekerlek tek kaynak revizyonuna bağlı işlemdir. Bitene kadar kaynak kamera yazılmaz; odak kaybı veya araya giren sahne değişikliği işlemi iptal eder. Fiziksel fare tutarlılığı ayrıca kullanıcıyla denenmelidir.
4. **Tema:** grafit yüzey, mavi seçim, ince ayırıcı, 13 px gövde, 24 px kontrol ölçüsü, çizilmiş disclosure simgesi. Ölçek/kontrast/azaltılmış animasyon korunur; authored sahnenin renkleri tema diye değiştirilmez.
5. **FPS:** çizim sonuna eklenen 16 ms kaldırılır; limit kare başlangıcından hesaplanır. VSync ve FPS sınırı ayrı ayardır. Eski paket aynı makinede 56,7 FPS ile yeniden üretildi. Yeni native ölçümler release `editor-interactions-*/report.json` dosyalarındadır; sunum hızı GPU işlem süresi veya bütün cihazlarda aynı performans anlamına gelmez.

## Sıradaki işler — öncelik ve kabul

Puanlar mevcut motorun kalite notu değildir. **Öncelik = günlük üretim etkisi %40 + bildirilen/öngörülen sürtünme %35 + diğer işleri açma etkisi %25**, her girdi 10 üzerinden mühendislik tahminidir; insan verisi gibi sunulmaz.

| Sıra | İş / faz | Etki / sürtünme / bağımlılık | Öncelik | Somut kabul |
|---|---|---|---:|---|
| 1 | Prefab ve bağlantılı sahne örneği / M2–M3, D1–D2 | 10 / 9 / 10 | 9,65 | Ortak kaynak değişimi örneklere yayılır; yerel override okunur; apply/revert/detach tek undo; AI aynı işlemleri çağırır. |
| 2 | Ayrı Scene/Game görünümü ve düzenleme güvenliği / M2–M3, D1 — 0.6.0-dev.4 dilimi uygulandı | 9 / 10 / 9 | 9,35 | Play kaynağı korur; oyun girdisi yalnız Game odağındadır; Stop sonrası düzenleme kamerası/seçim geri gelir. |
| 3 | Yerleşim ve tam docking / M3, D1 | 9 / 9 / 9 | 9,00 | Sekme taşıma, dock/undock ve profil kaydı; 1000×680–%200 ölçekte panel kaybolmaz; geri sıfırlama erişilir. |
| 4 | Proje dosya ağacı ve varlık referansları / M2–M3, D1–D2 | 9 / 9 / 8 | 8,75 | Klasör/type arama; yeniden adlandır/taşı referansları korur; kullanım yerlerini bul; import hatası kaynağa yönlendirir. |
| 5 | Kamera gezinme tercihleri ve ortografik görünümler / M3, D1 | 9 / 9 / 7 | 8,50 | Orbit/freelook seçimi, RMB+WASD/hız, pan; altı yön/ortografik; modal/odak değişiminde takılı tuş veya sıçrama yok. |
| 6 | Hiyerarşi sırası, klasör ve seçilebilirlik / M2–M3, D1 | 8 / 8 / 8 | 8,00 | Önce/sonra bırakma göstergesi, kalıcı kardeş sırası, görünürlük/seçim kilidi, dal işlemleri; 5k satır sanallaştırması korunur. |
| 7 | Materyal ve ışık üretim araçları / M2–M3, D2 | 8 / 8 / 7 | 7,75 | Kaynak materyal/doku slotları, canlı önizleme, kopyala/ata ve tek undo; PBR parametreleri AI'dan keşfedilir. |
| 8 | Klavye/erişilebilir odak ve kullanıcılı görev deneyi / M3, D1 | 9 / 7 / 6 | 7,55 | Temel proje→nesne→asset→davranış→Play görevleri süre/başarı/yardımla kaydedilir; klavye odağı görünür. Katılımcı atanmaz. |
| 9 | Çok dosyalı AI değişikliği ve dosya geri alma / M2–M3, D1–D2 | 9 / 6 / 7 | 7,45 | Teklif kod+sahne+varlık farkını gösterir; çatışmalı dosya ezilmez; iptal ve atomik sınırlar görünür; yerel audit. |
| 10 | Gerçek CPU/GPU zaman çizelgesi / M1–M3, D2 | 8 / 6 / 8 | 7,30 | Present bekleme ile CPU hazırlık ve GPU pass süreleri ayrılır; seçimli örnekleme ve tekrarlanabilir sahne ölçümü. |

0.6.0-dev.4, 2. satırı ayrı görünüm/odak/kaynak izolasyonu, gerçek runtime despawn seçimi restore ve iki backend native/Player kapısıyla uygular; insan görev kabulü açık kalır. Prefab, docking ve proje ağacı kapsamı tamamlanmış sayılmaz. [ADR-0023](../05-governance/ADR-0023_SCENE_GAME_VIEWS.md).

İlk dilimin testleri: Rust gerçek egui pointer/wheel ve dönüşüm kernel regresyonları; iki backend native public MCP/tema/FPS; mevcut asset/script/task/recovery/5k/replay/export kapısı. Dünya dönüşümü için shear yaklaşık yazılmaz, hata gösterilir. `SetParent` geriye uyumluluğu korunur; yeni UI `reparent` kullanır. Sonraki büyük dilimler ayrı ADR/kabul güncellemesiyle uygulanır.

Bağlar: [ADR-0020](../05-governance/ADR-0020_UX_PRODUCTION_WORKFLOW.md), [SDK](PLAYABLE_SDK.md), [güncel UX raporu](UX_RUN_REPORT.md), [8,6 kabulü](../04-design/UX_ACCEPTANCE_8_6.md).
