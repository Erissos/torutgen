# TÖRÜTGEN — Güvenlik bildirimi (taslak)

**Gizli repo.** Güvenlik açığı ayrıntılarını herkese açık Issue/PR, sosyal medya veya dış servise göndermeyin.

## Bildirim ve sınıflandırma

- Tercih: GitHub private vulnerability reporting, depo plan ve ayarları izin veriyorsa etkinleştirilir.
- İkinci kanal: Repo yöneticisine **özel** GitHub kanalıyla bildirim; kişisel/alternatif e-posta adresi henüz onaylanmadığı için burada belirtilmiyor.
- İçerik: etkilenen sürüm/commit, tekrarlama adımları, etki, PoC'nin güvenli açıklaması, geçici önlem.
- Ciddiyet: kritik (RCE/anahtar sızdırma), yüksek (izinsiz dosya/araç), orta (proje veri bozulması), düşük (sınırlı etki) — risk değerlendirmesi ayrıca yapılır.

## Sorumlu açıklama politikası

- İhbar sonrası kişisel veri, oyun kaynak dosyaları ve API anahtarları gereksiz yere toplanmaz.
- Düzeltme geliştirilmeden ve koordineli açıklama kararı alınmadan hassas detaylar açıklanmaz.
- Resmi ürün destek/garanti veya cevap süresi taahhüdü **henüz yok**.
- İlk sürümler stabil ürün olarak dağıtılmaz; güvenlik kapıları geçilmeden public release yapılmaz.

Detaylı model: `docs/02-engineering/SECURITY_AND_PRIVACY.md`.
