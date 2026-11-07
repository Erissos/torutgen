# Karar kayıtları, mimari alternatifler ve açık sorular

**TRG-DEC-001 / Statü: Önerildi.** Ürün adı **TÖRÜTGEN** ve ‘sıfırdan bağımsız motor’ talimatı kullanıcı kararına dayanır; geri kalan mimari/iş modeli alt kararları *öneri* olarak işaretlenmiştir.

## 1. ADR listesi

| ADR | Konu | Öneri | Statü | Karar sahipleri |
|---|---|---|---|---|
| ADR-0001 | Bağımsız motor sınırı | Rust Core + ayrı Renderer/Runtime/Studio; hazır engine dependency yok | Proposed | Product + Tech Lead |
| ADR-0002 | Kanonik state ve tool modeli | Stable Entity IDs, type-safe Command Kernel, transactions ve undo | Proposed | Core + AI Lead |
| ADR-0003 | AI güven sınırı | Model planner, engine command executor; default deny and human approvals | Proposed | Security + Tech Lead |
| ADR-0004 | Renderer / GPU | Rust + wgpu + winit; alternatiflerin benchmark ile incelemesi | Proposed | Rendering Lead |
| ADR-0005 | Schema ve migration | Versioned project/scene, dry-run, backed-up upgrade | Proposed | Core + Release Lead |
| ADR-0006 | Branch/release | Trunk-based, Conventional Commits, SemVer, separate docs/version tags | Proposed | Release + Product |
| ADR-0007 | Editor GUI toolkit | Değerlendirme gerekli: immediate/retained/hybrid | Open | Editor Lead |
| ADR-0008 | Scripting sandbox | WASM, Lua veya native C ABI risk/performans seçimi | Open | Runtime + Security |
| ADR-0009 | ECS/store | Mutable scene graph ↔ runtime ECS sync modeli | Open | Core + Runtime |
| ADR-0010 | Import/build formatı | glTF/PNG/sound önceliği ve telif sınırları | Open | Asset + Legal |
| ADR-0011 | Commercial license | Proprietary, open core, fully open source alternatifleri | Open | Product + Legal |
| ADR-0012 | AI provider | BYOK / managed billing / local mode | Open | Product + AI + Legal |
| ADR-0013 | Telemetry | Default off / opt-in privacy model | Proposed | Security + Product |
| ADR-0014 | Plugin capabilities | Out-of-process/WASM isolation before untrusted plugins | Proposed | Security + Tech Lead |

Bu tablo kendi başına kabul edilmiş ADR değildir. Mimari değişiklik için tek bir karar dosyası/PR oluşturulması gerekir; burada *öneri durumu* dürüstçe korunur.

## 2. Kritik alternatiflerin analizi

### Renderer

| Seçenek | Artı | Eksi | Araştırma/karar ölçütü |
|---|---|---|---|
| `wgpu` | Çoklu grafik backend soyutlama, Rust ile uygun | Feature/backends farklı olabilir | Device support, performans, shader tooling |
| `ash` + Vulkan doğrudan | Düşük seviye tam kontrol | Çok yüksek iş yükü, multiplatform uyarlama | Hedef cihaz, ekip becerisi |
| Diğer cross-platform grafik kütüphanesi | Farklı lisans / performans | Yetkinlik, ekosistem ve uzun ömür | PoC ve lisans kontrolü |

### Editor UI

| Seçenek | Artı | Eksi |
|---|---|---|
| Native immediate-mode | Hızlı araç üretimi, doğrudan debug UI | Karmaşık panel erişilebilirliği/styling sınırları |
| Native retained-mode | Yerleşik widget/erişilebilirlik potansiyeli | Backend köprüsü ve özelleştirme maliyeti |
| Web UI + native viewport | Geniş frontend ekosistemi | Process/RPC maliyeti, paket boyutu |

### Scripting

WASM ve process sandbox güven sınırını daha iyi kurabilir ancak performans, debug ve platform erişimi ayrı ölçülmelidir. Native plugin performanslı olabilir; kötü niyetli kodu koruma garantisi vermez. Lua benzeri dilin embedding maliyeti/yetkisi ayrıca ölçülür.

## 3. Açık sorular — ürün

| ID | Soru | Varsayılan durum | Karar kapısı |
|---|---|---|---|
| Q-01 | Motor dağıtımı ticari/ücretsiz/open core? | Belirlenmedi | M0 fikri haklar yönü; M8 nihai |
| Q-02 | İlk hedef segment bağımsız geliştirici mi tasarımcı mı? | Hipotez | M6 araştırma |
| Q-03 | 2B desteği 1.0 öncesinde zorunlu mu? | P2, M8 değerlendirmesi | M6 ürün kapsamı |
| Q-04 | En düşük destek GPU/Windows sürümü? | Belirlenmedi | M0/M1 |
| Q-05 | AI görevleri hiç onay olmadan hangi R0/R1 alanında yürüsün? | Default-deny | M3 security/UX review |
| Q-06 | AI provider bağlantısı BYOK mu managed mı? | Belirlenmedi | M6 alpha |
| Q-07 | Proje dosyaları insan okunabilir JSON mı binary mı? | JSON adayı | M2 benchmark |
| Q-08 | Hangi oyun örneği ilk golden vertical slice? | Küçük 3B demo | M4/M5 |
| Q-09 | Plugin SDK için stabil API zamanı? | M7/M8 | M6 ölçümler |
| Q-10 | Repo admin ve ikinci reviewer kim? | Repo sahibi belli, reviewer yok | M0 |
| Q-11 | TÖRÜTGEN adı/alan adı/hak araştırması? | Yapılmadı | Kamuya açılmadan |
| Q-12 | Kurumsal bütçe/kaynak ve yıllık ödeme modeli? | Belirlenmedi | M0 finansal plan |
| Q-13 | Bulut telemetri/distribution service gerekli mi? | Varsayılan off | M6/M7 |
| Q-14 | Hukuki lisans/SBOM/3rd-party notice kararları? | Review gerekli | M5/M8 |

## 4. İlgili belgeler

PRD, Engineering Architecture, AI Agent Protocol, Security/Privacy, Roadmap, Versioning/Releases, Licensing/IP. Belge taslak statüsü, kararların onaylandığını ima etmez.
