# AI Agent Tool Protocol — ön sözleşme (TRG-AIP-001)

**Durum:** Tasarım belgesi. Buradaki endpoint/command adları örnektir; hiçbirinin implemente edildiği iddia edilmez. İlgili gereksinimler: `PRD-AI-*`, `PRD-SEC-*`, `PRD-SCN-007`, `PRD-SCN-012`.

**Canlı Studio 0.2 ayrımı:** [AI_CONNECTION.md](AI_CONNECTION.md) çalışan 29 araçlık kalıcı MCP stdio/yerel IPC yüzeyini belgeler. Bu, aşağıdaki tam sözleşmenin approval/budget/kalıcı audit yeteneklerinin uygulandığı anlamına gelmez. Canlı araçlar tools/list ile keşfedilir.

## 1. Ürün farkı: ‘AI engine içinden yetkili araç kullanır’

AI ajanı gelen kullanıcı isteğini işler ve bir plan önerir. AI **kanonik oyun verisinin sahibi değildir**. TÖRÜTGEN `Agent Gateway` sadece şemalı, izinli, kota sınırlı komutları uygular. Editor UI ve AI aynı kernel'i çağırır; insanın gizmo üzerinden yaptığı düzenleme de audit/revision sağlar.

## 2. Araç yüzeyi (öneri)

| Araç ailesi | İlk hedef | Etki | Varsayılan izin |
|---|---|---|---|
| `project.inspect` / `scene.list` | M3 | Read-only sahne özeti | `scene:read` |
| `entity.get` / `entity.query` | M3 | Tipli ID ve bileşen inceleme | `scene:read` |
| `scene.validate` | M3 | Modifikasyonsuz doğrulama | `scene:read` |
| `command.dry_run` | M3 | Beklenen diff + izin + risk | `scene:read` + teklif scope |
| `command.apply` | M3 | Atomik mutasyon | `scene:write` + onay politikası |
| `command.undo` / `command.redo` | M3 | Kayıtlı mutasyon | `scene:write` |
| `viewport.snapshot` | M6 | Görsel veri okuma | `viewport:capture` + transfer ayrı |
| `asset.inspect` / `asset.import` | M5–M6 | Asset durumu ve import | `asset:read` / `asset:write` |
| `project.build` | M5 | Artifact üretimi | `build:create` |
| `project.publish` | Sonraki faz | Dış servis etkisi | `publish:external` + açık onay |

**V1'de genel amaçlı shell, arbitrary FS, browser session, remote code execution veya native plugin yükleme aracı bulunmaz.** Gerekirse ilave güvenlik mimarisi ve ADR gerekir.

## 3. Request envelope alanları

| Alan | Tip / davranış | Doğrulama |
|---|---|---|
| `protocol_version` | SemVer-kompatibilite etiketi | Major uyumsuzsa reject |
| `request_id` | Tekil request kimliği | Boş olamaz; audit anahtarı |
| `idempotency_key` | Tekrar isteklerinde aynı sonucu bağlar | Proje + actor + operation kapsamlı |
| `actor_id` / `actor_type` | İnsan/agent/CLI | Güvenilir auth context üzerinden, prompt'tan alınmaz |
| `project_id`, `scene_id` | UUID/referans | Scoped access |
| `base_revision` | Son okunan canonical revision | Stale write reddi |
| `operation` + `arguments` | Sürüm ve şema | Unknown field politika/strict validation |
| `dry_run` | Kalıcı yazma yapma/etki önizle | True durumunda no mutation |
| `approval_token` | Yetkili kullanıcı onayı | Görev, diff hash, expiry, actor'a bağlı |
| `resource_budget` | Time/token/call/cost upper bound | Hard limit + audit |
| `deadline` | Task timeout | Geçmiş deadline reddedilir |

Güvenlik kritik alanların hiçbiri LLM'nin ‘kendini admin sayması’ ile belirlenmez. Sunucu bunları trusted session ile karşılaştırır.

## 4. Sonuç envelope

- `status`: accepted / committed / rejected / conflict / cancelled / errored / needs_approval.
- `request_id`, `transaction_id`, `old_revision`, `new_revision`, `changed_entity_ids`.
- `semantic_diff`, `validation_results`, `warnings`, `resource_usage`, `estimated_vs_actual_cost` (varsa).
- `undo_token`, TTL/kapsam, `audit_ref`, `retryable` ve güvenli hata mesajı.
- `model_output` hiçbir zaman tek başına kanıt değildir; motorun doğrulama sonucundan ayrılır.

## 5. Mutasyon yaşam döngüsü

```mermaid
flowchart TD
  A[User intent] --> B[Plan / tool proposal]
  B --> C{Tool allowed?}
  C -- No --> X[Reject and audit]
  C -- Yes --> D[Validate schema, actor, scope, revision]
  D --> E{Dry-run / risk and cost review}
  E --> F{Approval required?}
  F -- Yes --> G{User approves exact diff?}
  G -- No --> X
  G -- Yes --> H[Atomic apply]
  F -- No --> H
  H --> I[Verify invariants and audit]
  I --> J[Present result, undo, tests]
```

## 6. Atomiklik, idempotency ve çakışma

- `apply` bir command batch'in tamamını uygular veya sıfır yan etki üretir. Kısmi uygulanmış işlem başarı olarak dönmez.
- Aynı idempotency key ve aynı payload tekrar geldiğinde başka mutasyon yapılmaz; farklı payload aynı anahtarla reddedilir.
- `base_revision` stale ise `conflict` + ilgili güncel semantik fark döner; LLM otomatik force-push yapamaz.
- Görev uzun sürüyorsa mutasyonlar ayrık, onaylı transaction'lar biçiminde tasarlanır; iptal edilen kuyruk işler durdurulur.
- Kullanıcının bir değişiklik setinin alt kümesini seçmesi **yeni diff ve gerekirse yeni onay** gerektirir; eski onay seçime taşınmaz.

## 7. Risk ve izin sınıfları

| Sınıf | Örnek | Politika |
|---|---|---|
| R0 | Listele, doğrula | Proje read scope; audit (gerekirse özet) |
| R1 | Yeni nesne, transform | Proje write scope, undo ve dry-run; ayara bağlı review |
| R2 | Sil, refactor, asset overwrite | Destructive scope, açık hedef ve user approval |
| R3 | Ağ/harici LLM, ücretli üretim | Provider opt-in, veri özetini göster, bütçe sınırı |
| R4 | Export/public paylaşım, dış script, paket yayın | Ayrı publish/admin onayı, güvenlik ve lisans gate |

User approval token'ları bir diff hash ve kapsamına bağlanır, UI penceresi kapandığında/sona erdiğinde otomatik genişlemez.

## 8. Hata sözleşmesi

| Kod ailesi | Anlam | Retry yaklaşımı |
|---|---|---|
| `INVALID_ARGUMENT` | Şema/parametre hatası | Input düzelt; otomatik aynı tekrar yok |
| `ENTITY_NOT_FOUND` | Kimlik kayıp | Refresh, kullanıcıya çakışmayı bildir |
| `REVISION_CONFLICT` | Stale state | Yeni revision ile dry-run, approval gerektiğinde yenile |
| `PERMISSION_DENIED` | Yetki yetersiz | Yetki iste; bypass yapma |
| `APPROVAL_REQUIRED` | Onay bekleniyor | Kullanıcı beklenir, otomatik kabul yok |
| `BUDGET_EXCEEDED` | Limit | İşlem durur; kullanıcı yeni limit belirlemeden devam etmez |
| `RATE_LIMITED` | Provider limiti | Backoff, üst retry sınırı |
| `UNSUPPORTED_VERSION` | Protokol/şema uyumsuz | Migration/uyum penceresi, sessiz fallback yok |
| `CANCELLED` | Kullanıcı/system iptal | Yarım kalan mutasyon yok |
| `INTERNAL_ERROR` | Bug/infra | Sanitized hata + audit; secrets sızdırılmaz |

## 9. Provider adapter tasarımı

- Desteklenen sağlayıcılar teknik ve ticari karar sonrası eklenir; marka modeli değişimi ürün çekirdeğine bağımlı olmaz.
- Prompt, tool schema ve provider usage raporu ayrı versiyonlanır; model logları varsayılan olarak proje dışına çıkmaz.
- İstek öncesi hedef, payload sınıfı (gizli, kaynak, ekran görüntüsü), ücret tahmini ve ilgili token kapsamı gösterilir.
- Local model modu ileride mümkün olabilir; performans ve uyumluluk kanıtı olmadan ürün sözü verilmez.
- MCP standart köprü olarak ayrı süreç veya modül olabilir; çekirdek yazma kapısını bypass etmez.

## 10. AI kalite test bankası

En az 30 baseline görev: 10 tek nesne, 10 hiyerarşik/çoklu işlem, 5 çakışma/undo, 5 kötü niyetli prompt/asset ve izin senaryosu. Model/versiyon, temperature, verilen bağlam, token/call sayısı, izin sonucu, görev başarısı, yanlış mutasyon, cost ve gecikme kaydedilir. Yapay zekânın metni değil **kanonik proje durumunun doğru olması** asıl ölçümdür.

## 11. Görünür AI UX

Ajan ‘yaptım’ dediğinde UI en az şunları gösterir: gerçek uygulanan diff, değişen ID'ler, kanıt/önizleme, hata/uyarı, undo, kalan bütçe. Planlama ile uygulama ayrı renk/etiket; planlanan ama uygulanmayan değişiklikler ‘tamamlandı’ sayılamaz.
