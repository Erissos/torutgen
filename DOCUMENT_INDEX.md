# Doküman indeksi

**Normatiflik:** PRD gereksinimleri ve kabul kriterleri `Normatif/Taslak`, ADR'ler `Önerildi`, iç işleyiş dosyaları `Prosedür/Taslak` statüsündedir. Hiçbiri kendiliğinden onaylanmış sayılmaz.

| Grup | Dosya | Amaç |
|---|---|---|
| 01 Ürün | `docs/01-product/PRD.md` | Ana ürün gereksinimi, test edilebilir kabul |
| 01 Ürün | `docs/01-product/PROFESSIONAL_PRODUCT_TARGET.md` | Profesyonel motor kapsamı ve bütün ürün teslimatları |
| 01 Ürün | `docs/01-product/PERSONAS_AND_JOURNEYS.md` | Personalar, yolculuk ve JTBD |
| 01 Ürün | `docs/01-product/COMPETITIVE_POSITIONING.md` | Pazar yaklaşımı, rekabet hipotezleri |
| 01 Ürün | `docs/01-product/TRACEABILITY_MATRIX.csv` | PRD ID → test → milestone → sahip |
| 02 Teknik | `docs/02-engineering/ARCHITECTURE.md` | Sınırlar, katmanlar, veri akışı |
| 02 Teknik | `docs/02-engineering/AI_AGENT_PROTOCOL.md` | İzinli araçlar, iş akışı, hata/geri alma |
| 02 Teknik | `docs/02-engineering/AI_CONNECTION.md` | Çalışan MCP stdio araçları ve bağlantı |
| 02 Teknik | `docs/02-engineering/M1_RUN_REPORT.md` | Gerçek pencere/GPU/test kanıtları |
| 02 Teknik | `docs/02-engineering/SCENE_AND_PROJECT_FORMAT.md` | Dosya şeması ve migration ilkeleri |
| 02 Teknik | `docs/02-engineering/ENGINE_SUBSYSTEMS.md` | Render, runtime, fizik, ses, varlık, export |
| 02 Teknik | `docs/02-engineering/EXTENSIBILITY_AND_SDK.md` | Eklenti/SDK güven sınırları |
| 02 Teknik | `docs/02-engineering/SECURITY_AND_PRIVACY.md` | Tehdit modeli, veri ve izin |
| 02 Teknik | `docs/02-engineering/QUALITY_AND_TESTING.md` | Test piramidi ve kalite kapıları |
| 02 Teknik | `docs/02-engineering/PERFORMANCE_AND_BENCHMARKS.md` | Hedef bütçe ve ölçüm metodolojisi |
| 02 Teknik | `docs/02-engineering/PLATFORMS_AND_ACCESSIBILITY.md` | OS, erişilebilirlik, lokalizasyon |
| 03 Teslimat | `docs/03-delivery/ROADMAP.md` | Faz, gate, bağımlılık, kapsam kırılımı |
| 03 Teslimat | `docs/03-delivery/BACKLOG.csv` | Öncelikli iş havuzu |
| 03 Teslimat | `docs/03-delivery/RISK_REGISTER.csv` | Riskler, tetikleyiciler, yanıtlar |
| 03 Teslimat | `docs/03-delivery/VERSIONING_AND_RELEASES.md` | Sürüm ve uyumluluk politikası |
| 03 Teslimat | `docs/03-delivery/GITHUB_SETUP.md` | GitHub private repo / issue / branch ayarları |
| 03 Teslimat | `docs/03-delivery/DELIVERY_GOVERNANCE.md` | DoR, DoD, RACI, toplantı ritmi |
| 04 Tasarım | `docs/04-design/EDITOR_UX_SPEC.md` | Panel mimarisi, AI UX, geri bildirim |
| 05 Yönetişim | `docs/05-governance/DECISIONS_AND_OPEN_QUESTIONS.md` | ADR, kararlar, araştırma listesi |
| 05 Yönetişim | `docs/05-governance/LICENSING_AND_IP.md` | Fikri haklar ve lisans kararı |
| 05 Yönetişim | `docs/05-governance/REVIEW_FIXES.md` | İnceleme düzeltmeleri, test planı, risk ve geri dönüş |
| 05 Yönetişim | `docs/05-governance/ADR-0015_AI_FIRST_BOOTSTRAP.md` | AI-first M1 başlangıç kararı |
| 05 Yönetişim | `docs/05-governance/ADR-0016_PROFESSIONAL_PRODUCT_SCOPE.md` | Profesyonel ürün hedefi, öne alınan işler ve kabul |
| `.github/` | Issue/PR şablonları, CODEOWNERS | İşleyiş için repo içinde etkinleşir |
| Kök | `SECURITY.md`, `CONTRIBUTING.md`, `AGENTS.md` | Güvenlik, katkı ve ajan işleyişi |

Güncel uygulama: [PLAYABLE_RUN_REPORT](docs/02-engineering/PLAYABLE_RUN_REPORT.md), [PLAYABLE_SDK](docs/02-engineering/PLAYABLE_SDK.md), [AI_CONNECTION](docs/02-engineering/AI_CONNECTION.md). [0.4 değerlendirmesi](docs/03-delivery/ASSESSMENT_0_4.md), [ACCEPTANCE_6](docs/03-delivery/ACCEPTANCE_6.md), [50 iş durumu](docs/03-delivery/DEVELOPMENT_50.md), [ADR-0019](docs/05-governance/ADR-0019_PLAYABLE_PRODUCTION_SLICE.md).

[Studio 0.2](docs/02-engineering/STUDIO_RUN_REPORT.md), [runtime 0.3](docs/02-engineering/RUNTIME_RUN_REPORT.md) ve M1 raporları tarihsel kayıttır. Formal ürün planı/kapıları güncel küçük oyun kabulünden ayrı tutulur.

- [UX uygulama ve doğrulama](docs/02-engineering/UX_RUN_REPORT.md)
- [UX >8,6 kabulü](docs/04-design/UX_ACCEPTANCE_8_6.md)
- [UX karar kaydı](docs/05-governance/ADR-0020_UX_PRODUCTION_WORKFLOW.md)
