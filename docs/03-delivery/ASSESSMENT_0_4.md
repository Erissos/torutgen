# 0.4 değerlendirmesi — her alan için ayrı kabul

Formül: **tasarımcı × 0,20 + programcı × 0,20 + motor eleştirmeni/geliştiricisi × 0,60**. Alanlar eşit ağırlıklıdır. [Önceden belirlenen ölçek](ACCEPTANCE_6.md): 6 tekrar kullanılabilir küçük oyun akışı; 8 kapsamlı ve üretimde güvenilebilir motor.

Puanlar yalnızca [makine kabul kaydı](../../evidence/releases/0.4.0-dev.2/acceptance.json) all_areas_at_least_6: true olduğunda bu build için geçerlidir. assess_release.py her satırın temel kanıtlarını denetler; puanların kendisi öznel iç mühendislik yargısıdır. Bağımsız profesyonel sertifikasyon değildir.

| Alan | Önce | Tasarımcı | Programcı | Motor eleştirmeni | Ağırlıklı |
|---|---:|---:|---:|---:|---:|
| Oyun üretimi | 1,2 | 6,0 | 6,5 | 6,0 | 6,10 |
| Sahne/bileşen | 4,0 | 6,5 | 6,5 | 6,0 | 6,20 |
| Runtime/davranış | 2,8 | 6,0 | 6,5 | 6,0 | 6,10 |
| Studio | 3,2 | 6,0 | 6,0 | 6,0 | 6,00 |
| Grafik | 2,2 | 6,0 | 6,0 | 6,0 | 6,00 |
| İçerik hattı | 0,8 | 6,0 | 6,5 | 6,0 | 6,10 |
| AI altyapısı | 5,0 | 6,5 | 7,0 | 6,5 | 6,60 |
| Performans/ölçek | 2,2 | 6,0 | 6,5 | 6,0 | 6,10 |
| Güvenilirlik | 4,2 | 6,0 | 6,5 | 6,0 | 6,10 |
| Dağıtım/SDK | 2,0 | 6,0 | 6,5 | 6,0 | 6,10 |

Önceki ortalama 2,76; kanıtlar geçerse yeni ortalama **6,14**. Studio ve grafik sınırdadır: küçük oyun akışı vardır; tam docking/drag-drop/erişilebilirlik ve gelişmiş render yoktur. Başka cihaz ve insan testleri puanı değiştirebilir.

## Gerekçeler ve açıklar

- Oyun: public araçlarla boş sahneden iki oyun; import, davranış, collision, HUD ve standalone. Ticari ölçekte oyun testi yok.
- Sahne: on tipli component, custom data, referans/hiyerarşi, atomik edit/undo. Prefab/native ABI yok.
- Runtime: bounded script, kalıcı fizik/karakter, temas/olay ve replay. Genel scheduler, animation, ağ ve Play sırasında live reload yok.
- Studio: Content/Behavior/transform/Play/build, ortak çekirdek, widget testleri ve native render/recovery. Manuel Windows input testi kesildi; Passed değil.
- Grafik: textured glTF/core PBR, PCF shadow/tone ve Vulkan/DX12 görüntü eşliği. Mipmap, BLEND, skin ve IBL yok.
- İçerik: hash/dependency/reimport/cache, malformed/path/budget negatifleri ve source-copy koruması. Senkron import; background/streaming yok.
- AI: 44 model bağımsız araç, structured error, context/query/diff/audit/replay/export ve görev bankası. Sağlayıcı hesap sertifikasyonu veya kalıcı restart idempotency yok.
- Ölçek: 1k/5k CPU/GPU/bellek, paylaşılan geometri/dirty instance. Tek masaüstü; düşük donanım/toplam frame garantisi yok.
- Güvenilirlik: migration/recovery, conflict, adversarial kaynak, izin ve 10k tick soak. Geniş fuzz/security sertifikası/uzun saha testi yok.
- Dağıtım: belgeli API ile ikinci oyun, hash/sürüm/lisans, tekrar export eşliği ve System32-only PATH. Windows x64; installer/store/code signing/source tag yok.

[Çalışma raporu](../02-engineering/PLAYABLE_RUN_REPORT.md) kanıt kapsamını; [50 iş listesi](DEVELOPMENT_50.md) profesyonel hedefin açıklarını korur. Formal milestone kapanmaz; insan ataması yapılmaz.
