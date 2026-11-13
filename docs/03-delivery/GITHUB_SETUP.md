# GitHub Private Repo — DevOps/Governance Setup Playbook

**Amaç:** Repo `Erissos/torutgen` özel oluşturulduktan sonra TÖRÜTGEN'i güvenli, izlenebilir, otomasyon dostu şekilde işletmek. **Durum: Uzak repo oluşturulmadı.**

## 1. GitHub yetenek ve erişim notu

Mevcut GitHub connector yalnız mevcut repoların dosya/issue/branch/PR gibi işlemlerini sağlayabiliyor; yeni depo oluşturma yeteneği bulunmuyor. Otomatik olarak GitHub hesabı adına özel depo açılmış değildir. Bu paket `GITHUB_IMPORT_README.md` içinde tek komutlu CLI yüklemeye hazırlanmıştır. İstenirse GitHub Work/Cloud Browser üzerinden UI ile repo açılması farklı bir iş akışıdır.

**Açılacak depo:** Owner `Erissos` (bağlı hesap), Name `torutgen`, Title/description `TÖRÜTGEN — Independent AI-native game engine (private development)`, **Visibility PRIVATE**, default branch `main`, issues enabled, wiki/discussions disabled başlangıç tercihi.

## 2. Oluşturma ve doğrulama

1. Bu paketteki `torutgen.git.bundle` ile ilk baz çizgiyi klonlayın, sonra paketin güncel `repository/` içeriğini klona kopyalayın; kökteki `GITHUB_IMPORT_README.md` adımlarını izleyin. Bundle tek başına yerel `0.1.1` düzeltmelerini içermez. İki belge kontrolünü çalıştırıp değişiklikleri yeni commit olarak kaydedin; mevcut tag'i taşımayın.
2. GitHub CLI'da `gh auth login` ile doğru `Erissos` hesabını seçin.
3. `gh repo create Erissos/torutgen --private --source . --remote origin --push`.
4. `git push origin --tags` (docs annotated tag dahil).
5. `gh repo view Erissos/torutgen --json visibility,nameWithOwner,url,defaultBranchRef` ile `PRIVATE`, `main`, sahip ve URL doğrulayın.
6. `.github` dosyaları, commit ve `docs/v0.1.0` tag'i uzakta görülüyor mu kontrol edin.

Bu komutlar *çalıştırılmadı*. Kullanıcı doğru hesabı, repo adını ve visibility'yi görmeden bilinmeyen bir depoya push edilmez.

## 3. Repository Settings — güvenli öneri

| Alan | Öneri | Neden | Durum |
|---|---|---|---|
| Visibility | **Private** | Ticari fikir/IP | GitHub'da yapılmadı |
| Default branch | `main` | Tek trunk | Yerelde hazır |
| Features / Issues | On | Backlog+triage | Yapılmadı |
| Features / Wiki | Off | İkinci kaynak oluşmasın | Yapılmadı |
| Discussions | İlk etapta Off | Yönetim karmaşıklığı | Yapılmadı |
| Merge | Squash On; Merge commit Off; Rebase Off öneri | Linear ve semantik commit | Yapılmadı |
| Auto-delete head branches | On | Dal hijyeni | Yapılmadı |
| Actions default permissions | Read-only `contents` | Least privilege | Repo workflow içinde kısıtlı |
| GitHub secret scanning | Planın sunduğu korumaları etkinleştir | Yanlış anahtar sızması | Plan/ayar kontrolü gerekli |
| Dependabot alerts/updates | Kodla birlikte etkinleştir | Paket riskleri | Yapılmadı |
| Private vulnerability reporting | Kullanılabiliyorsa aç | Güvenli disclosure | Yapılmadı |
| Collaborator invitations | En az yetki; 2FA zorunluluğu org'a bağlı | IP güvenliği | Yapılmadı |
| Require signed commits | Ekip/gereklilik kararı | Provenance | Opsiyonel, yapılmadı |
| Audit/repo access review | Aylık öneri | Hesap erişimi | Süreç taslağı |

## 4. Main branch ruleset (conditional on GitHub plan)

`Settings → Rules → Rulesets → New branch ruleset` (mevcut UI değişebilir). `main` için öneri:

- Force-push kapalı; branch delete kapalı.
- Changes via pull request: açık. Tek kişilik başlangıçta **0 zorunlu ayrı reviewer**; ikinci yetkili katkıcı eklendiğinde **1**, kritik güvenlik/format/SDK için **2** reviewer + code owner policy. Tek kullanıcının kendi PR'ını onaylamasını bekleyen kilitli durum yaratılmamalı.
- Required status checks: **sadece gerçek workflow ilk yeşil çalıştıktan sonra** `docs-quality` (ileride `rustfmt`, `clippy`, `unit`, `integration`, `security`, `platform smoke`) ekle. Olmayan check'i zorunlu seçip repo kilitleme.
- Bypass: hiç kimseye sınırsız otomatik istisna yok. Admin emergency bypass olursa gerekçeli kayıt + incident/PR.
- Tags: `v*` ve `docs/v*` silme/taşıma kısıtı (plan destekliyorsa).

**Plan kısıtı:** GitHub Rulesets public repos'da Free, private repos'da GitHub Pro/Team/Enterprise Cloud kapsamında sunulur (koşullar değişebilir). Uygulamadan önce planı doğrulayın; private Free'de aynı garantiyi ‘aktif’ saymayın.

## 5. CI/CD planı — Faz bazlı

**M0 docs only:** `.github/workflows/docs-quality.yml` (repo açıldıktan sonra çalışabilir): doğrulayıcı regresyon testleri, dosya varlığı, PRD/matris/test/backlog ilişkileri, CSV integritesi, bağımlılıklar, sürüm metni ve yerel dosya bağlantıları. Git tag'inin veya paket kökündeki manifestin doğruluğu bu repo içi kontrolle kanıtlanmaz; import sırasında ayrıca incelenir. Kullanılan `actions/checkout` SHA sabitlenir; token readonly. **Bu ortamda GitHub Actions run yapılmadı.**

**M1–M3 engine:** Cargo fmt, clippy, unit + property, dependency audit, artifacts. Rust compiler matrix ve platform yükü değerlendirilir.

**M5–M6:** Windows build/export, corpus smoke, secret scan, provenance, nightly benchmark ve AI sandbox tests. API secretleri PR testlerine açılmaz.

**M7+:** Multi-OS matrix, visual/GUI test, SBOM/attestation, release candidate, manual approval + signed artifact.

## 6. Issue, label, milestone ve Projects

- Issue templates kurulu: `bug_report.yml`, `feature_request.yml`, `technical_task.yml`.
- PR template, CODEOWNERS ve SECURITY politikası mevcut.
- İlk labels/milestones şeması: `docs/03-delivery/GITHUB_METADATA.csv`; GitHub'a **henüz aktarılmadı**.
- Backlog kaynağı: `BACKLOG.csv` (tamamı `Proposed`); GitHub issue olarak **henüz yaratılmadı**.
- Kanban önerisi: `Intake → Ready → In Progress → In Review → Verified → Done`, ayrıca `Blocked`; status tanımları issue ID/test ile uyumlu.

## 7. Issue/PR politikası

Her issue'da `PRD-*` veya açıkça gerekçeli `ops` bağı, DoD ve milestone; her PR'da test kanıtı, risk, security/legal etkisi, rollback ve release note. Code owner satırları org kurallarıyla uyumlu ama `@Erissos` kendi PR'ına onay veremez. Sadece CODEOWNERS dosyası korumanın **etkin olduğu anlamına gelmez**.

## 8. Release ve tag yönetimi

Docs tag: `docs/v0.1.0` annotated. Engine tag: `v0.1.0-alpha.1` ancak gerçek motor build/test sonrası. Github Release'te taslak metin otomatik başarı iddiası içermez. Değişmez source commit, artifact SHA, kompatibilite ve security gate imzalı kayda bağlanır.

## 9. Post-create verification checklist

- [ ] `Erissos/torutgen` URL açılıyor, hesap doğru, **PRIVATE** etiketi görülüyor.
- [ ] Varsayılan `main`; docs ve Git files görünür; eski prototip public paylaşılmamış.
- [ ] `docs/v0.1.0` tag commit'e bağlı.
- [ ] Issues, CODEOWNERS, PR templates ve docs CI doğru çalışıyor.
- [ ] Plan destekliyorsa main ruleset gerçekten etkin; direct push denemesi güvenli şekilde engelleniyor.
- [ ] En az 1 PR docs workflow run yeşil; required status check ancak sonra açılmış.
- [ ] Secrets, OAuth scopes ve collaborators gözden geçirildi.
- [ ] Labels/milestones ayrı import edildi ve sayıları doğrulandı.
- [ ] Repo Settings ekran görüntüsü (private, protected main, workflow permissions) iç kayıt olarak saklandı.
- [ ] Kritik riskler, sahipler ve ADR durumları güncellendi.

İlave referans: https://docs.github.com/en/repositories/creating-and-managing-repositories/creating-a-new-repository ve https://cli.github.com/manual/gh_repo_create.
