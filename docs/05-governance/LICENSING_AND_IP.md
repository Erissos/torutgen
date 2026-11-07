# Lisans, fikri haklar ve ticari dağıtım karar belgesi

**TRG-IP-001 / Status: Unresolved.** Bu teknik/hukuki risk listesidir, avukat görüşü yerine geçmez.

## 1. Başlangıç statüsü

- TÖRÜTGEN private repo ve kapalı geliştirme amaçlıdır. **Engine ürünü için henüz açık kaynak lisansı seçilmedi.**
- Bu dokümantasyon dosyalarının pakete konulması kamuya açık yeniden dağıtım hakkı verildiği anlamına gelmez.
- Repo ilk kez public yapılmadan önce markanın, isim benzerliklerinin, telif katkılarının ve üçüncü taraf lisanslarının hukuk tarafından gözden geçirilmesi gerekir.
- Geçmiş `AI_Engine_Sifirdan_Baslangic_v0.1.zip` prototipi ayrı bir MIT lisans metni içerir. Yeni doküman deposu **onun lisansını değiştirmez**, geçmiş arşivi ayrı tutulur.

## 2. Değerlendirilecek lisans modelleri

| Model | Kullanım/gelir | Risk / ek çalışma |
|---|---|---|
| Proprietary engine | Lisans, gelir paylaşımı, abonelik | Sözleşmeler, dağıtım ve destek gerektirir |
| Open core | Açık çekirdek + ticari hizmetler | Contribution policy, marka, CLA/DCO kararı |
| Permissive OSS | Geniş benimsenme potansiyeli | Ticari ayrıştırma ve bakım yükü |
| Copyleft OSS | Açık türev gerekliliği | Oyun dağıtımı ve statik link ayrıntıları hukuk kontrolü ister |

**Karar kaydı yokken:** Yeni engine için `MIT`, `Apache`, proprietary EULA gibi etiketler ‘onaylı’ sayılmaz; geçmiş prototipin MIT bildirimi korunur.

## 3. Üçüncü taraf bağımlılık kapısı

Her dependency için isim/sürüm, lisans/SPDX, transitive notice, kullanım biçimi, dağıtım etkisi, alternatifler, SBOM, CVE ve bakım durumu. İçerik/codec/font/model lisansları binary paket içinde tekrar gözden geçirilir.

## 4. Asset ve generative AI hakları

- Üretici/servis/sağlayıcı, kullanılan model sürümü (biliniyorsa), ticari kullanım kısıtı, attribution ve varsa input referansları provenance manifest'e işlenir.
- AI hizmetinin ‘bu çıktı bana ait’ ifadesi tek başına telif/marka/kişilik hakkı riskini sıfırlamaz.
- Telifi belirsiz eğitim verisi/marka/logolar/kamuya mal olmuş karakterler ve üçüncü taraf fotoğraflar ayrı kontrol ister.
- Gerekli hak sahipliği kanıtı olmayan asset release candidate içine sessizce alınmaz.

## 5. Katkı ve çalışan/taşeron hakları

İş ilişkisi/iş sözleşmesi, dışarıdan satın alınan assetler, ortak geliştirilen kodlar, AI yardımıyla yazılmış kod, source control geçmişi, lisans bildirimi ve mümkünse DCO/CLA politikası hukuki onayla açıkça düzenlenir. GitHub private erişimi otomatik fikri hak devri değildir.

## 6. Marka ve alan adı

`TÖRÜTGEN` / `TORUTGEN` varyantları için ürün sınıfları, ticaret unvanları, domain ve mağaza kayıtları araştırılır. İsim kullanımı kullanıcı kararıdır ancak ticari marka uygunluğu henüz doğrulanmadı.

## 7. Public ve ücretli dağıtıma çıkış kontrolü

- [ ] Engine license/EULA ve user-game runtime redistribution şartları net.
- [ ] Asset/provenance lisans kapısı çalışıyor; örnek proje hakları denetlenmiş.
- [ ] Third-party notices ve SBOM hazır.
- [ ] AI provider veri/ücret/çıktı hakları incelendi.
- [ ] Gizlilik ve veri işleme politikası gerçek ürün davranışıyla uyumlu.
- [ ] Marka/domain ihlal riski değerlendirildi.
- [ ] Repo visibility, releases ve support/SLA iletişimi onaylandı.
