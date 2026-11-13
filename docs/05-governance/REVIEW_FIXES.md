# İnceleme düzeltmeleri — REV-2026-11-07-01

**Tarihsel kayıt:** Aşağıdaki durum 07.11.2026 düzeltmesine aittir. 08.11.2026'da kullanıcı talimatıyla M1 motor uygulaması başlamıştır; güncel durum README ve M1_RUN_REPORT'tadır. Önceki test/araç zinciri ifadeleri bugünün durumu olarak okunmamalıdır.

**Durum:** Yerel düzeltmeler; M0 açık, ADR onayları bekliyor. Kimse sorumlu olarak atanmadı. Motor sürümü `0.0.0`; doküman çalışma sürümü `0.1.1`, henüz etiketlenmedi.

| Gereksinim / risk | Değişiklik | Etkilenen dosyalar | Kabul / test planı | Risk ve geri dönüş |
|---|---|---|---|---|
| PRD-OPS-003, PRD-ENG-002, PRD-SCN-004 | M0 tasarım kabulü; renderer M1, Core testleri M2 | README, PRD, ARCHITECTURE, ROADMAP, karar kaydı | Fazların giriş/çıkışlarını birlikte incele; M0 hiçbir onayı otomatik kazanmaz | Tasarım onayı fizibilite sanılabilir; açık faz ayrımı korunur. Geri dönüş önceki bundle içeriğidir |
| PRD-OPS-001, PRD-OPS-002 | PRD↔matris iki yönlü; alanlar ve test/backlog bağlantıları karşılaştırılır | quality/validate_docs.py, quality/test_validate_docs.py, docs-quality.yml | Gerçek baseline geçmeli; bozuk ID, eksik gereksinim, çelişen alan, CSV hatası, cycle ve bozuk link reddedilmeli | Daha sıkı kontrol geçmiş hataları açığa çıkarabilir; hatayı düzelt veya sözleşme değişikliğini ayrıca incele |
| PRD-OPS-001 | Bağımlılıklar iş ID'si veya önceki milestone gate'i olarak açık yazılır | BACKLOG, teslimat politikası | Tüm hedefler mevcut; döngü ve gelecekteki gate bağımlılığı yok; atama olmadan Ready/M0 signoff yok | Tahminler taslaktır, takvim değildir; geri dönüş önceki CSV'dir |
| PRD-SCN-006, PRD-SCN-004, RISK-006 | Eski prototip için ayrı kayıt/kalıcılık düzeltmesi | Paket kökündeki legacy çalışma kopyası | Orijinal arşiv korunur; overwrite ve kayıt hatasında scene/history/revision değişmezliği için Rust regresyon testleri | Rust derlemesi araç zinciri yoksa doğrulanmış sayılmaz; orijinal ZIP geri dönüş kaynağıdır |

## Belge kontrolünü çalıştırma

Depo kökünde:

```powershell
python quality/validate_docs.py
python -m unittest discover -s quality -p 'test_*.py' -v
```

Regresyon testleri geçici depo kopyaları üzerinde çalışır. Engine test kataloğundaki 101 kayıt hâlâ `Not implemented / Not run` durumundadır; bu Python kontrolleri motor testleri değildir. GitHub Actions çalışması ve renderer/oyun çalıştırma bu kayıtla kanıtlanmış olmaz.

Yerel doğrulama: belge bütünlük kontrolü ve doğrulayıcının 32 regresyon testi başarılıdır. Eski prototipin ayrı çalışma kopyasında 6 Core ve 5 CLI testi eklendi; Rust araç zinciri bulunmadığı için bunlar çalıştırılmadı. Çalışma kopyası paket kökünde `legacy/prototype-fixed/AI_Engine/`, değişiklik kaydı bu klasörde `FIXES_TR.md` dosyasıdır.

## Paket ve geri dönüş

`torutgen.git.bundle` ve `docs/v0.1.0` ilk baz çizginin değişmez kaynağıdır; çalışma klasöründeki düzeltmeler otomatik olarak eski bundle'a dahil değildir. Güncel dosyalar `repository/` içindedir. Yeni commit/tag üretildiği iddia edilmez. Paket manifesti ve SHA-256 listesi çalışma klasörüne göre ayrıca güncellenir.
