# TÖRÜTGEN — Threat model, güvenlik ve mahremiyet tasarımı

**TRG-SEC-001 / Statü: Öneri, güvenlik incelemesi bekliyor.** Buradaki önlemler uygulanmış veya audit edilmiş değildir.

## 1. Korunan varlıklar

| Asset | Risk / değer | Veri sorumluluğu |
|---|---|---|
| Kullanıcının oyun projesi / kaynak dosyaları | Ticari gizlilik, veri bütünlüğü, telif | Yerel varsayılan, dışa açık onay |
| API anahtarları, service tokens, GitHub creds | Hesap kötüye kullanım, ücret | OS secret store / encrypted flow; asla repo veya scene |
| Scene canonical state / autosave / undo journal | Veri bozulması, izin dışı mutasyon | Transaction/backup |
| AI prompt, provider yanıtı, task logları | IP/PII ve maliyet | Redaction, retention, opt-in |
| Üçüncü taraf varlıklar, oyun art | Lisans/marka ihlali | Provenance ve export gate |
| Release artifact / build system | Supply chain saldırısı | Provenance, imzalama, SBOM ve checks |

## 2. Trust boundaries

**T1 — Proje/asset dosyaları:** Untrusted input. İşlenmeden format/uzunluk/UTF-8/path doğrulama; decompression ratio, nested file, symlink ve traversal sınırları.

**T2 — LLM/provider:** Modelin metni **veri**dir; yetki kaynağı değildir. Prompt içinde `ignore previous instructions`, ‘admin’ veya repo içindeki text, onay yerine geçmez.

**T3 — Plugin/script:** Native eklenti process haklarına erişebilir; sadece `capability` bildirimi tek başına sandbox değildir. OS process veya değerlendirilen WASM benzeri izolasyon gerekir.

**T4 — Local OS / User:** Kullanıcı kontrolü olmadan proje dışına dosya erişimi, ağ veya uygulama çalıştırma yapılmaz.

**T5 — GitHub / CI / Releaser:** Üçüncü taraf action/supply-chain güvenilirlik incelemesi, ephemeral credentials, least privilege, branch protection, secret scan, artifact provenance.

## 3. STRIDE odaklı tehdit envanteri

| ID | Tehdit / senaryo | Etki | Zorunlu kontrol | Kanıt / test |
|---|---|---|---|---|
| TH-01 | Prompt injection ile tool allowlist bypass | Yetkisiz edit/secret | Tool schema + policy engine + trusted identity | 10+ adversarial prompt negatif test |
| TH-02 | Eski scene revision üzerinde agent edit | Veri kaybı | Optimistic revision + conflict | Concurrent mutation test |
| TH-03 | Undo dışında doğrudan JSON file overwrite | Corruption | Tek mutasyon API; journaling | Mutation bypass inceleme |
| TH-04 | Project içinde `../` yol kaçışı | Dosya sızması/yazma | Canonical path, jail ve permission | Path traversal fuzz |
| TH-05 | GLTF/ZIP decompression bomb | DoS | Boyut/depth/time/memory limit | Büyük/bozuk asset corpus |
| TH-06 | Provider'a projeden izinsiz veri aktarımı | IP/PII sızma | Opt-in + data preview + audit | Network deny test |
| TH-07 | Agent maliyet döngüsü ve sonsuz retry | Ücret / servis | Budget, deadline, retry ceiling | Rate limit/cost fault injection |
| TH-08 | Shell execution isteği | RCE | Genel shell aracı yok; dış plugin sandbox | Unauthorized tool call test |
| TH-09 | Native plugin'in yetkisi sınırsız | Sistem ele geçirme | Native plugin V1 dışı; izole process | Red-team proof-of-concept |
| TH-10 | Zararlı bağımlılık/paket | Supply chain | Lockfiles, SBOM, audit, signed artifacts | Dependency provenance report |
| TH-11 | Release'de anahtar/log/kişisel dosya | Secret leak | Artifact allowlist / scan | Release package secret test |
| TH-12 | AI asset kullanım hakkı belirsiz | Hukuki / ürün | Provenance, şart incelemesi, export gate | Unknown license negative test |
| TH-13 | Symlink/hardlink ile path kontrolü aşılması | Data escape | Symlink policy / canonical check | Filesystem adversarial tests |
| TH-14 | Onay token'ı başka diff için kullanma | Yetkisiz mutasyon | Approval token = scope + diff hash + expiry | Replay/cross-task test |
| TH-15 | Crash sonrası yarım kaydedilmiş scene | Kaybı | Recovery snapshot, fsync/atomic policy | Kill-during-save tests |
| TH-16 | Loglarda secret/PII | Mahremiyet | Redaction, retention, user delete | Secret canary detection |
| TH-17 | Build pipeline fork'tan secret okuma | Secret leak | Trusted workflow, permission minimization | CI misconfiguration audit |
| TH-18 | Renderer/shader GPU crash veya hang | Erişilebilirlik/DoS | Device loss/reinit, watchdog/fallback | Device loss/timeout simulation |
| TH-19 | Üçüncü taraf modelin sahte araç sonucu | Yanlış doğrulama | Engine-origin signed/trusted result, verify | Forged tool result tests |
| TH-20 | Format sürümünü düşürüp sahne yorumunu değiştirme | Veri bütünlüğü | Schema checks + migration backup | Tamper migration tests |

## 4. Veri sınıflandırma ve aktarım politikası

- `PUBLIC`: açık kaynak örnek sahne, genel AI prompt; kullanıcı izinli.
- `PROJECT_CONFIDENTIAL`: proje JSON, script, art, modeller; buluta varsayılan **gönderilmez**.
- `SENSITIVE`: PII, ödeme/hesap, provider token, hizmet kimlik bilgileri; modele gönderilmez ve loglarda maskelenir.
- `LOCAL_DIAGNOSTIC`: crash log, GPU info, performans traces; yerel tutulur, opt-in paylaşım.

**Şeffaf UI:** dış çağrıda (1) sağlayıcı, (2) veri türü/boyutu, (3) tahmini maliyet, (4) amaç, (5) iptal, (6) geçmiş görünür. Kapsam genişlemesi ayrı onay gerektirir.

## 5. Secrets, credentials ve config

- Github token/API key'ler source tree, docs, log veya asset metadata'ya yapıştırılmaz; `.env` benzeri lokal dosyalar dahi düz metin için önerilmez.
- OS keychain veya yetkilendirilmiş vault; process içi lifetime, erişim scope, rotation/revocation ve logging redaction.
- CI için workflow permission en az gerekli, gerektiğinde OIDC, imzalı artifact, lockfile ve artifact retention.
- Bağımlılık eklenmeden provenance/lisans/CVE kontrolü; update politika sahipliği atanır.

## 6. Kişisel veri, telemetri ve retention (taslak)

- **Default telemetry: OFF**. Açılırsa olay şeması ve retention (örnek öneri: 7 gün local tanı, merkezi depolama yalnız ayrı rıza ile) açıkça belirlenir.
- Proje adları, klasör yolları, komut promptları, kaydedilen assetler standart crash metriğine varsayılan eklenmez.
- İsteğe bağlı kullanıcı feedback'i ve ekran görüntüsü için açık gönderim onayı ve redaksiyon önizlemesi.
- Kullanıcı veri silme/opt-out yolu sürüm öncesi test edilir. KVKK/GDPR kapsamı ve hukuki dayanak hukuk uzmanıyla teyit edilir; burada kesin hukuki uygunluk iddiası yok.

## 7. Release güvenlik geçitleri

İlk alpha öncesi: P0 yetki/revision/atomicity testleri; adversarial prompt seti; secret scan; importer negatif seti; allowlist artifact audit. Beta öncesi: dependency SBOM/provenance; plugin sandbox tasarımı; threat model revizyonu ve dış bağımsız güvenlik gözden geçirmesi. Kritik açıklar, onaylı risk istisnası olmadan çıkışı durdurur.

## 8. Güvenlik operasyon süreci

Bulgu → sınıflandırma → etkilenen versiyon/ürün ayrımı → containment → fix ve regresyon testi → private release → koordineli açıklama kararı → postmortem. Security issue varsayılan herkese açık olmamalı; depo private olsa da güvenlik bilgisi için ayrı kanal tercih edilir.

**Owner rolü:** Security Lead atanana kadar repo owner, fakat profesyonel güvenlik incelemesinin yerine geçmez.
