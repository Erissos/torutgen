# Sürümleme, dallanma ve yayın politikası

**TRG-REL-001 | Taslak.** TÖRÜTGEN proje dokümanı ve engine binary'leri **ayrı sürüm ailesi**dir.

**Güncel yerel dilim:** engine/Studio/Player `0.4.0-dev.2`, belge `0.6.0`, scene schema 4. Kanonik engine sürümü Cargo workspace ile VERSION eşitliğiyle doğrulanır. `quality/release.py` kod/belge/quality/example girdilerini ve bütün kanıt hash'lerini eşleştirir, candidate klasörde paket test eder, sonra sürümlü artifact'ı yayımlar. Önceki 0.1/0.2/0.3 klasörleri korunur. Aşağıdaki ilk-durum sütunu tarihsel başlangıçtır; yeni Git tag/remote release oluşmadı.

## 1. Versiyon aileleri

| Hedef | Format | İlk durum | Kaynak |
|---|---|---|---|
| Engine/Studio/Runtime ürün | SemVer `MAJOR.MINOR.PATCH[-prerelease]` | `0.0.0` — henüz ürün release'i yok | `VERSION` |
| Belgeler | `MAJOR.MINOR.PATCH` | `0.1.0` planlama baz çizgisi | `DOCS_VERSION` |
| Git doküman etiketi | `docs/vMAJOR.MINOR.PATCH` | Yerel `docs/v0.1.0` | Git annotated tag |
| İlk gerçek engine alpha | `v0.1.0-alpha.1` (örnek hedef) | **Oluşturulmadı** | İlk gerçek build/release sonrası |
| Scene / project dosya şeması | Ayrı major/minor | Henüz uygulanmadı | Manifest / schema registry |
| AI tool protocol / SDK | Ayrı SemVer ailesi | Henüz uygulanmadı | Generated API metadata |

**SemVer:** `0.x` aktif geliştirmedir; 1.0 public API'yi açıkça belirler. 1.x uyumluluk sözleşmesi belgelenmeden kararlı sürüm ilan edilmez. Bir sürüm etiketi daha sonra yeniden hedeflenmez, yayımlanmış artifact değiştirilmez.

## 2. Dallanma modeli: trunk-based

- `main`: tek ana dal; korumalı ve her commit merge kabul kriterlerini sağlar.
- Kısa ömürlü dallar: `feat/<issue>-<slug>`, `fix/<issue>-<slug>`, `docs/<issue>-<slug>`, `chore/<issue>-<slug>`, `spike/<issue>-<slug>`.
- `release/<version>` yalnız uzun süreli RC stabilizasyonuna ihtiyaç varsa, kararlaştırılmış süreyle açılır; varsayılan olarak uzun ömürlü `develop` yoktur.
- Merge stratejisi **squash**; linear history, doğrulama sonrası delete source branch.
- Üretim dağıtımına giden değişiklikler PR, linked issue, req/test/evidence ve changelog incelemesi taşır.

## 3. Commit biçimi

[Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/) önerilir:

- `docs(prd): define scene revision acceptance`
- `feat(renderer): add basic depth pass` (gerçek implementasyon sonrasında)
- `fix(scene): reject cyclic hierarchy`
- `refactor(core)!: change scene component schema` + `BREAKING CHANGE:` notu.

**Docs tag’i engine feature olarak gösterilmez.** Engine release notunda gerçek implementasyon ve test kanıtı bulunur.

## 4. Versiyon artışı kararı

| Değişiklik | Engine 1.x | Engine 0.x | Documents |
|---|---|---|---|
| Geriye dönük uyumlu bugfix | PATCH | PATCH/uyum raporu | Patch düzeltme |
| Yeni geriye uyumlu public API | MINOR | Sonraki minor (kararsız API) | Minor kapsam ekleme |
| Kırıcı public API | MAJOR | Proje kararına göre 0.minor artışı ve migration | Major normatif doküman değişimi |
| Eksik API yok, sadece plan değişikliği | Engine sürümü yok | Engine sürümü yok | Docs version artışı |
| Schema/protocol migration | Ayrı kendi şema sürümü + uyumluluk matrisi | Aynı | Dokümantasyona işlenir |

## 5. Release promotion hattı (gelecek engine)

`feature branches → PR CI → main CI → version freeze → RC tag → platform smoke / security / legal → artifact SHA & provenance → human signoff → immutable release → monitoring/rollback`.

M0 docs için ilk yerel release yalnız **annotated Git docs tag** ile temsil edilir. GitHub Release sayfası repo olmadan mevcut değildir.

## 6. Gate checklist (engine çıkışı)

- [ ] PRD kapsamı ve release milestone kanıtları tamamlandı.
- [ ] S0/S1 hata bulunmuyor; açık S2 yazılı istisnalı.
- [ ] Schema/protocol/sdk compatibility matrix güncel.
- [ ] Cargo lockfile / SBOM / license ve dependency scan kanıtı var (engine kodu oluştuğunda).
- [ ] Secret scan, threat model, asset provenance/legal kontrolü tamam.
- [ ] Supported OS / GPU smoke testleri gerçek cihazlarda geçti.
- [ ] Crash/failure recovery; undo, migration, offline ve headless smoke geçmiş.
- [ ] Build artifact hash, source commit, toolchain, platform ve imza kayıtlı.
- [ ] CHANGELOG ve release note doğru; dokümanlar, örnek proje, kullanım şartları hazır.
- [ ] Release owner ve security approver karar kaydı var.
- [ ] Rollback senaryosu önceden çalışılmış, eski artifact değişmeden saklanıyor.

## 7. Rollback ve hotfix

- Engine binary rollback, proje dosya migration'ından ayrı yönetilir. Kullanıcının dosyası yeni şemaya geçtiyse eski engine'nin otomatik açması garanti değildir.
- Hotfix: `fix/<issue>` PR, test, `x.y.(z+1)` tag, uygun artifact ve not.
- Acil güvenlik çıktısı ayrı private advisory ve kontrollü açıklama ister.
- Tag yeniden kullanımı veya force-push **yasak** (açık izlenebilir istisna süreci olmadan).

## 8. Sürüm kaydı / compat matris örneği

| Engine | Project Schema | Scene Schema | AI Protocol | SDK | Destek |
|---|---|---|---|---|---|
| `0.0.0` | Yok | Yok | Yok | Yok | Planlama, çalıştırılabilir artifact yok |
| `v0.1.0-alpha.1` | TBD | TBD | TBD | TBD | Gelecekte hedef, yayınlanmadı |

## 9. GitHub uygulaması ve plan kısıtları

- Private repo üzerinde **ruleset/branch protection** kullanımı GitHub hesabının plan/organizasyon yetkilerine bağlı olabilir. GitHub'ın mevcut kurallarına göre private rulesets özellikle GitHub Pro/Team/Enterprise planlarında desteklenir; GitHub Free private için gerekli korumanın gerçekten sağlandığı ayrıca doğrulanmalı.
- `docs/v0.1.0` bu pakette **yerel Git etiketidir**; GitHub'a push edilmedikçe GitHub tag/release değildir.
- Repo oluşturulduktan sonra tag push, ruleset, CI checks, Merge ve Actions izinleri ayrı ayrı test edilir.

Resmi kaynak: https://semver.org/spec/v2.0.0.html, https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets
