# Proje, sahne ve varlık dosya sözleşmesi (öneri)

**Güncel uygulama:** schema 4; tipli components ve immutable asset katalogu vardır. Schema 1/2/3 salt okunur taşınır, ilk açık Save özgün yedek tutar. Bu belgedeki eski Studio 0.2 bölümü tarihsel, genel dosya ailesi hedef tasarımdır. Uygulanan tam sözleşme [PLAYABLE_SDK](PLAYABLE_SDK.md) içindedir.

**Statü:** FORMAT SPEC taslağı — serileştirme kütüphanesi, paket uzantısı ve şema sürümleri ADR ile kesinleşecek.

**Uygulanan Studio 0.2 alt kümesi:** `.scene.json` schema 2; `schema_version`, `project_id`, `revision`, UUID anahtarlı `entities`, `camera`, `background`. Entity alanları `id/name/parent/kind/visible/transform/color`; kind `empty|cube|sphere|plane`. Genel component/asset/proje manifesti aşağıdaki hedef tasarımda kalır. `examples/primitive-study.scene.json` gerçek örnektir. `torutgen-core` şema 1 `cubes` alanını okuyup bellekte 2'ye taşır; ilk açık kayıtta schema-1 özgün yedeği korunur. Şema 2 eski M1'e yazdırılmaz. Ayrıntı: [ADR-0017](../05-governance/ADR-0017_STUDIO_FOUNDATION.md).

## 1. Temel tanımlar

- **Project:** Tanım, motor/şema sürümü, sahne giriş noktaları, asset katalogu, build profilleri, hak metaverisi.
- **Scene:** UUID, monotonic revision, entity ve tipli component grafı; kaydedilen şey budur.
- **Entity:** Kalıcı UUID; display name, parent UUID veya root, component ID listesi.
- **Component:** Tür kimliği, versiyon, tipli payload ve origin bilgisi; örn. Transform, MeshRenderer, Camera, Light.
- **Asset:** İçerik hash'i, kaynak URI (yerel/güvenli), importer sürümü, lisans/provenance, türev cache kayıtları.
- **Derived cache:** Yeniden üretilebilir ikili çıktılar; kaynak dosyanın yerini almaz, git'e girmez.

## 2. Önerilen dosya ailesi

| Mantıksal yol | İçerik | Git içinde mi? |
|---|---|---|
| `project.manifest` | Proje UUID, sürüm, sahneler, engine/platform | Evet |
| `scenes/*.scene` | Tipli entity/component grafı ve revision | Evet |
| `assets/sources/` | Sahibinin açık izinli kaynak varlıkları | İzin/lisans uygunsa |
| `assets/catalog` | Hash, importer, kaynak, kullanım hakkı | Evet; kişisel gizli bilgi ayıklanır |
| `.torutgen/cache/` | Derived import/material/shader cache | Hayır |
| `.torutgen/local/` | Local AI keys, temp, session state | Hayır; secrets burada düz metin olmamalı |
| `.torutgen/recovery/` | Local journal, recovery snapshot | Hayır (güvenli izinler) |
| `build/` | Export artifact ve manifest | Git release veya artifact storage; varsayılan hayır |

**Not:** Genel proje dizinleri ve üretim formatı tasarım adayıdır. Güncel çalışan JSON yukarıdaki schema-2 alt kümesidir; genel proje/asset formatının tamamı değildir ve üretim uyumluluğu garantisi taşımaz.

## 3. Şema alanları ve doğrulama kuralları

| Alan | Sözleşme |
|---|---|
| `schema_version` | Major/minor compatibility; `unsupported_version` fail closed |
| `project_id` | UUID, kalıcı; taşınırken kimlik değiştirilmez |
| `scene_id` | UUID; diğer scene refs mutlak açıklanır |
| `revision` | Monotonic integer veya karşılaştırılabilir opaque token |
| `entity_id` | Scene içinde benzersiz; yeniden adlandırmada sabit |
| `parent_id` | Null/root veya mevcut entity; döngü yasak |
| `component_type` | Namespace + version; bilinmeyen tip preserve/opaque veya reject politikası ADR |
| `transform` | Koordinat birimi, handedness, rotasyon gösterimi ve NaN/Inf kuralları ADR |
| `asset_ref` | Hash/path, traversal engeli, boyut/format kısıtları |
| `provenance` | Origin, model/provider (varsa), lisans/attribution/usage restrictions |
| `checksum` | Kaynak ve türev bütünlüğü; en az SHA-256 eşdeğeri |

## 4. Canonicity ve diff

- Stabil sıralama ve canonical field ordering, anlamsız JSON sıra farklarını azaltır.
- Floating point serileştirmesi ve toleranslar deterministik sözleşmeyle tanımlanır.
- Rename ve UI panel düzeni sahne referans kimliğini etkilemez.
- Diff `entity_id / component_type / property-path`, previous ve proposed state içerir; varlık kökenleri hash ile bağlanır.
- Kayıt API'si journal ve geçici dosya + atomic rename yaklaşımını (platform garantileri incelenerek) değerlendirir; otomatik disk kurtarması varsayılmaz.

## 5. Migration stratejisi

1. Version sniffing + compatibility matrix.
2. Read-only backup ve input hash.
3. Planlanan değişiklikler için migration preview / diff.
4. Onay/gate ve dry-run, gerekiyorsa disk alanı kontrolü.
5. Yeni dosya/yan çıktı, test edilen transform, bütünlük doğrulama.
6. Başarılı sonuçta geçiş; başarısızlıkta önceki sürüm korunur.

**Ters migration her zaman mümkün değildir.** Ürün ‘geri al’ derken backup restore'ı esas alır; eski motor dosyayı otomatik açacak diye söz vermez.

## 6. Ürün/API uyumluluk örneği

| Eksen | Versiyon formatı | Kırılma uyarısı |
|---|---|---|
| Engine | `0.y.z[-prerelease]` → 1.x | 0.x kararsız; 1.x SemVer taahhüdü |
| Project schema | `project_schema_major.minor` | Major migration gerekir |
| Scene schema | `scene_schema_major.minor` | Major migration gerekir |
| AI tool protocol | `protocol_major.minor.patch` | Major mismatch reject |
| Plugin SDK | `sdk_major.minor.patch` | Plugin uyum matrisi gerekir |
| Asset importer | Importer sürüm + cache key | Derived cache invalidation |

## 7. Negatif test envanteri

Parent cycle, dangling link, duplicate UUID, bilinmeyen component tipi, NaN/Inf, kayıp asset, 10 GB bomb metadata, path traversal, UTF-8 invalid string, permission denied, stale revision, read-only root, yetersiz disk, interrupted save ve migration failure. Hiçbirinde onaylı kaynak proje sessizce silinmez.
