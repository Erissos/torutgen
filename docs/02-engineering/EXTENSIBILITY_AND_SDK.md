# SDK, plugin ve dış otomasyon arayüzü — tasarım ilkeleri

**Uygulanan SDK:** Dış MCP ve düzenlenebilir bounded Rhai davranış API'si [PLAYABLE_SDK](PLAYABLE_SDK.md) içindedir. Buradaki native component/importer/panel plugin ABI tasarım hedefidir ve henüz uygulanmadı.

## 1. Katmanlı entegrasyon

1. **Editor Command API (P0):** Scene inspect, validated mutation, transaction, undo/redo; GUI ile aynı motor kapısı.
2. **Headless API (P0):** Test/CI ve otomasyon için UI'sız komut sözleşmesi.
3. **AI Tool Adapter (P1):** MCP dahil sağlayıcıya özel araç protokollerini kanonik API'ye çevirir.
4. **Plugin SDK (P1):** Yeni component, importer, panel, custom tool; versioned capabilities.
5. **Runtime scripting (P1):** Oyun davranışı; doğal olarak sınırsız OS izni yok.
6. **Native extension (later):** Yüksek performanslı uzantılar ancak güven/dağıtım modeli ve lisans belirlendikten sonra.

## 2. Uyumluluk

SDK ve AI tool protokolü motorla aynı sürüm numarasına zorunlu bağlı değildir. Her yayın `ENGINE / PROJECT / SCENE / SDK / AI_PROTOCOL` matrisi ve plugin `min_supported` / `max_tested` beyanı sunar.

## 3. Plugin izinleri

| Capability | Varsayılan | İnsan kontrolü |
|---|---|---|
| Scene read | Açık proje bazlı | Proje read scope |
| Scene write | Kapalı | Kullanıcı projeye özel izin verir |
| Scene delete | Kapalı | Explicit confirmation |
| Local file outside project | Kapalı | Gerekçe + sandbox + onay |
| Network | Kapalı | Alan adı ve veri sınıfı onayı |
| AI provider invocation | Kapalı | Bütçe + veri izni |
| Native code execution | V1'de desteklenmez | Güvenlik incelemesi |

## 4. ABI / API / semver

- Public API yalnızca dokümante edilen yüzeylerdir; internal crates geriye uyumluluk sözü vermez.
- Stable 1.x SDK kırıcı değişiklikleri SemVer MAJOR veya ayrıntılı migration süreci gerektirir.
- Eklenti imzası, izin manifesti, importer kaynak izleme ve crash izolasyonu beta gate'te doğrulanır.
- Runtime script modülü için sandbox kararı ileride test edilmelidir; sandbox'sız native kod kullanıcının güvenlik sınırını aşabilir.

## 5. Tüketici odaklı dokümantasyon

SDK referansı, 3 hello-world örneği, plugin compatibility table, sample project, migration FAQ, deprecation calendar ve güvenli araç yazma rehberi olmadan 1.0 public SDK olarak kabul edilmez.
