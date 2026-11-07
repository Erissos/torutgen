# Konumlandırma ve rakip değerlendirme çerçevesi

Bu çalışma bir ürün kararıdır; bugün herhangi bir rakibin yeteneklerini doğrulayan **güncel, sistematik pazar araştırması yerine geçmez**.

## Kategoriler

- **Olgun genel oyun motorları:** Unity, Unreal Engine, Godot, başka motorlar — kapsam, ekosistem, varlık marketi ve platform olgunluğu yüksek olabilir. TÖRÜTGEN bunlarla ilk dönemde özellik adedi üzerinden yarışmayacaktır.
- **AI kod üretim asistanları:** IDE içinde kod önerisi, refactor ve agent workflow — projedeki semantik sahne niyetini motor tarafından doğrulamak doğal olarak aynı problem değildir.
- **Text-to-game / no-code üretim araçları:** Hız ve düşük giriş bariyeri sunan araçlar — izlenebilirlik, export, iç mekaniğe erişim ve lisans kontrolünde ürün bazlı kıyas gerekir.
- **AI eklentili mevcut motorlar:** Yetenekleri ve erişim şartları değişir; kör ‘ilk’ veya ‘tek’ iddiası yapılmaz.

## Ayrıştırıcı ürün kanıtları

| Kriter | TÖRÜTGEN taahhüt hedefi | Değerlendirme yöntemi |
|---|---|---|
| İnsan/AI aynı kanonik komut API | P0 | UI ve headless contract testi |
| Dry-run + semantic diff + undo | P0 | Çift yönlü işlem demo/replay |
| AI servisi olmadan editör | P0 | Offline görev testi |
| Yetki ve veri aktarımının görünürlüğü | P0 | Negatif test ve UX gözlemi |
| Asset provenance/lisans kapısı | P1 | Export öncesi kontrol |
| Proje göçü ve servis taşınabilirliği | P1 | Format/provider uyumluluk testi |

## Pazara giriş hipotezi

İlk topluluk: Rust/oyun geliştirme ile ilgilenen bağımsız geliştiriciler ve güvenilir AI editör otomasyonu isteyen teknik ekipler. Erken benimseyenler için ‘her şeyi yapar’ yerine 3 başarılı workflow kanıtı yayınlanır: 1) sahne oluştur + geri al, 2) AI diff ile yerleşim, 3) oynanabilir küçük Windows build.

## Araştırma backlog'u

Rakip özellik tablosu, fiyat/lisans, API/doküman, gerçek kullanıcı deneyimi, veri aktarımı, offline mod, AI onay iş akışı, eklenti sistemi, build/export kısıtları, güvenlik politikaları. Güncel tarih ve kaynak olmadan rakip hakkında sayısal/idari kesin iddia yazılmayacak.
