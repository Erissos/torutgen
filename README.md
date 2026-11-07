# TÖRÜTGEN

**AI-native, bağımsız oyun motoru ve editörü — ürün tanımı ve yönetim deposu**

> **DURUM: PLANLAMA / DOKÜMANTASYON — ÇALIŞAN MOTOR SÜRÜMÜ YOK.** Bu depodaki belgeler uygulanacak sistemi tarif eder; yapılmış veya test edilmiş bir özellik iddiası değildir.
>
> **GİZLİ / PRIVATE:** Bu içerik yalnızca yetkili proje katılımcıları içindir. Henüz açık kaynak lisansı verilmemiştir.

| Alan | Değer |
|---|---|
| Ürün adı | **TÖRÜTGEN** |
| GitHub depo adı | `torutgen` (GitHub depo adında Türkçe karakter kullanılmaz) |
| Ürün tipi | AI-native, genel amaçlı, öncelikle 3B, ileride 2B destekli oyun motoru |
| Çekirdek yaklaşımı | Rust; kendi sahne, runtime, render orkestrasyonu, editör ve AI komut altyapısı |
| Render tabanı | Öneri: `wgpu` (düşük seviye GPU erişimi; hazır oyun motoru değil) |
| İlk hedef kullanıcı | Bağımsız geliştiriciler ve küçük oyun ekipleri |
| İlk hedef platform | Windows 11 x64 geliştirme editörü; diğerleri aşamalı |
| GitHub görünürlüğü | **PRIVATE, oluşturma aşaması henüz tamamlanmadı** |
| Motor sürümü | `0.0.0` — ürün henüz uygulamaya alınmadı |
| Dokümantasyon sürümü | `0.1.0` — onay bekleyen ilk esas tanım |
| PRD | [`docs/01-product/PRD.md`](docs/01-product/PRD.md) |

## Yönetici özeti

TÖRÜTGEN, yapay zekânın editördeki bütün işlemleri **tanımlı, tipli, doğrulanabilir ve geri alınabilir araç komutları** üzerinden gerçekleştirdiği bağımsız bir oyun geliştirme ortamıdır. İnsan kullanıcı ile AI ajanı aynı iş modeli ve komut otoritesini paylaşır. Serbest metin ile doğrudan kaynak kod/özel dosya ezmek, motorun varsayılan düzenleme protokolü değildir.

**Farklılaştırıcı:** doğal dil → plan → önizlenebilir değişiklik seti → yetki kontrolü → atomik uygulama → doğrulama → geri alma → gözlemlenebilir sonuç. **Motor, AI servisi olmadan da kullanılabilir.**

## Belgeler / başlangıç sırası

1. [`PRD.md`](docs/01-product/PRD.md) — hedefler, kapsam, detaylı gereksinimler, ölçülebilir kabul kriterleri.
2. [`ARCHITECTURE.md`](docs/02-engineering/ARCHITECTURE.md) — katmanlar ve sistem sınırları.
3. [`AI_AGENT_PROTOCOL.md`](docs/02-engineering/AI_AGENT_PROTOCOL.md) — insan/AI ortak komut sözleşmesi.
4. [`ROADMAP.md`](docs/03-delivery/ROADMAP.md) — kapılar, bağımlılıklar, milestone tanımları.
5. [`VERSIONING_AND_RELEASES.md`](docs/03-delivery/VERSIONING_AND_RELEASES.md) — SemVer, şema versiyonları, release ve rollback.
6. [`GITHUB_SETUP.md`](docs/03-delivery/GITHUB_SETUP.md) — private repo ve kuralları.
7. [`DECISIONS_AND_OPEN_QUESTIONS.md`](docs/05-governance/DECISIONS_AND_OPEN_QUESTIONS.md) — kesinleşmiş öneriler / onay bekleyen kararlar.

Tam dosya indeksi: [`DOCUMENT_INDEX.md`](DOCUMENT_INDEX.md).

## İlk kalite kapısı

**M0: Architecture & product baseline** ancak PRD ve ADRes onaylandıktan, repo özel oluşturulduktan, tehdit modeli ve benchmark donanımı tanımlandıktan sonra kapanır. İlk kod commit'i bu kapıdan sonradır.

## Repo çalışma modeli

- `main`: tek bütünleşme dalı; kısa ömürlü `feat/`, `fix/`, `docs/`, `chore/`, `spike/` dalları.
- Commitler: [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/).
- Motor sürüm etiketi (ileride): `vMAJOR.MINOR.PATCH[-prerelease]`.
- İlk belgeler için yerel Git etiketi: `docs/v0.1.0`; bu **motorun yayımlanmış sürümü değildir**.
- Onay akışı, imza, ekip review ve CI kontrolleri: `GITHUB_SETUP.md` içindeki plan/fazlara göre.

## Yetki ve gerçek durum

Bu paket, özel GitHub deposunu **oluşturulmuş gibi göstermiyor**: mevcut ChatGPT GitHub bağlantısı yeni repo oluşturma eylemi sunmuyor. Hazır Git bundle ve CLI komutları paketin `GITHUB_IMPORT_README.md` dosyasındadır. Gerçek erişim, depo ayarları ve branch kuralları GitHub üzerinde ayrıca uygulanıp doğrulanmalıdır.
