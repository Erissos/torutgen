# ADR-0015 — AI-first, sağlayıcı bağımsız M1 bootstrap

**Tarih:** 2026-11-08. **Durum:** Kullanıcının doğrudan geliştirme talimatı kapsamında M1 için uygulandı. İnsan ataması yapılmadı; M0 ve diğer ADR'ler topluca onaylanmış sayılmaz.

## Bağlam ve karar

Kullanıcı, Rust ortamının kurulmasını ve pencere açıp GPU ile 3B küp çizen ilk çalışan motoru açıkça istedi. Ayrıca temel kullanımın AI ile oyun geliştirme olduğunu; Codex, Claude veya başka ajanların bağlanabilmesini, belirli bir özel modelin zorunlu olmamasını belirtti.

- Bağımsız Rust motoru; wgpu 30.0.1, winit 0.30.13, WGSL. Hazır oyun motoru bağımlılığı yok.
- GUI ve dış ajan aynı `torutgen-core` komut çekirdeğini kullanır. Ajan JSON-RPC/MCP stdio ile sahneyi görür/değiştirir; gerçek GPU görüntüsünü PNG olarak alır. Model SDK'sı, bulut hesabı veya API anahtarı motorun gereği değildir.
- Normal oturum içi sahne düzenlemeleri sürekli onay istemez. Sağlayıcıya göre araç kısıtlama yoktur. Kaynak limitleri, tip doğrulaması, revision ve undo veri bütünlüğünü korur; ilk prototipin araç kümesi gelişime açıktır. Shell/işletim sistemi erişimi bu render bootstrap'ının bir özelliği olarak eklenmez.
- Kullanıcının açık talimatı, M0 formal kapanışı beklenmeden bu sınırlı M1 çalışmasını başlatma yetkisidir. Private repo, onay, donanım matrisi ve ilerideki release koşulları otomatik tamamlanmaz.

## Kapsam, kabul ve kanıt

İlgili ID'ler: PRD-ENG-001/002, PRD-REN-001/002/003; temel araç deneyimi için PRD-AI-001/003/005/014 ve PRD-SDK-005'in erken alt kümesi. İlgili dosyalar: Cargo workspace, Core/Renderer/Studio kaynakları, AI_CONNECTION ve M1_RUN_REPORT.

Kabul: yerel Rust build; gerçek native pencere ve GPU cube; camera/depth/resize; model olmadan MCP keşif, scene edit, image capture, dry-run, atomicity ve undo; build/test/lint ve smoke kanıtı. Tam PRD, M2 veya M3 kapısının geçildiği iddia edilmez.

## Risk, test ve geri dönüş

GPU/driver farkları, prototip formatının ileride değişmesi, stdio bağlantısının istemci süreç ömrüne bağlı olması ve henüz tam editör/runtime bulunmaması açık sınırlardır. Gerçek test komutları ve cihaz kapsamı [M1_RUN_REPORT.md](../02-engineering/M1_RUN_REPORT.md) içindedir. Lisans politikası değişmedi; yeni kaynaklar için OSS lisansı seçilmedi, bağımlılıklar kendi lisanslarını korur.

Geri dönüş: yeni uygulamayı kapatın; önceki doküman baz çizgisi değiştirilmeyen `torutgen.git.bundle` içindedir. Özgün ve düzeltilmiş legacy prototipler ayrı kalır. Kullanıcı sahneleri otomatik silinmez veya yeni şemaya göç ettirilmez.
