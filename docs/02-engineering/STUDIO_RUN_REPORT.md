# Studio 0.2.0-dev.1 — yerel çalışma raporu

**Tarih:** 2026-11-08. **Durum:** D1'in çalışan ilk dilimi; tam ürün/milestone kapanışı değildir. Önceki M1 binary/kanıtları korunur. Lisans/insan ataması/GitHub yayını yapılmadı.

## Çalışan kapsam

- Native GPU viewport; seçilebilir hierarchy; ad, parent, görünürlük, position/rotation/scale ve renk inspector'ı; çoklu seçim; taşıma gizmosu ve kamera yörüngesi/zoom/focus.
- Cube/sphere/plane/empty ve parent dönüşümleri; alt ağaç kopyalama/silme, döngü/kimlik/tip/referans doğrulaması; ortak atomik transaction, dry-run, 128 işlem undo/redo.
- Aç/kaydet/yeni dosyaya farklı kaydet, geri alınabilir sahne temizleme; gerçek sahne dosyası tarayıcısı ve primitive library. Bu bir asset importer değildir.
- Proje, konsol, gerçek bağlı AI oturumları ve CPU profiler panelleri; panel göster/gizle, boyutlandırma ve yerel layout profili; komut paleti.
- 19 şemalı MCP aracı, süreçten bağımsız bridge, aynı açık Studio'ya birden fazla bağlantı ve yeniden bağlantı; proje/revizyon kontrolü, canlı işlem tekrar önleme; gerçek viewport ve tam Studio PNG okuması.
- Schema-1 salt okunur geçişi ve ilk kayıtta yedek; disk fingerprint kontrolü; sync + staged replacement; 2 saniyelik recovery sidecar; açık Restore ve Save.

## Doğrulama

`cargo test --workspace --release --locked`: **27 geçti** (Core 10, Renderer 1, Studio 16). `cargo clippy --workspace --all-targets --release --locked -- -D warnings` ve `cargo fmt --all -- --check` temiz. Kurtarma, başarısız dosya replacement, dış dosya değişimi, bozuk/bekleyen recovery, migration yedeği, revizyon, idempotency, şema ve seçim matematiği kapsanır.

`python quality/smoke_studio.py --backend auto` ve `--backend dx12 --output evidence/studio/dx12`: her biri iki ayrı stdio bridge, ortak proje/seçim, reconnect, atomic/dry-run/stale/project/cycle/schema hataları, subtree duplicate/delete, undo/redo, save/reopen, GPU PNG, **20 native resize** ve **300'den fazla kare** sınar. Testin açtığı Studio zorla sonlandırılıp yeniden açılır; recovery içeriği kaynak dosyaya Save öncesinde dokunmadan geri gelir.

| Ölçüm | Auto / Vulkan | DirectX 12 |
|---|---:|---:|
| GPU | NVIDIA RTX 5070 Ti | NVIDIA RTX 5070 Ti |
| Kaydedilen kare | 308 | 306 |
| CPU render+submit p95 | 1.287 ms | 1.780 ms |
| Son örnek FPS | 58.2 | 57.5 |
| GPU validation | Temiz | Temiz |

Bunlar bu küçük sahne ve tek makineye ait smoke ölçümleridir; production benchmark/60 FPS ürün garantisi değildir. Donanım: Windows 11 Pro 26200, Ryzen 7 9700X, RTX 5070 Ti, NVIDIA 32.0.16.1088; Rust 1.99.1 MSVC ve SDK 10.0.26100.0.

Kanıtlar: [Vulkan JSON](../../evidence/studio/auto/report.json), [DX12 JSON](../../evidence/studio/dx12/report.json), [tam Studio PNG](../../evidence/studio/auto/studio.png), [GPU sahne PNG](../../evidence/studio/auto/scene.png). Her JSON executable ve Cargo.lock hash'i taşır. Paket binary'si bu raporlarla aynı hash'e sahip olmalıdır; paket `build-info.json` içinde doğrulanır.

Gerçek Windows fare testi: üstten Cube eklendi, X gizmosuyla hızlı sürüklendi; bağımsız MCP istemcisi iki işlemi de gördü ve ayrı ayrı geri aldı. Ekranda beş nesneli başlangıç sahnesine dönüldüğü gözlendi. [UI/MCP kanıtı](../../evidence/studio/manual/ui-interop.json) kendi test edilen executable hash'ini taşır. Görsel QA'da yakalanan gömülü font, renk yuvarlama ve hızlı drag kusurları düzeltildi.

## Açık işler ve sınırlar

D1 bütünü kabul edilmiş değildir. Genel entity/component sistemi, serbest panel docking, dönüş/ölçek gizmosu, selection lock, ayrıntılı semantik diff, kalıcı audit/undo/idempotency, rol bazlı erişim ve ekran okuyucu kabulü eksiktir. Geçersiz inspector işlemi konsola yazılır; alan yanında ayrıntılı hata UX'i henüz yoktur. Paneller arası adım bazlı apply/cancel akışı tamamlanmadı.

Oyun runtime'ı/Play, import edilmiş asset/texture, PBR/gölge, scripting, fizik, ses, animasyon ve bağımsız oyun export'u yoktur. Profiler CPU çizim/gönderim maliyetini gösterir; GPU timestamp ölçümü değildir. Başka makine/OS, gerçek device loss veya güç kesintisi sınanmadı. Yerel aynı kullanıcı istemcileri güvenilir çalışma oturumu varsayımıyla eşit yetkilidir; sağlam auth/RBAC henüz yoktur. Gerçek Codex/Claude hesapları/ayarları değiştirilmedi; sağlayıcı SDK'sı gerekmeden protokol sınandı.

Kurtarma yalnız başarılı son kontrol noktasına kadardır. Sahne/undo üst sınırları (10.000 entity, 128 history, 1.024 komut, 32 MiB dosya, 1 MiB istek, 256 replay kaydı) vardır. Sahne hiyerarşisi en fazla 128 seviyedir. Tam scene kopyalı transaction büyük projeler için optimize edilmelidir.

Karar/risk/rollback: [ADR-0017](../05-governance/ADR-0017_STUDIO_FOUNDATION.md). Canlı kullanım: [AI_CONNECTION](AI_CONNECTION.md). Tarihsel ilk GPU kanıtı: [M1_RUN_REPORT](M1_RUN_REPORT.md).
