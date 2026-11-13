# Oynanabilir üretim çalışma raporu — 0.4.0-dev.2

2026-11-08. Cargo/VERSION, executable ve paket tek release kapısında eşleştirilir. Belgeler 0.6.0, schema 4, on reflected component ve 44 MCP aracı vardır. Bu belge uygulanmış kapsamı anlatır; yalnızca makine kayıtlarında Passed olan çalıştırmalar kabul kanıtıdır.

## Uygulanan dilim

Assets glTF/GLB statik mesh/core PBR, texture, Rhai ve PCM WAV import eder. Immutable artifact UUID/hash dizinindedir. Kaynak/dependency/hash/metadata, URI/kök, decode ve JSON/geometry bütçeleri doğrulanır. Reimport, hash korumalı script edit, resource-aware undo ve Save As kopyası vardır.

Runtime kaynak sahneden ayrılan 60 Hz dünya, bounded Rhai, persistent Rapier, karakter süpürmesi/zıplama, sensor/contact/event, ortak oyun state/HUD ve replay sağlar. Oyun kuralları script içindedir. Studio/Player aynı runtime'ı kullanır. Ses host'u tek voice Windows PCM önizlemesidir.

Renderer imported geometry/texture paylaşır; değişen instance aralıklarını yükler. Core PBR, yönlü PCF shadow, tone mapping, culling, CPU hazırlık/GPU pass zamanları ve resident istatistikleri vardır. Studio sRGB sunumu direct render ile karşılaştırılır. Gerçek asset sınırları seçim/focus/picking'e yansır.

Studio Content/Behavior panelleri import, script create/edit/compile, bileşen, karakter preset'i, grup transform/snap ve Build sunar. MCP query/context/diff, structured diagnostic, replay, audit ve readonly aynı çekirdeğe erişir. Build sürümü doğrulanmış bağımsız Player, runtime asset ve lisans/hash manifesti çıkarır.

İki farklı oyun [Harvest Run](../../examples/playable/harvest-run/game.scene.json) ve [Island Relay](../../examples/playable/island-relay/game.scene.json) boş projeden public MCP çağrılarıyla üretilir. Beşer script metinden script_create ile oluşturulur. Motor değişmeden ikinci oyun kurulur. Gerçek Avocado GLB CC0 provenance kaydı örneklerde korunur. Üretici model/ses fixture'ını proje köküne hazırlar; dış varlıkların otomatik keşfi iddia edilmez.

## Tek release kapısı

`python quality/release.py` final paket öncesinde şunları gerektirir:

1. fmt, Rust workspace testleri, warnings-as-errors clippy.
2. Belge/CSV/link doğrulaması ve Python negatif regresyonları.
3. Locked release build, Windows dependency lisans/envanteri.
4. İki yeni public-MCP oyun üretimi, bundled örneklerle normalize içerik eşliği, AI görev bankası.
5. Vulkan/DX12 runtime, native GPU görsel karşılaştırma, iki oyunda kazan/kaybet/restart/replay/tekrar export.
6. Studio reconnect, 20 resize, 300+ kare/recovery; 1k/5k CPU/GPU/bellek bütçesi.
7. Ayrı dizinde System32-only PATH ile kopya Player, dosya hash/sürüm ve on ayrı alanın kanıt kontrolü.

Kayıtlar: [checks](../../evidence/releases/0.4.0-dev.2/checks.json), [kabul](../../evidence/releases/0.4.0-dev.2/acceptance.json), [paket kimliği](../../evidence/releases/0.4.0-dev.2/package.json). Source/binary/evidence hash değişirse eski sonuç kullanılamaz. Pending/Running/Failed başarı değildir. Eski 0.3 ve 0.4.0-dev.1 paket/kanıtları korunur. Dev.2 son görsel kontrolde bulunan HUD sayaç çakışmasını giderir.

## Düzeltilen önemli hatalar

İlk overlap temaslarının yutulması, script hatasından Resume'da fizik hız kaybı, hareketli parent altında collider'ın geride kalması, yarım fizik commit'i, çift sRGB decode, imported model seçim sınırı, asset yoluyla export dosyası çakışması, script kaynak hash'i kaybı ve Save As asset kaybı için regresyon vardır. Aşırı JSON/accessor sayıları typed allocation'dan önce denetlenir.

## Sınırlar

Referans: Windows 11 Pro 26200, Ryzen 7 9700X, RTX 5070 Ti. GPU raporları backend/driver içerir. Ölçüm 1280×800; GPU shadow/main pass kapsamıdır, HUD/present toplam frame garantisi değildir. Başka makine/OS kabulü veya uzak CI sonucu yoktur.

Replay aynı build içinde doğrulanır; platformlar arası bit determinizm vaadi değildir. Statik core PBR desteklenir; skin/morph/BLEND reddedilir. Mipmap, IBL, animation, native plugin ABI, terrain, multiplayer, prefab, tam docking ve mixer/3B ses açık kalır.

Fiziksel Esc ile kesilen manuel Windows input testi **Interrupted / Passed değil**. Headless egui widget testleri ve native GPU görüntüleri ayrı kanıttır; insan kullanılabilirlik testi yerine geçirilmez. 6/10 iç mühendislik incelemesidir; formal M0–M8/D1–D4 kapanışı değildir. [SDK](PLAYABLE_SDK.md), [değerlendirme](../03-delivery/ASSESSMENT_0_4.md), [açık işler](../03-delivery/DEVELOPMENT_50.md).
