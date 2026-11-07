# Katkı rehberi (private development)

1. Issue açın: kapsam, `PRD-*` ID'si, kabul kriterleri, risk ve bağımlılıkları ilişkilendirin.
2. `main` üzerinde doğrudan değişiklik yapmayın; `feat/`, `fix/`, `docs/`, `chore/` veya `spike/` dalı açın.
3. Commit mesajları `type(scope): summary` biçiminde Conventional Commits kullanır.
4. PR açıklamasında neden, tasarım seçenekleri, doğrulama, geri alma, güvenlik/lisans etkisi ve ekran görüntüleri (varsa) bulunmalı.
5. Kod veya tasarım üretimi başlamadan önce ilgili karar/PRD durumu kontrol edilmeli.
6. Sırlar, özel proje verisi, AI prompt/cevap logları ve ücretli varlıklar commit edilmez.
7. Belgeler Türkçe; API adları İngilizce/ASCII; başka diller ürünün ayrı yerelleştirme kaynaklarıdır.
8. İyileştirmeler için PRD, sürüm/şema ve test matrisi aynı PR'de güncellenir.
9. İlk tek-kişilik aşamada kendi PR'ını onaylama GitHub tarafından desteklenmediğinden zorunlu review sayısı ekibe göre aşamalı etkinleştirilir.

Bkz. `docs/03-delivery/DELIVERY_GOVERNANCE.md`.
