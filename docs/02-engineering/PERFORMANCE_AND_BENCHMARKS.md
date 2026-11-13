# Performans bütçesi ve benchmark yaklaşımı

**Güncel ölçüm:** 0.4 yerel kapısı 1280×800 üzerinde 1.000/5.000 instance (yüzde 10 hareketli), CPU prepare/tick p95, shadow+main GPU timestamp ve process working set ölçer. Bütçeler 8 ms / 8 ms / 12 ms / 1024 MiB; HUD/present GPU süresine dahil değildir. RTX 5070 Ti tek makine kanıtı [PLAYABLE_RUN_REPORT](PLAYABLE_RUN_REPORT.md) içindedir. Aşağıdaki 1080p/iki referans makine hedefleri henüz kabul edilmiş değildir.

**Durum:** Hedefleri kalibre edilmesi gereken taslak. Gerçek benchmark sonucu / donanım kaydı henüz yok.

## 1. Referans donanım politikası

M0'da aynı bütçe aralığında iki makine seçilecek: `REF-LOW` (minimum destek hedefi) ve `REF-DEV` (tipik geliştirici PC). GPU/driver, RAM, CPU, OS build, monitör ölçeği, güç profili ve termal durum kayıt altına alınır. Dizüstü/entegre GPU ek regresyon hattı olarak değerlendirilir.

## 2. Hedef tablosu (öneri)

| Metrik | Çalışma yükü | Ön hedef | Ölçüm ve uyarı |
|---|---|---|---|
| Editor p95 interactivity | `SCENE-LARGE` 5.000 nesne; drag/inspector | ≤ 50 ms | 100+ işlem p95; `REF-DEV` |
| Render frame time p95 | `SCENE-TINY-3D` 1080p VSync off | ≤ 16,7 ms | 300+ frame, CPU/GPU separate |
| Render crash / device lost | 20 resize, alt-tab, GPU reset simulation | 0 unrecoverable crash | Platform matrix |
| Save/load correctness | `SCENE-BROKEN` + golden corpus | 0 veri kaybı | Semantic hash verify |
| Serialization budget | `SCENE-LARGE` | Kalibre edilecek | Dosya boyutuna ve disk NVMe/HDD'ye göre |
| Startup | Warm editor launch `REF-DEV` | ≤ 5 s p95 | 30+ runs; cold ayrı |
| Agent tool dry-run p95 | 50-entity local batch | Kalibre edilecek | Model latency hariç kernel süresi |
| Peak memory | `SCENE-LARGE` | Kalibre edilecek | OS working set + asset/cache breakdown |
| Export build | 1 küçük demo | Kalibre edilecek | Cold/warm, cache etkisi ayrılır |
| Power/thermal | Laptop integrated GPU (opsiyon) | Kalibre edilecek | Şarjda/pilde karşılaştırma |

**Önemli:** 60 FPS ile 16,7ms frame time aynı hedefi yaklaşık ifade eder; VSync, frame pacing, stutter ve pencereleme etkilerini ayrı raporlamak gerekir.

## 3. Performans regresyon kapısı

M6'dan itibaren en az iki sürüm ve aynı rig karşılaştırılır. Önerilen PR uyarısı: p95 frame/edit latency +%10'dan fazla bozulma; otomatik blok kararı ölçüm gürültüsü analizinden sonra verilir. Kritik veri bütünlüğü veya güvenlik testi performans gerekçesiyle devre dışı bırakılmaz.

## 4. Profiler ölçüm alanları

CPU main thread frame time, render prepare, GPU timestamp (destekleniyorsa), draw calls, visible instances, allocation count, peak RSS, scene serializer time, asset import time ve AI local tool dispatch latency. Ölçüm verisi yerel/gizli tutulur; opt-in olmadan merkezi servis yok.

## 5. Yük testleri

- 1/100/1.000/5.000 entity scaling, transform-heavy ve material-heavy ayrı.
- 1/10/100 asset import queue scaling; cache hit/miss.
- 10 tekrarlı undo/redo batch; reversibility ve memory.
- 2 eşzamanlı editör/agent mutasyonu; conflict/throughput.
- Driver change, shader cache invalidation, GPU adapter fallback.

## 6. Benchmark rapor formatı

Run ID, date, version, commit SHA, target OS, CPU, RAM, GPU, driver, power profile, build mode, workload, runs, median/p95/p99, cold/warm, known bottleneck, regression decision, evidence link, author/reviewer. Eksik rig bilgili sayı PRD hedefini kanıtlamaz.
