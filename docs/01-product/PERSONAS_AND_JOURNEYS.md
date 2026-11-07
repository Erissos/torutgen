# Personalar, işler ve kullanıcı yolculukları — keşif hipotezleri

**Statü:** Araştırma başlamadı. Aşağıdaki kişilerin gerçek kullanıcı görüşmesiyle doğrulandığı iddia edilmez. Bu belge `TRG-PRD-001` ile birlikte okunur.

## Segment, davranış ve değer hipotezleri

| Profil | Birincil JTBD | Zaman/maliyet baskısı | İlerleme göstergesi | Başlıca risk |
|---|---|---|---|---|
| Solo indie developer | Tekrarlı sahne kurgusunu hızlandır | Küçük bütçe, az ekip | İlk oynanabilir prototip | Motor ekosisteminin dar olması |
| Small-studio technical designer | Sahneleri ekip içinde güvenle yinele | İnceleme ve regresyon | İncelemeli diff + geri alma | Git merge çatışması |
| Technical artist | Assetleri kalite ve haklarıyla takip et | Polycount, lisans, materyal | Import'tan export'a provenance | Asset telif belirsizliği |
| AI workflow builder | Güvenilir araç komutu çalıştır | Agent API tutarlılığı | Denetlenebilir görev başarı oranı | Prompt injection / side effect |
| New game developer | GUI üzerinden ilk oyun deneyimi | Öğrenme eğrisi | 15 dk içinde kaydedilmiş sahne | Hata mesajlarının karmaşıklığı |
| Engine maintainer / QA | Kök nedenle sorun çöz | Çoklu platform kalite | Log, replay, benchmark | Nondeterminism |

## Denenecek 6 iş akışı

**UJ-01 — İlk kurulum (M3):** Kullanıcı indirip açar → boş sahne oluşturur → küp ekler → materyali değiştirir → kaydeder → kapatıp açar. Ölçüm: tamamlanma, tıklama sayısı, rehbere dönüş, hata, süre. Bulut AI bağlantısı olmamalı.

**UJ-02 — Önizlenebilir AI görevi (M6):** Kullanıcı ‘kalenin çevresine 12 nöbetçi kulübesi yerleştir’ der → görünen planı düzenler → dry-run diff → apply → undo. Ölçüm: hedef isabeti, istenmeyen değişiklik sayısı, maliyet, onay süresi.

**UJ-03 — Revizyon çakışması (M3):** İki farklı kaynaktan sahne düzenlemesi yarışır → ikinci değişiklik güvenli biçimde reddedilir → yeniden yükleme ve teklif. Ölçüm: lost update = 0.

**UJ-04 — Varlık kaynağı (M6):** Harici/AI modelini yükler → lisans/provenance kontrolü → import onayı → export. Ölçüm: eksik hak bilgisi olan assetlerin yayın paketinden engellenmesi.

**UJ-05 — Play/stop ayrımı (M4):** Sahne çalışır → gameplay state değişir → stop → editör durumu geri döner. Ölçüm: istenmeyen kalıcı değişiklik = 0.

**UJ-06 — Sürüm güncellemesi (M7):** Eski projeyi açar → migration dry-run ve yedek → uygulama → doğrulama → restore senaryosu. Ölçüm: veri kaybı = 0 (kabul veri setinde).

## Araştırma protokolü

- *Önce keşif:* Her ana segmentten en az 3 nitel görüşme; 3–5 kullanıcıyla görev testi küçük pilot, kesin ürün/istatistik temsili iddiası yok.
- *Ölçüm:* Görev tamamlanması, kritik hata, memnuniyet, öğrenme eğrisi, istenmeyen AI değişikliği ve bağımsız motorun benimsenme bariyerleri.
- *Başarısızlık kriteri:* Katılımcıların çoğu temel kurulumda başarısızsa M6 ‘iyi’ diye kapatılmaz; onboarding ve ürüne geri dönülür.
- *Etik:* Oyun projeleri, özel kaynak kodları ve kişisel bilgiler katılımcının onayı olmadan kaydedilmez/gönderilmez.

## Müşteri destek ve dağıtım varsayımları

Sürüm 1.0'a kadar ücret, ticari destek SLA'sı, lisans türü veya ekip sayısı **belirlenmiş değildir**. Beta katılımcı sözleşmesi ve pilot onam metni gerektiğinde hukuk incelemesinden geçmelidir.
