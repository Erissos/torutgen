# TÖRÜTGEN

**Dış AI araçlarıyla oyun geliştirmeyi merkeze alan bağımsız Rust motoru ve Studio.**

Aktif kaynak **0.6.0-dev.4 UX geliştirme adayı**, belge sürümü **0.8.3**, sahne şeması **4**. Gerçek glTF/GLB, dokulu core PBR/gölge, düzenlenebilir Rhai davranışları, Rapier çarpışma/karakter ve bağımsız Windows Player uygulanmıştır. Yerleşik model veya sağlayıcı anahtarı gerekmez. [Oynanabilir motor kapsamı](docs/02-engineering/PLAYABLE_RUN_REPORT.md), [UX uygulaması ve açık kabul](docs/02-engineering/UX_RUN_REPORT.md). Korunan önceki testli UX adayı 0.6.0-dev.3; yeni aday yalnız hash eşleşen release kapısı Passed olduğunda doğrulanmış sayılır.

PRIVATE / CONFIDENTIAL. Yeni motorun açık kaynak lisansı seçilmedi. İnsan ataması, GitHub yayını veya formal milestone kapanışı yapılmadı.

## Çalıştırma

Sürümlü dağıtımın `Start-Studio.cmd` dosyası ilk açılışta düzenlenebilir Harvest Run projesini kopyalar. `Start-Harvest-Run.cmd` ve `Start-Island-Relay.cmd` oyunları Studio olmadan açar. Kaynaktan:

```powershell
cargo run --release --locked -p torutgen-studio -- --project examples/playable/harvest-run/game.scene.json
cargo run --release --locked -p torutgen-player -- --project examples/playable/island-relay/game.scene.json
```

Oyunda WASD hareket, Space zıplama, R restart, Player'da Esc çıkış. Studio'da F5 Play/Stop; oyun alanına tıklamak klavye odağını alır. Editörde sağ fare kamera yörüngesi, tekerlek zoom, Ctrl+tık çoklu seçim, F odaklanma, Ctrl+Z/Y undo/redo ve Ctrl+S kayıttır. Content/Behavior panelleri import, script oluşturma/düzenleme, bileşen, grup dönüşümü/snap ve Build sunar.

Sahne açık Save ile yazılır. Kurtarma yan dosyası orijinali ezmez. Play dünyası kaynak sahneden ayrıdır. Save As varlıkları yeni köke kopyalar; farklı içerikli dosyayı ezmez.

## AI ile üretim

```text
torutgen.exe --mcp --project C:/my-game/game.scene.json --output-dir C:/my-game/captures
```

MCP stdio bridge açık Studio'ya bağlanır; gerekirse Studio açar. `--mcp --headless` GPU'suz komut oturumudur. Codex, Claude veya başka MCP istemcisi aynı tipli çekirdeği kullanabilir. **44 araç** import, metinden script oluşturma, sorgu/bağlam/diff, davranış testi, replay ve oyun export'unu kapsar. [Bağlantı](docs/02-engineering/AI_CONNECTION.md), [davranış/component SDK'sı](docs/02-engineering/PLAYABLE_SDK.md).

İki örnek aynı API ile farklı kurallar kurar: Harvest Run toplama/tehlike/zaman; Island Relay adalar arasında çarpışmalı zıplama/hedef. [Üretici](quality/create_playable_examples.py) boş sahneden public MCP çağrılarıyla model/ses import eder ve beşer script oluşturur. Oyun kuralları motora sabitlenmez. Özgün model ve lisans/provenance örneklerde korunur.

## Doğrulama ve dağıtım

```powershell
cargo test --workspace --release --locked
cargo clippy --workspace --all-targets --release --locked -- -D warnings
python quality/validate_docs.py
python -m unittest discover -s quality -p 'test_*.py' -q
python quality/release.py
```

Release kapısı kaynak/binary hash'i, testler, iki yeni AI oyunu, Vulkan/DX12 görüntü/oyun sonuçları, Studio recovery, 1k/5k ölçümü ve portable paketleri doğrular. Geçmeyen veya kaynağı değişen sonuç paketlenmez. `--verify PATH` Studio; `--verify-game PATH` oyun paketini doğrular. Canonical script metni export'ta bulunur; kaynak GLB ve geliştirme logları alınmaz.

Yedi modül: core, assets, runtime, render, audio, Studio, Player. Düşük seviye kütüphaneler kullanılır; Unity/Unreal/Godot/Bevy bağımlılığı yoktur. [Mimari](docs/02-engineering/ARCHITECTURE.md), [belge indeksi](DOCUMENT_INDEX.md).

## Kabul kapsamı

[On alan kabulü](docs/03-delivery/ACCEPTANCE_6.md), [değerlendirme](docs/03-delivery/ASSESSMENT_0_4.md). 6/10 kanıtlı küçük oyun üretim akışıdır. Tam docking, native plugin ABI, prefab, skeletal animation, terrain/streaming, multiplayer ve geniş cihaz/OS matrisi [50 iş listesinde](docs/03-delivery/DEVELOPMENT_50.md) sürer. [D1–D4 hedefi](docs/01-product/PROFESSIONAL_PRODUCT_TARGET.md) daraltılmadı.

M0 tasarım/yönetim kapısı açık kalır. Uygulama yetkisi [ADR-0019](docs/05-governance/ADR-0019_PLAYABLE_PRODUCTION_SLICE.md) içindedir. M1/0.2/0.3 rapor/paketleri korunur. İlk docs/v0.1.0 Git bundle güncel uygulamayı içermez; yeni commit/tag veya uzak push oluşturulmadı.
