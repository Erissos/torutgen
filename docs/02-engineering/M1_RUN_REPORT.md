# TÖRÜTGEN M1 — ilk yerel çalışma raporu

**Tarih:** 2026-11-08. **Motor:** 0.1.0-dev.1. **Kapsam:** İlk çalışan Windows GPU bootstrap; tam motor/editör veya formal milestone kapanışı değildir. Yetki ve başlangıç istisnası ADR-0015'tedir.

## Ortam

Windows 11 Pro build 26200; AMD Ryzen 7 9700X; NVIDIA GeForce RTX 5070 Ti, sürücü 32.0.16.1088. AMD entegre GPU kabul cihazı olarak test edilmedi. Rust/rustc/Cargo 1.99.1 (MSVC), mevcut Visual Studio 2026 C++ araçları ve Windows SDK 10.0.26100.0 kullanıldı. Rust rustup ile kullanıcı profiline kuruldu; MSVC/SDK zaten vardı.

Sürümler Cargo.toml ve Cargo.lock içindedir. Core, render ve pencere/MCP uygulaması ayrı crate'lerdir. Hazır oyun motoru veya LLM sağlayıcı SDK'sı yoktur. Yeni kaynaklara OSS lisansı atanmadı; eski MIT prototipin kaynakları bu workspace'e alınmadı.

## Çalıştırılan kontroller

- `cargo test --workspace --locked`: 5 Core + 4 uygulama/MCP testi geçti. Atomicity, dry-run, stale revision, undo/redo, JSON round-trip, MCP keşfi, bildirimlerin mutasyon yapmaması, bilinmeyen alan reddi ve staged dosya kaydı sınandı.
- `cargo clippy --workspace --all-targets --locked -- -D warnings` ve `cargo fmt --all -- --check`: başarılı.
- `cargo build --release --locked`: native executable üretildi. WGSL shader, indexed draw, ışıklandırma, perspektif kamera, Depth32Float ve native presentation gerçek GPU üzerinde çalıştı.
- Belge bütünlük kontrolü ve doğrulayıcının 35 Python regresyon testi geçti. Motor test sonuçları artık implementation ve gerçek yerel evidence dosyasıyla ilişkilendirilir.
- `python quality/smoke_m1.py --backend auto`: NVIDIA/Vulkan; 300'den fazla frame, 20 native resize, validation hatası yok.
- `python quality/smoke_m1.py --backend dx12`: NVIDIA/DX12; 300'den fazla frame, 20 native resize, validation hatası yok.
- İki gerçek süreçte MCP keşif, sorgu/değişiklik, dry-run, stale conflict, hatalı batch rollback, undo/redo, PNG image dönüşü, save ve headless reopen eşitliği sınandı. Ajan ikinci küp oluşturdu; gerçek görüntü incelendi.
- Dağıtım klasöründeki executable ayrıca Windows masaüstünde açıldı. Gerçek pencere, fare sürüklemesiyle kamera yörüngesi ve `R` ile sıfırlama görsel olarak kontrol edildi; pencere kullanıcı için açık bırakıldı.

JSON raporlarında istekler, image byte/hash özetleri, adapter/backend/frame/resize sonuçları ve executable/Cargo.lock hash'leri bulunur. Test programı aynı kontrolleri tekrarlayabilir.

## Kanıt

- [Vulkan/auto raporu](../../evidence/m1/auto-report.json)
- [DX12 raporu](../../evidence/m1/dx12-report.json)
- [İlk GPU küpü](../../evidence/m1/auto-cube.png)
- [Ajanın düzenlediği sahne](../../evidence/m1/auto-agent-edit.png)
- [DX12 küpü](../../evidence/m1/dx12-cube.png)

CPU render-submit p95 **GPU timestamp veya toplam frame süresi değildir**. Bu kısa smoke koşusu kalibre edilmiş benchmark/farklı donanım garantisi değildir. Pencere test sonunda 944×632; PNG'ler 1280×800'dür.

## Kalan kapsam ve geri dönüş

Gerçek destek dışı GPU/device-loss enjeksiyonu, entegre GPU, temiz başka makine, Linux/macOS, crash recovery ve uzun süreli performans testi yapılmadı. M0 formal onayları açık; tüm M1/M2/M3 gereksinimleri tamamlanmadı. Ortak pencereye çok istemcili IPC, tam yetki/idempotency/audit ve kapsamlı editör sonraki işlerdir. Gerçek Codex/Claude hesap bağlantısı kurulmadı; MCP istemci davranışı yerel test istemcisiyle sınandı.

Geri dönüş: uygulamayı kapatın; kaydedilmemiş değişiklikler oturumdadır. Kullanıcı projelerini silmeyin. İlk doküman geçmişi değiştirilmeyen bundle'da; eski prototipler ayrı legacy klasöründedir. GitHub push veya engine release tag'i yapılmadı.
