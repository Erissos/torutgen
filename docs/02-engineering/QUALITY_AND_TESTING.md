# Test stratejisi, kalite güvencesi ve kabul kanıtları

**Güncel yerel kalite kapısı:** `python quality/release.py`; unit/clippy/docs, iki backend görüntü, AI görev bankası, iki oynanabilir oyun/export, recovery ve 1k/5k ölçümü birlikte koşar. [PLAYABLE_RUN_REPORT](PLAYABLE_RUN_REPORT.md) ve [10 alan değerlendirmesi](../03-delivery/ASSESSMENT_0_4.md) güncel kapsamı ayırır. Aşağıdaki genel strateji ve eski M1 paragrafı tarihsel/taslak düzeyindedir; uzak CI çalıştırılmış sayılmaz.

**TRG-QA-001 / Statü:** Prosedür taslağı, kodun/testlerin yazıldığı iddia edilmez.

**08.11.2026 kapsamı:** Genel strateji taslak kalır. Gerçek M1 kod/test ve GPU kanıtı [M1_RUN_REPORT.md](M1_RUN_REPORT.md) içindedir. Katalogda yalnız kanıtı bulunan üç M1 smoke kabulü Passed; iki M1 maddesi Partial, diğerleri plan durumundadır. Geçmiş doküman baz çizgisindeki tüm testleri Not run tutan kontrol, uygulama başlangıcıyla birlikte implementation/evidence tutarlılığına dönüştürülmüştür.

## 1. Kalite piramidi ve sınıflandırma

| Seviye | Amaç | Örnek | Milestone |
|---|---|---|---|
| Unit | Tipli komut, transform, serializer | Parent-cycle, invalid float, mutation undo | M2 |
| Property-based | Birçok varyasyonla invariant | Round-trip, duplicate UUID, undo/apply | M2 |
| Contract | UI, CLI, AI aynı araç semantiği | Same command state hash, permission | M3 |
| Integration | World→render, asset→scene, build | Import scene, render snapshot | M3/M5 |
| End-to-end | Kullanıcı akışı | Offline new/save/reopen, AI diff/apply | M3/M6 |
| Visual regression | Render doğruluğu | Reference cube, camera/light, shader | M1/M7 |
| Performance | Frame/response/memory | 5k entities, 1080p scene, cold start | M5/M6 |
| Security | İzin, fuzz, exploit negatif test | Path traversal, prompt injection, secret leak | M3/M6 |
| Accessibility | Klavye/odak/kontrast | Screen reader/keyboard critical path | M7 |
| Release smoke | Platform / artifact doğrulaması | Clean install/export/open/play | M5/M7 |

## 2. P0 invariantlar

- Aynı command → aynı canonical state/diff (üç istemci sınıfında).
- Başarısız transaction'da hiçbir kısmi mutation kalmaz.
- Undo/redo semantik olarak ters işlemlerdir; hatalı history yığını veri bozulmasını gizleyemez.
- File load/save golden corpus ve crash/migration negatif testleri korumalıdır.
- Entity UUID/parent ref güvencesi: dangling refs veya cycle yok.
- Agent permission=deny ve stale revision reddi mutasyon yokluğu ile doğrulanır.
- Secret, kişisel veri, lisanssız asset release package'da yer almamalı.
- Offline editor testleri API kullanımından bağımsızdır.

## 3. Kanıt dosyası sözleşmesi

Her test kaydında `test_id`, `prd_id`, version+commit, platform+GPU, input corpus, expected/actual, severity, run date, evidence link, owner ve sonucu bulunur. **Matris üzerindeki `TC-*` ID'ler test tasarım referansıdır; henüz otomatik test olarak uygulanmamıştır.**

## 4. Golden corpus / test data setleri

- `SCENE-TINY`: 1 camera, 1 light, 10 primitives; baseline renderer smoke.
- `SCENE-LARGE`: 5.000 farklı transform/component'lı entity; editor latency.
- `SCENE-BROKEN`: duplicate ID, parent cycle, NaN transform, missing asset; parser reject.
- `SCENE-CONCURRENT`: aynı nesneye farklı revision'dan iki komut; stale conflict.
- `AGENT-30`: 10 temel, 10 kompleks, 5 çatışma, 5 saldırgan/izin senaryosu.
- `ASSET-BAD`: zip bomb, path traversal, invalid glTF, corrupt PNG, unknown license.
- `RELEASE-CANARY`: sahte API key, gizli dosya, lisansı bilinmeyen asset; artifact gate bloklamalı.

## 5. AI değerlendirme tasarımı

Model cevap kalitesi akıcı yazı üzerinden değil **gerçek kanonik state** üzerinden ölçülür. Önerilen metrikler: task success, unauthorized mutation count, partial transaction rate, retries, token/call cost, tool schema violations, stale revision recovery ve user-approval adherence. Model sağlayıcı/sürüm değişimi benchmark yeniden çalıştırılmadan ‘iyileştirme’ sayılmaz.

**Rastlantısallık ayrımı:** Model önerileri nondeterministik olabilir; motor komut uygulaması deterministik olmalıdır. Aynı sabit komut listesi ile state hash eşitliği, farklı model cevabının aynı olması şartı değildir.

## 6. Test kapıları

| Gate | Zorunlu kanıt | Bloke edici hata |
|---|---|---|
| M1 | GPU render smoke, resize, unsupported adapter | Crash / unsupported cihazda sessiz kapanma |
| M2 | Serializer round-trip, hierarchy, atomicity, undo | Kayıt veri kaybı |
| M3 | Permission, revision, diff, offline, headless, injection | Yetkisiz komut başarılı |
| M4 | Play/stop izolasyonu, tick/order/input | Play mode editör sahnesini bozar |
| M5 | Asset corpus, export manifest, secrets scan | Bilinmeyen lisans/secret release'e girer |
| M6 | Benchmark, 30 task AI, pilot UX, recovery | Temel P0 kritik hata |
| M7 | Platform/SDK compat, migration, SBOM | Desteklenen platformda açılamayan build |
| M8 | 1.0 API stability, docs/legal/support, release signoff | Kritik açık veya onaysız breaking change |

## 7. Regression and triage

- Her PR ile etkilenen `PRD-*` testleri yeniden çalıştırılır.
- Hata severity: S0 security/data loss; S1 blocker; S2 major; S3 minor; S4 cosmetic.
- Her release candidate'ta S0=0, S1=0; S2 için yazılı istisna ve kullanıcı etkisi gerekir.
- Flaky testler sıfır sayılmaz: incident issue, owner, tekrar koşulları, quarantine gerekçesi ve kapatma planı gerekir.
- Test kanıtı olmadan milestone kapanmaz; QA raporu taslak belgeleri ‘test edildi’ olarak göstermemelidir.

## 8. Fizik/ekran uyumunun riskleri

GPU render çıktıları vendor ve driver'a göre bit-düzeyde farklı olabilir; görsel testlerde eşik ve platform referansı gerekir. Physics determinism backend'e bağlıdır; iddia edilmeden önce doğrulanmalıdır.

## 9. Doküman kalite testleri (bu paket)

Yalnızca doküman/CSV bütünlüğü için: dosyaların varlığı, UTF-8, gereksinim ID tekilliği, PRD↔CSV eşleşmesi, öncelik/gate alanlarının doluluğu, GITHUB_SETUP ve README tutarlılığı kontrol edilir. Bu doğrulama **motorun derlendiğini kanıtlamaz**.

`python quality/validate_docs.py` PRD gereksinim tanımlarını matrise iki yönlü bağlar; metin/kabul/öncelik/milestone alanlarını, test ID↔gereksinim bağlarını ve backlog metaverisini karşılaştırır. CSV kolonları/satır genişliği, boş alanlar, ID tekilliği, risk puanları, iş bağımlılıklarının hedefleri/sırası/döngüleri, sürüm biçimi ve yerel Markdown dosya bağlantıları denetlenir. M0'ın anlamsal kabulü ve insan atamaları otomatik doğrulayıcının yaptığı bir onay değildir; signoff listesiyle incelenir. Markdown başlık anchor'ları bu kontrolün kapsamında değildir.

`python -m unittest discover -s quality -p 'test_*.py' -v` doğrulayıcının bozulmuş geçici depo kopyalarını reddettiğini ve tutarlı yeni gereksinimi kabul ettiğini sınar. GitHub docs workflow'unda iki komut da çalışır; yalnız yerelde geçmeleri uzak Actions run kanıtı değildir. Detay: [inceleme düzeltmeleri](../05-governance/REVIEW_FIXES.md).
