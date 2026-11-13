# AI teklif, uygulama ve denetim akışı — 0.6.0-dev.4

PRD-AI-007/008/009/015/018. Sağlayıcıdan bağımsız MCP; ayrı model veya anahtar kurulumu gerekmez. İsim/sorumlu ataması yapılmaz. `tools/list` 62 aracın güncel şemasını verir. Bu belge uygulanmış sözleşmeyi açıklar; aynı kaynak/binary hash'li release kapısı Passed değilse sürüm doğrulanmış sayılmaz.

1. `scene_inspect` ile gerçek proje UUID'sini, nesne UUID'lerini ve revizyonu okuyun.
2. `task_propose` isteğine `project_id`, `base_revision`, `title`, `commands` verin. Bu işlem sahneyi, diski ve undo geçmişini değiştirmez. Mevcut komutların sonucu ön denetimden geçer; alan farkları canlı oturumda saklanır. En fazla 64 semantik alan ve 1 MiB; büyük doğrudan işler `scene_apply` ile sürebilir.
3. `task_inspect(task_id)` içindeki `proposed_changes` dizisini okuyun. Seçim **komut numarası değil bu dizinin alan indeksidir**. Vektör/dizi ve eklenen/silinen nesne birer bütün değişikliktir. Bir komut birden fazla alan farkı üretebilir. `editor_command` ile `command: "show_agents"` veya `"layout_ai"`, `task_id` vererek aynı teklifi Studio'da açabilirsiniz. İnsan alanları checkbox ile seçer; yetkili istemci de aynı `task_apply` aracını çağırabilir. İnsan onayı verilmiş gibi kayıt üretilmez.
4. `task_apply` isteğine güncel `base_revision`, `task_id`, `selected_indices` verin. `dry_run: true` hem sahneyi hem teklif durumunu korur. Gerçek uygulama seçilmeyen alanları bırakır, seçilenlerin tüm bağımlılıklarını yeniden denetler. Aynı alanda farklı sonraki değer varsa tüm işlem reddedilir. Farklı alanlardaki sonraki düzenlemeler korunur. Seçim sırası sonucu değiştirmez. Başka işlemle zaten aynı değere gelmiş alanlar bu görevin geri alma kaydına sahiplenilmez.
5. `task_validate` ile uygulanmış görev için açık bir kontrol tanımı gönderin. Sonuç ajan beyanı değildir; motor ayrı CPU dünyasında gerçek Rhai/fizik adımlarını çalıştırır. `task_inspect` / `task_list` ilerlemeyi, gözlenen değerleri ve hataları verir. Sahne, açık Play oturumu, disk ve undo geçmişi değişmez.
6. `scene_save` kaydı açıkça yapar. `task.saved`, son proje kaydındaki görev alanlarıyla ilgilidir; test başarı durumu değildir. `task_revert` sadece bu görevin gerçekten değiştirdiği alanları üç yönlü denetimle geri alır. Kaynak script/model dosyaları ve dış sağlayıcı etkileri geri yazılmaz.

Örnek denetim tanımı; UUID'ler önce gerçek sahneden okunmalıdır:

```json
{
  "steps": [{"ticks": 60, "input": {"move_x": 0}}],
  "assertions": [
    {"kind": "game_value", "key": "score", "value": 60},
    {"kind": "entity_exists", "id": "00000000-0000-0000-0000-000000000001", "exists": true},
    {"kind": "transform_near", "id": "00000000-0000-0000-0000-000000000001", "field": "rotation", "value": [0,60,0], "tolerance": 0.001}
  ]
}
```

Bu beklentiler her oyun için doğru değildir. Örnekteki skor/dönüş davranışı sahnede gerçekten bulunmalı; yanlış beklenti Failed olur ve gerçek değer raporlanır. `game_value` skaler JSON eşitliğidir; eksik alan `null` beklentisini geçirmez. Gözlenen büyük metinler ve karmaşık değerler sınırlı özetle gösterilir; karşılaştırma özgün değer üzerinde yapılır. `transform_near` konum/dönüş/ölçek için açık tolerans kullanır. Boş `assertions` yalnız hata vermeden çalışmayı denetler; oyun amacını veya tasarım kalitesini doğrulamaz. Studio'nun “60 adım hata denetimi” bu dar kapsamlı kontroldür.

`verified_current` yalnız Passed sonucu aynı proje yolu, kaynak oturumu ve revizyon üzerinde geçerliliğini koruyorsa true olur. Sahne düzenleme, geri alma, yeniden açma ve kurtarma önceki başarıyı güncel kanıt olmaktan çıkarır; geçmiş rapor görünür kalır. Kaynak SHA-256 canonical sahne örneğine aittir; pretty JSON dosyasının byte hash'i değildir. Bir görevle ilişkilendirme, ajanın bütün niyetinin doğru olduğu anlamına gelmez. Yalnız çalıştırılan adımlar ve verilen beklentiler kanıtlanır.

`task_cancel` bekleyen teklifi sahneyi değiştirmeden iptal eder. Uygulanmış işi geri alma `task_revert` ile ayrıdır. `task_cancel_validation` sıradaki denetimi çıkarır veya çalışan denetimi güvenli tick sınırında durdurur. İptal, rollback veya başarılı test diye raporlanmaz. Bitmiş denetimi iptal isteği yeniden yazmaz.

Bir denetim worker'ı, en fazla dört bekleyen/çalışan denetim, son 64 görev için son rapor tutulur. Denetimde en fazla 8 girdi bölümü, toplam 600 `step` çağrısı, 32 beklenti, 16 KiB tanım, 16 MiB sahne örneği, 64 aktif davranış, 1024 collider ve 2 milyon mesh-collider üçgeni kabul edilir. 15 saniye bütçesi güvenli adım sınırlarında denetlenir; tek native fizik adımını zorla kesme vaadi yoktur. Won/lost oyun tick'ini durdurabilir; işlenen çağrı ve gerçek simülasyon tick sayıları ayrı raporlanır. Denetim GPU/işitilen ses/fiziksel girdi/insan oynanabilirlik testi değildir. Read-only sunucu sonuçları okuyabilir; teklif veya denetim başlatamaz/iptal edemez.

Görev/teklif/rapor canlı oturum kapsamındadır; 64 görev ve 16 MiB değişiklik geçmişi sınırı vardır. Sonuçları kalıcı kanıt için istemci tarafında saklayın. Audit olayları aktör, kaynak ve istek/yanıt hash'lerini içerir; tam script/prompt kaydetmez. [SDK](PLAYABLE_SDK.md), [bağlantı](AI_CONNECTION.md), [UX kabulü](../04-design/UX_ACCEPTANCE_8_6.md).
