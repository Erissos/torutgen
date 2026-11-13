# 50 geliştirme — uygulama sırası ve durum

2026-11-08. Kullanıcının 50 öneriyi uygulamaya başlama talimatına göre çalışma sırası. Öneri numarası önceki listedeki kimliği korur; sıra bağımlılıkları izler. Aynı teslimatta UI ve AI araçları birlikte geliştirilir. Bu, yeni tarih/efor veya insan ataması değildir. PRD/ROADMAP normatif kapsamı ve formal kapıları korur.

0.3 sürümü önce paket/sürüm tutarlılığını düzeltti. 0.4, içerik/behavior/collision/standalone oyun dilimini ekler. Aşağıdaki durumlar uygulanan kısmı belirtir; normatif PRD kabulü veya bütün maddenin tamamlanması değildir. Güncel test kimliği release checks kaydındadır.

| Sıra | Öneri | Geliştirme | Durum |
|---|---|---|---|
| 1 | DEV-01 | Genel bileşen sistemi | Çalışan ilk dilim; yerel test kanıtı var |
| 2 | DEV-02 | Bağımsız oyun runtime’ı | Çalışan ilk dilim; yerel test kanıtı var |
| 3 | DEV-03 | Play/Pause/Step/Stop | Çalışan ilk dilim; yerel test kanıtı var |
| 4 | DEV-04 | Sabit simülasyon adımı | Çalışan ilk dilim; yerel test kanıtı var |
| 5 | DEV-05 | Girdi eşleme sistemi | Kısmi: klavye/AI eksenleri ve yeniden eşleme; mouse/gamepad/profil UI eksik |
| 6 | DEV-06 | Oyun davranışı API’si ve script | Çalışan Rhai tick/context/action API; bounded sandbox, custom state ve diagnostic |
| 7 | DEV-07 | Davranışları canlı yenileme | Kısmi: Stop durumunda hash korumalı edit/compile/yeniden Play; Play içinde hot reload yok |
| 8 | DEV-11 | MCP uyumluluk testleri | Kısmi: yerel protokol/GPU/regresyon testleri; geniş istemci/CI matrisi eksik |
| 9 | DEV-12 | Gelişmiş sahne sorguları | Kısmi: isim/tag/component/bounds sorgusu; gelişmiş indeksleme eksik |
| 10 | DEV-14 | Anlamlı değişiklik karşılaştırması | Çalışan ID bazlı semantik diff ve transaction önizlemesi |
| 11 | DEV-19 | Makinece işlenebilir hatalar | Çalışan structured error; script/entity/line/column; bütün alt sistem hata kataloğu eksik |
| 12 | DEV-31 | glTF/GLB içe aktarma | Çalışan statik glTF/GLB importer; skin/morph/BLEND reddedilir |
| 13 | DEV-32 | Texture işleme hattı | Kısmi: PNG/JPEG bounded decode/normalizasyon/hash; mipmap/streaming yok |
| 14 | DEV-33 | Varlık bağımlılık sistemi | Kısmi: canonical immutable cache, dependency hash/reimport/Save As; background watcher yok |
| 15 | DEV-34 | PBR materyaller | Kısmi: core PBR texture/override/tone; IBL/BLEND yok |
| 16 | DEV-35 | Düzenlenebilir ışıklar ve gölgeler | Kısmi: yönlü ışıklar ve primary PCF shadow; spot/nokta ışık yok |
| 17 | DEV-08 | Fizik ve çarpışma | Çalışan ilk dilim: Rapier body/collider, sensor/contact/layer; geniş backend matrisi eksik |
| 18 | DEV-09 | Karakter kontrolcüsü | Çalışan ilk dilim: kinematic sweep, jump/gravity/slope/step; geniş oyun türü matrisi eksik |
| 19 | DEV-41 | Uzamsal ses | Planlandı; tek voice Windows WAV önizlemesi 3B ses yerine geçmez |
| 20 | DEV-30 | Oyun arayüzü sistemi | Kısmi: ortak game state ve score/health/time/win/loss HUD; genel widget sistemi yok |
| 21 | DEV-44 | Bağımsız Windows oyun paketi | Çalışan Windows x64 export ilk dilimi; tekrar manifest ve ayrı dizin/PATH testi |
| 22 | DEV-50 | AI ile tamamlanan örnek oyun | İki örnek public MCP ile boş projeden üretildi; gerçek asset/behavior/collision; release testi gerekir |
| 23 | DEV-13 | AI için proje bağlamı | Kısmi: scene_context, asset/component ve seçili dünya özeti; büyük görev memory/RAG yok |
| 24 | DEV-15 | Deneme sahneleri | Kısmi: dry-run, izolasyon ve replay doğrulama; genel branch/sandbox workspace yok |
| 25 | DEV-16 | Kalıcı işlem günlüğü | Kısmi: kalıcı hash tabanlı audit JSONL; restart sonrası undo/idempotency yok |
| 26 | DEV-17 | Uzun görev yönetimi | Planlandı |
| 27 | DEV-18 | Çoklu ajan işbirliği | Planlandı |
| 28 | DEV-20 | AI geliştirme değerlendirmeleri | Kısmi: otomatik görev bankası ve iki oyun akışı; kör dış sağlayıcı benchmark yok |
| 29 | DEV-21 | Tam panel yerleşimi | Planlandı |
| 30 | DEV-22 | Tam dönüşüm araçları | Kısmi: taşıma gizmosu; group position/rotation/scale alanları; rotate/scale gizmosu yok |
| 31 | DEV-23 | Hizalama ve yakalama | Kısmi: group grid snap; yüzey/vertex snap yok |
| 32 | DEV-24 | Gelişmiş hiyerarşi | Planlandı |
| 33 | DEV-25 | Güçlü toplu özellik düzenleme | Kısmi: atomik çoklu transform/renk/bileşen; tam mixed-value inspector yok |
| 34 | DEV-26 | Prefab sistemi | Planlandı |
| 35 | DEV-27 | Proje yöneticisi | Planlandı |
| 36 | DEV-28 | Gerçek varlık tarayıcısı | Kısmi: gerçek import/reimport/list/instantiate paneli; thumbnail/drag-drop yok |
| 37 | DEV-29 | Oyun hata ayıklayıcısı | Kısmi: pause/step/replay, state ve script diagnostic; breakpoint debugger yok |
| 38 | DEV-36 | Çevre aydınlatması | Planlandı |
| 39 | DEV-37 | Render aşamaları yönetimi | Planlandı |
| 40 | DEV-38 | Büyük sahne çizim optimizasyonu | Kısmi: shared geometry, culling, dirty instance ve 1k/5k bütçe; streaming/LOD yok |
| 41 | DEV-39 | Karakter animasyonu | Planlandı |
| 42 | DEV-40 | Parçacık ve efekt sistemi | Planlandı |
| 43 | DEV-45 | Eklenti SDK’sı | Kısmi: belgeli behavior/component veri sözleşmesi; native plugin ABI yok |
| 44 | DEV-46 | Sürüm kontrolü entegrasyonu | Planlandı |
| 45 | DEV-47 | Ayrıntılı profiler | Kısmi: CPU prepare/tick, GPU shadow/main, mesh/instance ve process bellek; tam timeline yok |
| 46 | DEV-48 | Otomatik kalite hattı | Kısmi: tam yerel release kapısı; remote CI/çok cihaz sertifikasyonu yok |
| 47 | DEV-10 | Yol bulma | Planlandı |
| 48 | DEV-42 | Arazi araçları | Planlandı |
| 49 | DEV-43 | Bölgesel sahne yükleme | Planlandı |
| 50 | DEV-49 | Çok oyunculu altyapı | Planlandı |

Güncel kanıt: [PLAYABLE_RUN_REPORT](../02-engineering/PLAYABLE_RUN_REPORT.md), [SDK](../02-engineering/PLAYABLE_SDK.md), [değerlendirme](ASSESSMENT_0_4.md). Teknik karar/risk/geri dönüş: [ADR-0018](../05-governance/ADR-0018_COMPONENTS_AND_RUNTIME.md), [ADR-0019](../05-governance/ADR-0019_PLAYABLE_PRODUCTION_SLICE.md). 0.3 raporu tarihsel kanıttır. Sonraki kapsam, bu küçük oyun diliminin üzerinde prefab/animasyon, docking/gizmo, background içerik ve daha geniş cihaz testidir.
