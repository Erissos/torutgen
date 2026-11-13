# ADR-0022 — Kayıtlı bileşenlerin doğrudan Inspector'da düzenlenmesi

08.11.2026; 0.6.0-dev.3. PRD-EDT-001/003/007/008/009/010, PRD-SCN-008/009/012; M2–M3, D1–D2. Kullanıcının profesyonel editör ve beş UX alanı talebinin devamıdır. İnsan atanmaz. Son testli 0.6.0-dev.2 korunur.

Sorun: Inspector sadece dört isteğe bağlı bileşen sunarken fizik, karakter, davranış ve oyun verisi başka sekmededir. Kullanıcı mevcut collider'ı görmez; eklenen Character tek başına geçersizdir. Şemadaki nullable/UUID alanları ve birden fazla nesneye uygulanacak özel alanlar tutarlı davranmalıdır.

Karar: bütün kayıtlı bileşenler ortak şema tabanlı alanlarla Inspector'da gösterilir; transform gerekli temel alandır. Yerel Entity çalışma kopyası, grup hedefleri, üç yönlü alan denetimi, tek undo ve kayıt/kurtarma sözleşmesi korunur. Geçersiz değişiklik inline açıklanır; kaynak/undo değiştirilmez, taslak bırakılmaz. Statik/dinamik/karakter hazır kurulumları mevcut modelin yerel sınırlarından collider üretir; karakter bağımlılıkları birlikte kurulur. Script seçiminden kod editörüne doğrudan geçilir.

Gelişmiş JSON çalışma alanı ve eski Component günlükleri desteklenir. Aynı bileşende ikinci taslak varsa görünür uyarı/gezinti sunulur; iki taslak sessizce birbirini ezmez. Kamera primary rolü tekil tutulur; grup seçiminde diğer kameralara true kopyalanmaz. Kaldırma bağımlılıkları ve hazır kurulumun değiştirdiği alanlar açıkça gösterilir. Kullanıcı kaynak dosyası veya sağlayıcı hesabı değiştirilmez.

Kabul: kayıtlı on türün erişilebilir alanları/ekleme/kaldırma; model/script UUID seçimi ve nullable alanların hatasız açılması; gerçek egui sayı/checkbox/menu etkileşimi; hazır karakter kur→çarpışma/Play→tek undo; çoklu farklı değerler ve tekil primary; eski/bozuk/çatışan çalışma kopyalarının korunması. Native GPU/UIA %100/%200 ve dar pencere, public MCP kaynak/undo/kayıt/kurtarma ve iki backend release kapısı. Fiziksel fare/klavye ve insan görev başarısı otomatik teste eşitlenmez.

Risk: aynı bileşenin iki çalışma kopyası, yanlış şema varsayılanı, uygulanamayan preset, grup alanının yanlış çoğaltılması, 200% ölçekte kırpılma. Geri dönüş 0.6.0-dev.2 binary/ZIP/tam kaynak snapshot; schema 4 ve günlük v2 korunur. Kabul geçmeden aktif paket değiştirilmez; 8,6 üstü puan insan kanıtı olmadan ilan edilmez.
