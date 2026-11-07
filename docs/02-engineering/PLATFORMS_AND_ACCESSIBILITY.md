# Hedef platformlar, erişilebilirlik ve yerelleştirme

## 1. Platform stratejisi

| Hedef | Editör | Oyun export | Öncelik | Durum |
|---|---|---|---|---|
| Windows 11 x64 | M1–M3 | M5 | Birincil | Plan |
| Windows 10 x64 | Fizibilite/ürün kararı | Fizibilite | Karar bekliyor | Destek sözü yok |
| Linux x64 (X11/Wayland) | M7 hedefi | M7 hedefi | İkincil | Plan |
| macOS arm64 | M7 hedefi | M7 hedefi | İkincil | Plan |
| macOS x64 | Market ve donanım desteği araştırması | Araştırma | Sonraki | Söz yok |
| Web browser / WASM | Araştırma | Araştırma | P2 | Resmi destek yok |
| Android / iOS | Araştırma | Araştırma | P2 | Resmi destek yok |
| PlayStation/Xbox/Switch | NDA/SDK sertifikasyon, ticari ilişki | Araştırma | P2+ | Resmi destek yok |
| VR/AR | Ayrı RFC | Ayrı RFC | P2+ | Resmi destek yok |

**Donanım:** M0'dan önce minimum spec ilan edilmez. Vulkan/Metal/DX12 backend yetenekleri wgpu sürümü ve gerçek GPU driver matrisiyle doğrulanır.

## 2. Geliştirici deneyimi

Türkçe ve İngilizce UI kapsamı başlangıç tasarımına dâhil edilir. Dosya ve proje API alanları İngilizce/ASCII olarak tanımlanır; Unicode entity/görünür proje adları desteklenir. Sağdan sola diller/İME, platform karakter seti ve dosya yolu normalizasyonu için ayrı test planı gerekir.

## 3. Erişilebilirlik tasarım gereksinimleri

- Klavye ile panel dolaşımı, focus order, görünür focus.
- Screen reader için kontrol/öğe etiketleri; gizmo'ların alternatif inspector yöntemi.
- Metin ölçekleme ve yüksek kontrast/hatalar için sadece renk ile anlam aktarmama.
- Hareketli AI ilerleme/animasyonda reduced-motion tercihi.
- AI izin diyaloglarında risk anlamını açık metinle bildirme; şifreli/teknik mesajın yanında kullanıcı açıklaması.
- Hata mesajları doğrulanabilir ve eyleme dönük, çakışma çözümü tek bakışta anlaşılır.
- Test hedefi WCAG 2.2 AA'dan yararlanmak; masaüstü engine için resmi erişilebilirlik uygunluğu denetim yapılmadan ilan edilmez.

## 4. Lokalizasyon ilkeleri

UI metinleri koddan bağımsız resource kataloglarına ayrılır; metin birleşimiyle dil bilgisi ihlali oluşmayacak format seçilir. Sayı, para, tarih, ondalık ayracı ve klavye eşlemesi locale'le tutarlı olur. AI prompt lisanı ile motor API dili birbirine karıştırılmaz. Testte özellikle Türkçe `I/İ/ı/i` normalizasyonları denenir.

## 5. Uyumluluk ve QA

Platform matrix her release için `Supported/Experimental/Unsupported` ilan eder. Smoke testler: yeni proje, save/load, viewport, mouse/keyboard, GPU init, export-run, crash report, AI offline. Destek iddiası olmayan platforma ‘çalışır’ denmez.
