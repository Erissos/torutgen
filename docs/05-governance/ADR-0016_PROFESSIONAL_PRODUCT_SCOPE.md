# ADR-0016 — profesyonel ürün kapsamı ve AI birincilliği

**Tarih:** 2026-11-08. **Durum:** Kullanıcının kapsamlı/profesyonel motor yönlendirmesi ürün planına uygulandı; teknik kütüphane seçimleri ve release onayları ayrı kalır. İnsan ataması yapılmadı.

## Karar ve gerekçe

Kullanıcı, küçük bir küp/komut demosunun nihai kapsam olmasını reddederek profesyonel oyun motoru istedi. M1 bootstrap'ın amacı değişmez; profesyonel motorun tamamlandığı iddia edilmez. Var olan PRD kapsamı [PROFESSIONAL_PRODUCT_TARGET.md](../01-product/PROFESSIONAL_PRODUCT_TARGET.md) içinde somut Studio, oyun geliştirme çekirdeği, üretim alpha'sı ve beta/1.0 teslimatlarına bağlanır.

Plan düzeltmeleri:

- Dış AI istemcisi, sağlayıcı değiştirme, görüntü ve standart köprü M3 temel kapsamıdır; M6'ya bırakılmaz. PRD-AI-009/010/012/014 öne alınır; AI-009/010 dış istemci modeline göre açıklanır.
- PRD-AI-019, açık motoru yaşatan yeniden bağlanmayı; PRD-AI-020, asset/oyun davranışı/playtest/build araçlarıyla uçtan uca AI geliştirmeyi tanımlar.
- PBR/gölge ve shader cache M5'e, script/behavior izolasyonu M4'e, skeletal animation M6'ya taşınır. Recovery M2–M3, temel komut paleti ve çoklu seçim M3 kapsamına alınır.
- AI-001'in kabulü yalnız tek örnek komut eşitliğini değil, editörün mutasyon yüzeyinin araç eşliğini de ister.

## Gereksinim, test ve risk

İlgili ID'ler: PRD-ENG-006; PRD-EDT-006/007/009; PRD-REN-005/006; PRD-RNT-006/007; PRD-AI-001/009/010/012/014/019/020. Etkilenen dosyalar: PRD, traceability matrix, test kataloğu, backlog, ROADMAP ve ilgili mimari/UX notları. Kabul metinleri ve değişen gate/öncelikler CSV'lerde eşlenir. Yeni testler plan durumundadır; bu belge uygulanmış özellik veya geçmiş test sonucu üretmez.

**Risk:** İşleri öne almak ilk kullanılabilir ürünün iş yükünü artırır; bağımlılıklar ve kapsam birlikte gözden geçirilmelidir. Tarih/efor taahhüdü verilmez. Teknik spike'lar ilgili subsystem uygulanmadan önce yapılır. RISK-002 kapsam büyümesi ve RISK-006 veri kaybı bağlamında bu plan değişikliği izlenir; mevcut risk sahipleri yalnız rol olarak kalır.

**Doğrulama:** Belge doğrulayıcısı ve 35 regresyon testi; PRD↔CSV metadata/bağlantı/dependency kontrolü; mevcut motor executable/lock hash'lerinin değişmediğinin kontrolü. Gerçek ürün kabulü yeni D1–D4 demo kapıları ve PRD testleriyle ileride yapılacaktır.

**Geri dönüş:** Düzenleme öncesi 0.2.0 kaynak/belge ve paket metaverisi paket kökündeki `planning-snapshots/pre-adr-0016-docs-0.2.0.zip` içinde saklanır. Yeni ADR tarihsel kayıt olarak korunarak ilgili önceki dosyalar buradan geri yüklenebilir; docs/v0.1.0 bundle daha eski ilk referanstır. Kullanıcı projeleri, engine binary'si, sahne şeması ve lisans değişmedi.
