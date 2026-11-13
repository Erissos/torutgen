# Teslimat, sorumluluklar ve çalışma standartları

**Statü:** Taslak iç politika. Başlangıçta görevleri bir kişi üstlenebilir; rol/sorumluluk yok sayılmaz.

## 1. Definition of Ready (DoR)

Issue başlayabilmek için: (1) problem ve kullanıcı değeri, (2) PRD/ADR bağı, (3) kapsam dışı, (4) ölçülebilir kabul, (5) bağımlılık, (6) risk & lisans/data etkisi, (7) tahmin/owner ve milestone **atanmış** olmalı. `Ready` statüsü bunları gerektirir; backlog'a kaydedilmesi tek başına ready değildir.

### Backlog alanlarının sözleşmesi

- `depends_on`: bağımlılık yoksa `None`; aksi hâlde noktalı virgülle ayrılmış gerçek `issue_key` değerleri veya `gate:M0` biçiminde **önceki** bir milestone'un kapanışı. Aynı milestone gate'ini istemek, sonraki faza bağımlı olmak ve döngü yasaktır. `To be refined` / `M0 planning` bağımlılık kimliği değildir.
- İlk M0–M2 işleri için `Draft … person-days` aralıkları yalnız yeniden değerlendirilecek iş büyüklüğüdür: ilgili alanda deneyimli bir kişinin mevcut kapsamı yerel olarak gerçekleştirmesi ve ilgili test/incelemeyi hazırlaması varsayılır. Ekip kapasitesi, öğrenme süresi, donanım/erişim beklemeleri ve onay bekleme süresi dahil değildir. Bu aralıklar ölçülmüş hız veya tarih taahhüdü değildir; toplanarak teslim tarihi hesaplanmaz.
- Sonraki fazlarda `Not estimated` bilinçli olarak korunur; iş ayrıştırılmadan ve önceki kapının verileri görülmeden kesin efor üretilmez. `Ready` öncesinde tahmin ve kabul planı yeniden incelenir.
- Kullanıcının talebiyle bu düzeltmede **hiçbir insan ataması yapılmadı**. `owner_role` yalnız işin gerektirdiği roldür. Bütün işler `Proposed` kalır; taslak tahmin ve geçerli bağımlılık bu işleri kendiliğinden `Ready` yapmaz. Atama ve diğer M0 koşulları kapanmadan M0 signoff verilmez.

## 2. Definition of Done (DoD)

- Uygulama değişiklikleri ilgili testleri geçirir; veri kaybı/secret/privacy/regression incelemesi vardır.
- Gereksinim test/evidence link'i traceability matrix'e işlenir.
- Code review, README/API, migration, changelog ve kullanım kılavuzları gerekiyorsa güncellenir.
- Birden fazla platformu etkileyen işte resmi destek matrisine uygun kanıt bulunur.
- Kritik açık veya belirsiz lisans kararı varsa release gate geçilmez.
- Ürün sahibi/teknik lider ‘Done’ dediğinde demo/kanıt mevcuttur; ‘implement edildi ama test edilmedi’ Done değildir.

## 3. RACI (taslak)

| Karar/İş | Product Owner | Technical Lead | Security Lead | QA/Release | Legal/IP |
|---|---|---|---|---|---|
| Product scope & PRD | A/R | C | C | C | C |
| Architecture/ADR | C | A/R | C | C | I |
| AI permission safety | C | R | A | C | C |
| Renderer/platform target | C | A/R | C | C | I |
| Test/evidence strategy | C | R | C | A/R | I |
| Engine release candidate | A | R | C | R | C |
| Critical security release veto | I | R | A | R | C |
| Privacy/commercial license | A | C | R | I | A/R (hukuk onayı gerektiğinde) |

A=Accountable (tek onay sahibi atanmalı), R=Responsible, C=Consulted, I=Informed. `Legal/IP` ayrı A gibi görünen satırlar formal ortak kontrol gerektirir; nihai tek hesap verebilir rol ilgili karar kaydında belirlenir.

## 4. Kısa toplantı/güncelleme ritmi

| Ritim | İçerik | Çıktı |
|---|---|---|
| Haftalık ürün | Milestone hedefleri, kullanıcı sorunu, yeni risk | Scope/owner güncelleme |
| Haftalık teknik | ADR, bağımlılık, regressions, açık güvenlik konuları | Decision log + issue ilişkisi |
| İki haftada bir demo | Kullanıcı akışı, test kanıtı, crash/perf | Gate evidence / demo notu |
| Her RC öncesi | Release checklist, CI/SBOM/lisans/compat | Release go/no-go |
| Her kritik olay sonrası | Neden, tespit, düzeltme, önleme | Blameless postmortem |

Bu sıklıklar ekip ölçeğine göre sadeleştirilebilir; kayıt ilkesi değişmez.

## 5. Risk kabulü ve istisna

Riskler `RISK_REGISTER.csv` içinde owner, trigger, likelihood, impact, action, contingency taşır. Güvenlik/kişisel veri lisansları ‘varsayılan kabul’ değil, yazılı onay gerektirir. Kritik release risk istisnası gerekiyorsa ürün ve güvenlik sorumluları birlikte incelemelidir.

## 6. Değişiklik politikası ve RFC

- P0 gereksinim kaldırmak, mimari motor bağımsızlığını değiştirmek, AI araçlarına sınırsız shell izni eklemek **major design change** sayılır ve ADR + PRD revision gerektirir.
- Yeni modül veya bağımlılık: neden/alternatifler/riski/geri dönüşü/uyum testi ile ADR.
- Geriye uyumsuz şema: migration planı ve kullanıcı veri koruması olmadan merge edilemez.
- Planlı ‘spike’lar süresi/çıktısı sınırlı araştırmadır; production feature teslim edildiği izlenimi yaratmaz.

## 7. Karar mekanizması

`Proposed → Discussed → Accepted / Rejected / Superseded`. Sadece Accepted ADR normatifleşir. Yüksek riskli kararlar ve değişiklikler README + PRD + traceability + changelog üzerinde uygun şekilde yansıtılır.
