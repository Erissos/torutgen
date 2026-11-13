# UX kabulü — ağırlıklı ortalama > 8,6

08.11.2026 kullanıcı talimatı. İncelenen baz çizgi 0.4.0-dev.2. Beş alan eşit ağırlıklı; her satır tasarımcı %20, programcı %20, motor eleştirmeni/geliştiricisi %60. Başlangıç puanları sırasıyla 4,00 / 5,00 / 4,70 / 4,10 / 4,60; ortalama 4,48. Önceki motor kabiliyeti 6,14 değerlendirmesi ayrı kapsamdır.

8,6 üstü hedef; otomatik verilecek puan değildir. 6 tekrarlanabilir temel akış, 8 güçlü ve tutarlı günlük çalışma, 9 insan görevleriyle de sınanmış yüksek kullanılabilirliktir. Her değerlendirici gerekçe/eksik ve kanıtı belirtir. Aynı incelemecinin üç meslek perspektifi kullanması üç bağımsız insan değerlendirmesi gibi sunulmaz.

| Alan | Ürün ve otomasyon kabulü | İnsan görevi |
|---|---|---|
| İlk kullanım/proje | Yeni/son/örnek proje; dosya seçici; kayıpsız kayıt/yeniden açma; AI bağlantı yardımcısı; yerinde rehber | Örneği aç, bir değişiklik yap, kaydet ve oyna; yardım almadan 10 dk |
| AI denetimi | Gerçek bağlantı; görev adı/kapsam/ilerleme; uygulandı/doğrulandı/kaydedildi ayrı; okunabilir diff; güvenli iptal ve çatışma çözümü | Ajanın değiştirdiği nesneleri bul; bir görevi araya giren insan değişikliğini kaybetmeden geri al |
| Sahne/çalışma alanı | Translate/rotate/scale; local/world/snap; nested seçimde doğru dönüşüm; komut keşfi; görev düzenleri; keyboard/focus | On nesne üzerinde düzenle ve tek adımda geri al; kısayol/metin odağı karışmasın |
| Varlık/davranış | File/drop import, önizleme/arama/ilerleme; tipli bileşen ve parametre formları; kaynak/bağımlılık hata yönlendirme | Referans GLB (<=10 MiB), collision ve davranış bağla; 3 dk içinde Play |
| Geri bildirim/erişim | Sahne/script/kurtarma ayrı; taslak koruma/restore; hatadan satıra git; keyboard ve erişilebilir isim/durum; %150–200 ölçek | Kayıt/derleme/çakışma hatasını çöz; temel akışı klavyeyle tamamla; taslak kaybı olmasın |

İnsan pilotu küçük/nitel: beş katılımcıyla görev tamamlama (en az 4/5 yardımsız), süre, hata, yardım ve algılanan zorluk kaydı. Başarı eşiği genellenmiş istatistik kanıtı değildir. Başlangıç ölçümü ve yeni sürüm görevleri eşdeğer olmalı; öğrenme etkisi raporlanmalı. Katılımcılar henüz atanmadı; isim veya görüşme yapılmış gibi kayıt oluşturulmaz. Erişilebilirlik testinin native klavye/Windows yardımcı teknoloji kısmı otomatik widget testiyle aynı sayılmaz.

Araştırma: [Microsoft Human–AI](https://www.microsoft.com/en-us/research/blog/guidelines-for-human-ai-interaction-design/), [NNG heuristics](https://www.nngroup.com/articles/ten-usability-heuristics/), [Godot layouts](https://docs.godotengine.org/en/stable/tutorials/editor/customizing_editor.html), [Unity import](https://docs.unity.com/en-us/engine/6000.0/manual/assets-and-media/import-assets/importing-assets), [W3C contrast](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html), [W3C focus](https://www.w3.org/WAI/WCAG22/Understanding/focus-not-obscured-minimum.html). WCAG web ölçütleri native üründe tasarım referansıdır; uyumluluk sertifikası ilan edilmez.

Karar, risk ve rollback: [ADR-0020](../05-governance/ADR-0020_UX_PRODUCTION_WORKFLOW.md). Uygulama sonuçları ve eksikler sürüm kanıtına işlenmeden bu kabul kapatılamaz.
