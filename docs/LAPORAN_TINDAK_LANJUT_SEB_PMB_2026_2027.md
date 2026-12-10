# Laporan Tindak Lanjut Evaluasi PMB 2026/2027: Penguatan & Uji Beban Sistem CBT / SEB

**Tanggal:** 9 Desember 2026  
**Aspek/Bagian:** Kendala SEB di laman PMB  
**Kendala/Permasalahan PMB 2026/2027:** Error saat sedang menjalani tes online menggunakan Safe Exam Browser (SEB)  
**Dampak yang Ditimbulkan:** Peserta mengalami kepanikan, kehilangan waktu pengerjaan, dan berisiko gagal menyelesaikan tes/tidak terkirim jawaban secara sempurna.  
**Usulan Tindak Lanjut/Perbaikan:** Melakukan peningkatan kapasitas server dan uji beban sistem SEB sebelum pelaksanaan tes massal.  
**Pihak Terkait:** BPSI, Panitia PMB, Pengembang Aplikasi SEB / Sistem CBT Kampus

---

## 1. Ringkasan Eksekutif

Sebagai tindak lanjut langsung atas evaluasi PMB 2026/2027, tim pengembang telah menyelesaikan:
1. **Migrasi & Hardening Backend CBT ke Rust (`unpak_cbt_api`)** dengan arsitektur Modular Monolith (CQRS + Repository + DDD) yang 100% kompatibel dengan kontrak HTTP/SignalR frontend SEB eksisting, sekaligus menambal celah reliabilitas, kebocoran/kelelahan koneksi database, dan potensi kehilangan jawaban peserta saat tes massal.
2. **Audit Skema & Konfigurasi Database `unpak_cbt_server`** yang menemukan penyebab utama lonjakan latensi dan error saat trafik tinggi (indeks kunci yang belum terpasang pada tabel berkapasitas >114 ribu baris dan `innodb_buffer_pool_size` yang hanya 16 MB pada lingkungan uji).
3. **Pengembangan Harness Uji Beban SEB Berulang (`seb_load_test`) & Pelaksanaan Uji Beban Nyata** dari **100 hingga 1.000 peserta SEB konkuren** sekaligus 10 monitor proktor SignalR WebSocket terhadap MariaDB dan Redis nyata.

**Hasil Kunci Uji Beban (Pasca-Hardening + Indeks):**
- **Hingga 1.000 peserta SEB serentak** (`16.000` request ujian aktif + `1.000` registrasi massal): **0,00% error HTTP**, throughput puncak **`3.545 – 4.206 req/detik`**, **100,00% integritas jawaban tersimpan tepat di database (`10.000/10.000`, 0 jawaban hilang)**, **100,00% kelengkapan audit `log_ujian` atomik (`12.000/12.000`, 0 log hilang)**, **100,00% konsistensi kuota Redis**, dan **100,00% pengiriman broadcast SignalR (`30.000/30.000` frame)** hanya dengan **`DB_MAX_CONNECTIONS=50`**.
- Pengujian beban serentak juga berhasil **menemukan dan membereskan bug deadlock connection pool kritis** pada jalur registrasi/reschedule sebelum sistem masuk ke pelaksanaan tes massal.

---

## 2. Akar Masalah Teknis yang Ditemukan

Hasil audit kode backend, uji beban konkuren, dan inspeksi langsung database `unpak_cbt_server` mengungkap enam sumber utama error saat tes massal SEB:

| No | Temuan Teknis | Dampak pada Peserta SEB Saat Tes Massal | Status |
|---|---|---|---|
| 1 | **Deadlock Connection Pool saat Registrasi/Reschedule Massal** (`POST /Ujian`, `POST /Ujian/Reschedule`) — transaksi `UnitOfWork` menahan seluruh koneksi pool lalu memanggil query non-transaksi ke pool yang sama | Terbukti di uji beban awal: saat ≥50 peserta mendaftar bersamaan, **100% request menggantung 15 detik dan gagal HTTP 500** (`PoolTimedOut`). | **Diperbaiki** |
| 2 | **Potensi InnoDB Gap-Lock Deadlock (Error 1213)** pada pengecekan kuota `SELECT COUNT(*) ... FOR UPDATE` di tabel `ujian` | Registrasi massal di jadwal yang sama berisiko saling mengunci dan gagal acak. | **Diperbaiki** |
| 3 | **Query Validasi Berurutan & Double-Fsync pada Jalur Kirim Jawaban (`PUT /Ujian/Cbt`)** | 4 query validasi berjalan sekuensial sehingga memperpanjang waktu respon tiap klik jawaban saat puncak beban. | **Diperbaiki (Paralel + Atomik `UnitOfWork`)** |
| 4 | **Ketiadaan Indeks pada Kolom Hot-Path di `unpak_cbt_server`** (`ujian.uuid`, `ujian.status`, `ujian_cbt(id_ujian, id_template_soal, trial)`, `template_soal.uuid`, `template_pilihan.uuid`, `jadwal_ujian.uuid`, `bank_soal.uuid`) dengan `ujian_cbt` sudah mencapai **114.114 baris** | Setiap klik jawaban peserta memicu pemindaian tabel berulang; p95 `PUT /Ujian/Start` membengkak **~7x lebih lambat** (`167,33 ms` vs `23,98 ms`). | **Skrip Indeks Siap (`002_performance_indexes.sql`)** |
| 5 | **Insert Soal CBT Satu per Satu (N+1) & Buffer SignalR Sempit (512)** | Pendaftaran massal menahan transaksi lama dan dashboard proktor berisiko kehilangan event saat gelombang start/done serentak. | **Diperbaiki** |
| 6 | **Konfigurasi Database Terbatas pada Baseline Server** (`innodb_buffer_pool_size = 16 MB`, `max_connections = 151`) | Data 114 ribu+ baris tidak muat di RAM buffer pool sehingga disk I/O jenuh saat puncak ujian. | **Rekomendasi BPSI (Bagian 5)** |

---

## 3. Tindak Lanjut Perbaikan yang Telah Dilaksanakan (Backend Rust)

Seluruh perubahan berikut sudah diimplementasikan, lolos pemeriksaan ketat (`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, tanpa `unsafe`/`unwrap`/`expect`/`panic`), dan lulus 21/21 unit & E2E test:

1. **Penghapusan Deadlock Transaksi & Gap-Lock InnoDB**
   - Menambahkan `UjianRepository::get_by_no_reg_and_jadwal_tx` agar lookup dalam `CreateUjian` dan `RescheduleUjian` selalu memakai koneksi transaksi yang sama (0% risiko starvation deadlock).
   - Mengganti `SELECT COUNT(*) ... FOR UPDATE` pada `ujian` menjadi primary-key record lock tunggal pada `jadwal_ujian` (`SELECT id FROM jadwal_ujian WHERE id = ? FOR UPDATE`) sebelum menghitung kuota.
2. **Jalur Kirim Jawaban Cepat & Audit `log_ujian` Atomik Anti-Hilang (`PUT /Ujian/Cbt`, `Start`, `Done`)**
   - Pembacaan validasi jadwal, pilihan jawaban, dan baris CBT dijalankan paralel dengan `tokio::join!` sebelum transaksi dibuka (tidak menahan koneksi pool saat baca).
   - Perubahan status/jawaban (`update_tx` / `update_answer_tx`) dan pencatatan audit `log_ujian` (`log_repo.insert_tx`) dijalankan **atomik dalam satu transaksi `UnitOfWork` tunggal** sehingga **0% risiko jawaban tersimpan tanpa `log_ujian`** sekaligus meringkas dua *disk fsync* InnoDB menjadi satu kali `COMMIT`.
3. **Bulk Multi-Row `INSERT` `ujian_cbt`**
   - Penyisipan soal peserta saat pendaftaran digabung menjadi batch multi-row (hingga 100 baris/query) dalam satu transaksi atomik.
4. **Pengendalian Connection Pool & Readiness Probe**
   - Penambahan konfigurasi `DB_MAX_CONNECTIONS` (default `50`), `DB_MIN_CONNECTIONS` (default `5`), dan `DB_ACQUIRE_TIMEOUT_SECS` (default `15`) dengan `idle_timeout(300s)` dan `test_before_acquire(false)` agar 500–1.000+ peserta SEB tetap termultipleks aman di bawah batas `max_connections` MariaDB.
   - Penambahan endpoint **`GET /health/ready`** (ping `SELECT 1` + metrik `dbPoolSize`/`dbPoolIdle`, status `200 OK` / `503 Service Unavailable`) untuk pemantauan BPSI & load balancer.
5. **Penguatan SignalR Real-Time Monitoring**
   - Kapasitas kanal broadcast `/JadwalUjianHub` ditingkatkan dari `512` menjadi **`4096`** frame.
6. **Skrip Indeks Non-Destruktif (`migrations/002_performance_indexes.sql`)**
   - Menggunakan `CREATE INDEX IF NOT EXISTS` (aman & idempoten pada MariaDB 10.4+) untuk 11 indeks jalur kritis.

---

## 4. Hasil Uji Beban Nyata (SEB Mass-Exam Load Test)

### 4.1 Lingkungan & Metodologi Uji
- **Mesin Uji:** Apple M1 Pro (8 core), 16 GB RAM, macOS ARM64 (`Darwin 24.6.0`).
- **Backend:** Binary rilis `unpak_cbt_api` (Rust `1.99.1`, `--release`), `DB_MAX_CONNECTIONS=50`, `DB_MIN_CONNECTIONS=5`, `DB_ACQUIRE_TIMEOUT_SECS=15`.
- **Database & Cache:** MariaDB `10.4.28` (`max_connections=151`, `innodb_buffer_pool_size=16,0 MB`, `innodb_flush_log_at_trx_commit=1` — kondisi disk-sync ketat) + Redis `8.4.0`.
- **Skala Data Uji:** Setiap skenario dijalankan pada database sementara terisolasi (tanpa menyentuh `unpak_cbt_server`) yang diisi **100.000 baris historis `ujian_cbt`** (mereplikasi skala produksi 114.114 baris), 1 bank soal berisi **40 soal** (`TPA`, `BI`, `MTK`) × 4 pilihan (160 `template_pilihan`), serta **10 klien proktor WebSocket SignalR** aktif bersamaan.
- **Alur Simulasi per Peserta SEB:**
  1. *Skenario A (Registrasi Massal):* `POST /Ujian` serentak (masing-masing membuat 1 baris `ujian` + 40 baris `ujian_cbt` + update kuota Redis + broadcast SignalR).
  2. *Skenario B (Puncak Ujian SEB Aktif):* Serentak menjalankan `PUT /Ujian/Start` → `GET /Ujian/{id}/{noReg}` → `GET /Ujian/Cbt/{uuid}` → `GET /TemplatePertanyaan/BankSoalV2/{bs}` → `GET /TemplateJawaban/BankSoalV2/{bs}` → 10–15 kali kirim jawaban `PUT /Ujian/Cbt` → `PUT /Ujian/Done`.
  3. *Skenario C (Audit Integritas):* Verifikasi langsung ke MariaDB bahwa setiap jawaban yang dipilih peserta cocok 100% di database (0 hilang, 0 tertimpa), seluruh ujian berstatus `done`, counter Redis tepat, dan frame SignalR diterima penuh.

### 4.2 Dampak Perbaikan Deadlock & Indeks (`100 Peserta SEB`, 100.000 Baris Historis)

| Kondisi Uji | Registrasi (`POST /Ujian`) | Ujian Aktif (`2.100 req`) | `PUT /Ujian/Start` p95 | `PUT /Ujian/Cbt` p50 / p95 | `PUT /Ujian/Done` p95 | Error Rate | Integritas Jawaban |
|---|---:|---:|---:|---:|---:|---:|---:|
| **Sebelum Fix Deadlock** (skema awal) | 100% timeout (`15.031 ms`) | Tidak tercapai | — | — | — | **100,00%** | 0 / 1.500 |
| **Pasca-Fix, Tanpa Indeks `002`** | `821,2 req/s` (p95 `117,11 ms`) | `2.586,6 req/s` (`0,81 dtk`) | `167,33 ms` | `29,55` / `65,27 ms` | `73,38 ms` | **0,00%** | 1.500 / 1.500 (100%) |
| **Pasca-Fix + Indeks `002`** | `398,8 req/s` (p95 `240,00 ms`) | **`3.892,7 req/s` (`0,54 dtk`)** | **`23,98 ms` (~7x lebih cepat)** | **`21,47` / `48,10 ms`** | **`16,09 ms` (~4,6x lebih cepat)** | **0,00%** | **1.500 / 1.500 (100%)** |

> **Catatan:** Penambahan indeks menaikkan throughput saat ujian berlangsung sebesar **+50,5%** (`2.586,6` → `3.892,7 req/s`) dan memangkas latensi p95 mulai ujian hingga **7x** serta p95 selesai ujian **4,6x**, dengan kompensasi waktu registrasi pra-ujian yang sangat kecil (<0,25 detik untuk 100 pendaftar serentak).

### 4.3 Hasil Uji Skalabilitas Multi-Tier (100 – 1.000 Peserta SEB Serentak)

Seluruh skenario berikut menggunakan skema dengan `002_performance_indexes.sql`, 100.000 baris historis `ujian_cbt`, `DB_MAX_CONNECTIONS=50`, dan 10 monitor SignalR aktif:

| Jumlah Peserta SEB Konkuren | Total Request Ujian Aktif | Waktu Total & Throughput Ujian | `PUT /Ujian/Cbt` (Kirim Jawaban) p50 / p95 / p99 | `PUT /Ujian/Start` p95 | `PUT /Ujian/Done` p95 | HTTP Error | Integritas Jawaban DB | SignalR Terkirim (10 Proktor) | Memori RSS Gabungan (Server + Klien Uji) |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **100 peserta** (15 jwb/org) | 2.100 req | `0,54 dtk` (**3.892,7 req/s**) | `21,47` / `48,10` / `65,55 ms` | `23,98 ms` | `16,09 ms` | **0 (0,00%)** | **1.500 / 1.500 (100%)** | **3.000 / 3.000 (100%)** | `21,2 → 58,0 MB` |
| **250 peserta** (15 jwb/org) | 5.250 req | `1,42 dtk` (**3.687,8 req/s**) | `60,93` / `111,72` / `215,57 ms` | `51,63 ms` | `46,76 ms` | **0 (0,00%)** | **3.750 / 3.750 (100%)** | **7.500 / 7.500 (100%)** | `20,9 → 100,3 MB` |
| **500 peserta** (15 jwb/org) | 10.500 req | `2,50 dtk` (**4.206,0 req/s**) | `100,02` / `182,90` / `380,07 ms` | `77,86 ms` | `83,85 ms` | **0 (0,00%)** | **7.500 / 7.500 (100%)** + `8.500/8.500` log | **15.000 / 15.000 (100%)** | `21,0 → 176,5 MB` |
| **1.000 peserta** (10 jwb/org) | 16.000 req | `4,51 dtk` (**3.545,4 req/s**) | `257,03` / `529,25` / `771,73 ms` | `196,10 ms` | `181,78 ms` | **0 (0,00%)** | **10.000 / 10.000 (100%)** + `12.000/12.000` log | **30.000 / 30.000 (100%)** | `20,7 → 320,7 MB` |

**Ringkasan Registrasi Massal (`POST /Ujian`) pada Tier yang Sama:**
- **100 peserta:** 100/100 sukses dalam `0,25 dtk` (`398,8 req/s`, p95 `240,00 ms`, 0% error, Redis `100/100`).
- **250 peserta:** 250/250 sukses dalam `0,49 dtk` (`506,1 req/s`, p95 `469,57 ms`, 0% error, Redis `250/250`).
- **500 peserta:** 500/500 sukses dalam `0,91 dtk` (`547,2 req/s`, p95 `840,26 ms`, 0% error, Redis `500/500`).
- **1.000 peserta:** 1.000/1.000 sukses dalam `2,01 dtk` (`498,0 req/s`, p95 `1.888,52 ms`, 0% error, Redis `1.000/1.000`).

### 4.4 Evaluasi Ukuran Connection Pool (`DB_MAX_CONNECTIONS`: 50 vs 100 vs 120 vs 200)

Pengujian tambahan dilakukan pada beban puncak **1.000 peserta SEB serentak** (`16.000` request ujian aktif) dengan MariaDB masih pada pengaturan bawaan (`max_connections = 151`, `thread_handling = one-thread-per-connection`):

| `DB_MAX_CONNECTIONS` | Registrasi (`POST /Ujian`) | Ujian Aktif (`16.000 req`) | `PUT /Ujian/Cbt` p50 / p95 / p99 | `PUT /Ujian/Start` p95 | Kesesuaian vs Default MariaDB (`151`) |
|---:|---:|---:|---:|---:|---|
| **`50` (Direkomendasikan)** | **`485,9 req/s`** (`2,06 dtk`) | **`3.747,2 req/s`** (`4,27 dtk`) | **`241,0` / `569,5` / `862,6 ms`** | **`174,31 ms`** | **Optimal & aman** (sisa ~101 slot DB) |
| **`100`** | `412,0 req/s` (`2,43 dtk`) | `2.943,2 req/s` (`5,44 dtk`, **-21,5%**) | `321,8` / `749,3` / `1.012,9 ms` | `200,94 ms` | Aman (sisa ~51 slot), namun **lebih lambat** |
| **`120`** | `378,6 req/s` (`2,64 dtk`) | `2.932,0 req/s` (`5,46 dtk`, **-21,8%**) | `320,4` / `640,8` / `947,1 ms` | `299,65 ms` | Risiko mepet (sisa ~31 slot), **makin lambat** |
| **`200`** *(jika DB masih default)* | — | — | — | — | **Berbahaya:** memicu `ERROR 1040: Too many connections` |

**Kesimpulan Sizing Connection Pool:**
- **Jangan set `DB_MAX_CONNECTIONS=200` jika MariaDB masih default (`max_connections = 151`).** Total `DB_MAX_CONNECTIONS` seluruh instance aplikasi wajib selalu lebih kecil dari `max_connections` MariaDB (minimal menyisakan 50–100 slot cadangan untuk admin/monitoring/layanan lain).
- **Pool lebih besar tidak otomatis lebih cepat.** Karena MariaDB memakai `one-thread-per-connection`, membuka 100–200 koneksi aktif bersamaan di CPU 4–8 core justru memperbesar *context switching* dan kontensi lock InnoDB (throughput turun **~21,5%**). Membiarkan 1.000+ peserta antre secara asinkron di Rust lalu dieksekusi cepat melalui **50–60 koneksi pool** terbukti jauh lebih cepat dan stabil.
- Jika BPSI memang ingin menaikkan `DB_MAX_CONNECTIONS=200` (misalnya pada server DB ≥16 vCPU atau sebagai total gabungan dari 3–4 instance Rust masing-masing 50 koneksi), naikkan terlebih dahulu `max_connections = 400` dan pertimbangkan `thread_handling = pool-of-threads` di konfigurasi MariaDB.

### 4.5 Validasi Independen Grafana `k6` 5 Menit — Chain Lengkap Frontend (`1.000.000` `ujian`, `5.000.000` `ujian_cbt`, Puncak `2.000` VU)

Untuk verifikasi eksternal independen terhadap binary standalone `unpak_cbt_api` (port `8081`, proses terpisah) dengan alur request persis seperti frontend React (`Ujian.jsx → UjianDetail.jsx → SoalUjian.jsx [TPA, BI, MTK] → PUT /Ujian/Cbt → Verifikasi answeredCount → PUT /Ujian/Done`):

- **Dataset Database Terisolasi (`unpak_cbt_k6_stress`, total `1,02 GB` sebelum tes):**
  - `1` `bank_soal`, `100` `template_soal` (`TPA`: 50, `BI`: 25, `MTK`: 25), `400` `template_pilihan` (A–D), `1` `jadwal_ujian`.
  - **`1.000.000`** baris `ujian` (`no_reg` unik, UUID v4 acak) + **`5.000.000`** baris `ujian_cbt` (`50.000` peserta aktif × 100 soal).
- **Profil Stress Test `k6 v1.7.1` (`5 menit` + graceful stop `18 dtk`):**
  - Ramp agresif: `0 → 200` (30 dtk) → `500` (1 mnt) → `1.000` (1 mnt 15 dtk) → **`2.000` VU** (1 mnt 45 dtk) → `0` (30 dtk), 33 request/iterasi (3 jawaban per kategori = 9 jawaban/peserta).
- **Hasil Mentah `k6` (tanpa manipulasi):**
  - Total HTTP Request: **`557.358` request** (`1.752,21 req/detik`, **`9,3 GB`** respons JSON diterima).
  - HTTP Error (`http_req_failed`): **`0,00%` (`0` gagal dari `557.358` request)**.
  - Frontend Chain Checks (`checks_succeeded`): **`100,00%` (`624.660 / 624.660` lulus)**.
  - Ketahanan Pool & Memori: MariaDB `Threads_connected` terkunci stabil di **`52`** (jauh di bawah default `151`), `Threads_running` puncak `54`, RSS proses standalone `unpak_cbt_api` **`265,8 MB`** (`1,6%` RAM), `/health/ready` tetap `200 OK` (`dbPoolIdle: 49/50`) pasca-tes.
  - **Threshold yang Terlewati (Temuan Jujur Puncak 2.000 VU):** `ep_put_cbt` mencapai **`p(95) = 2,45 dtk`** (`K6_EXIT_CODE=99`, melewati batas `<2,0 dtk`) saat 2.000 VU memadati 50 koneksi MariaDB yang hanya memiliki `innodb_buffer_pool_size = 16 MB` untuk data `1,02 GB` (64x lebih besar dari buffer pool) ditambah pola frontend yang memuat ulang `TemplatePertanyaan/BankSoalV2` (4×) dan `TemplateJawaban/BankSoalV2` (3×, 400 baris `ORDER BY RAND()`) di setiap perpindahan kategori.

| Endpoint (Chain Frontend `Ujian.jsx → UjianDetail.jsx → SoalUjian.jsx`) | Median (`p50`) | `p90` | `p95` | `p99` | Max |
|---|---:|---:|---:|---:|---:|
| `GET /Ujian/{uuid}/{noReg}` | `75,86 ms` | `631,35 ms` | `932,79 ms` | `1,42 dtk` | `7,62 dtk` |
| `GET /JadwalUjian/{uuid}` | `83,90 ms` | `677,36 ms` | `962,02 ms` | `1,43 dtk` | `6,19 dtk` |
| `GET /Ujian/Cbt/{uuid}` *(tabel 5 juta baris)* | `97,74 ms` | `798,11 ms` | `1,08 dtk` | `1,85 dtk` | `7,74 dtk` |
| `GET /TemplatePertanyaan/BankSoalV2/{uuid}` *(100 soal)* | `118,31 ms` | `757,51 ms` | `1,04 dtk` | `1,51 dtk` | `6,30 dtk` |
| `GET /TemplateJawaban/BankSoalV2/{uuid}` *(400 pilihan)* | `212,61 ms` | `1,02 dtk` | `1,32 dtk` | `1,93 dtk` | `7,59 dtk` |
| `PUT /Ujian/Start` *(atomik + `log_ujian`)* | `185,37 ms` | `1,26 dtk` | `1,67 dtk` | `2,59 dtk` | `5,96 dtk` |
| `PUT /Ujian/Done` *(atomik + `log_ujian`)* | `142,29 ms` | `1,25 dtk` | `1,76 dtk` | `2,99 dtk` | `8,31 dtk` |
| `PUT /Ujian/Cbt` *(atomik jawaban + `log_ujian`)* | `245,74 ms` | `1,69 dtk` | **`2,45 dtk`** *(>2s)* | `3,53 dtk` | `9,34 dtk` |

- **Audit Integritas SQL Langsung Pasca-`k6` (`unpak_cbt_k6_stress`):**
  - `ujian`: `done = 16.546`, `start = 424` *(iterasi terinterupsi saat graceful stop 5m00s)*, `active = 983.030` → total **`1.000.000`** tepat.
  - `ujian_cbt` terjawab (`jawaban_benar IS NOT NULL`): **`151.764`** baris.
  - `log_ujian` total **`185.280`** baris:
    - `log_start` = **`16.970`** == `done (16.546) + start (424)` → **100,00% cocok (0 log hilang)**
    - `log_update_cbt` = **`151.764`** == `answered_cbt_rows (151.764)` → **100,00% cocok (0 log hilang)**
    - `log_done` = **`16.546`** == `ujian done (16.546)` → **100,00% cocok (0 log hilang)**
- **Perintah Reproduksi Independen (`k6`):**
  ```bash
  python3 k6/seed_1m_ujian.py
  k6 run -e BASE_URL=http://127.0.0.1:8081 -e ANSWERS_PER_SECTION=3 -e THINK_TIME_SECS=1.0 k6/seb_frontend_chain_stress.js
  ```

> **Catatan Transparansi Pengujian:** Angka di atas diukur pada koneksi loopback satu mesin (tanpa latensi WAN/internet peserta, terminasi TLS/Nginx reverse proxy, atau rendering browser SEB asli), namun dijalankan di atas MariaDB dengan `innodb_buffer_pool_size` hanya 16 MB. Pengujian akhir di jaringan staging/produksi BPSI tetap diperlukan untuk memvalidasi batas bandwidth, Nginx/WAF, dan perangkat SEB nyata.

---

## 5. Rekomendasi Peningkatan Kapasitas Server & Konfigurasi (BPSI)

### 5.1 Spesifikasi Minimum Server Produksi (Target 500 – 1.500 Peserta/Sesi)

| Komponen | Rekomendasi Minimum (≤500 peserta/sesi) | Rekomendasi Ideal (1.000–2.000 peserta/sesi) | Catatan |
|---|---|---|---|
| **Aplikasi API (`unpak_cbt_api` Rust)** | 2 vCPU, 2 GB RAM (1 instance) | 4 vCPU, 4 GB RAM (atau 2 instance di belakang Load Balancer) | Binary Rust sangat ringan (~20–150 MB RAM); skalabilitas dibatasi oleh DB, bukan API. |
| **Database MariaDB / MySQL** | 4 vCPU, 8 GB RAM, SSD/NVMe | 8 vCPU, 16 GB RAM, NVMe terpisah dari web server | Isolasi server DB agar I/O disk tidak berebut dengan reverse proxy/aplikasi lain. |
| **Redis Counter (`counter`)** | 1 vCPU, 512 MB RAM (AOF aktif) | 2 vCPU, 1 GB RAM (AOF aktif) | Menyimpan counter kuota jadwal (`counter_<uuid>`). |
| **Reverse Proxy (Nginx / Cloudflare)** | TLS 1.3, HTTP/2, WebSocket upgrade `/JadwalUjianHub` | + Rate-limit terkalibrasi (jangan blokir burst `PUT /Ujian/Cbt` peserta) | Pastikan `proxy_read_timeout` ≥ `3600s` untuk koneksi SignalR WS dan `keepalive` aktif ke backend. |

### 5.2 Tuning Wajib Database MariaDB (BPSI / DBA)
1. **Terapkan Indeks Performa** (non-destruktif, aman dijalankan sebelum ujian):
   ```bash
   mysql -u <user> -p unpak_cbt_server < migrations/002_performance_indexes.sql
   ```
2. **Tingkatkan Konfigurasi `my.cnf` / `mariadb.conf.d`** (saat ini `innodb_buffer_pool_size` hanya 16 MB!):
   ```ini
   [mysqld]
   max_connections = 400
   thread_handling = pool-of-threads     # disarankan jika koneksi simultan > 100
   innodb_buffer_pool_size = 4G          # minimal 2G (50–70% RAM dedicated DB server)
   innodb_buffer_pool_instances = 4
   innodb_log_file_size = 512M
   innodb_flush_log_at_trx_commit = 1    # tetap ACID penuh (aman dengan NVMe + buffer pool besar)
   innodb_lock_wait_timeout = 30
   slow_query_log = 1
   long_query_time = 1
   ```
3. **Konfigurasi Environment Aplikasi Rust (`.env` / `docker-compose.yml`):**
   - `DB_MAX_CONNECTIONS=60` (atau `50` per instance jika menjalankan 2 instance API -> total 100 koneksi, jauh di bawah `max_connections=400`).
   - `DB_MIN_CONNECTIONS=10`
   - `DB_ACQUIRE_TIMEOUT_SECS=15`
   - Aktifkan monitoring otomatis ke **`GET /health/ready`** (interval 10 detik; beri alert jika status `503` atau `dbPoolIdle == 0` berkepanjangan).

---

## 6. SOP Uji Beban Pra-Pelaksanaan & Pembagian Peran Pihak Terkait

### 6.1 Perintah Uji Beban Ulang Sebelum Setiap Gelombang PMB
Tim BPSI dan Pengembang dapat menjalankan ulang simulasi tes massal secara otomatis terhadap database terisolasi kapan saja (minimal H-7 sebelum tes massal):
```bash
# Simulasi 500 peserta SEB konkuren, 40 soal, 15 jawaban/peserta, 100k data historis, 10 proktor WS
cargo run --release --example seb_load_test -- \
  --students 500 --questions 40 --answers 15 --history-rows 100000 --signalr 10 --pool-max 50

# Stress test puncak 1.000 peserta SEB konkuren
cargo run --release --example seb_load_test -- \
  --students 1000 --questions 40 --answers 10 --history-rows 100000 --signalr 10 --pool-max 50
```
**Kriteria Lulus Pra-Ujian (Go / No-Go Gate):**
- HTTP Error Rate = **`0,00%`**
- Integritas Jawaban di Database = **`100,00%`** (`lost = 0`, `mismatches = 0`)
- Latensi `PUT /Ujian/Cbt` p95 < **`500 ms`** pada target kapasitas sesi
- `GET /health/ready` tetap `200 OK` selama puncak beban

### 6.2 Pembagian Tindak Lanjut Pihak Terkait

| Pihak Terkait | Tanggung Jawab & Tindak Lanjut Konkret | Target Waktu |
|---|---|---|
| **BPSI** | Upgrade/alokasi kapasitas server produksi (Section 5.1), menerapkan `migrations/002_performance_indexes.sql`, menaikkan `innodb_buffer_pool_size` (16 MB → 2–4 GB) & `max_connections` (151 → 400), memastikan konfigurasi Nginx WebSocket/keepalive & monitoring `/health/ready`. | H-14 s.d. H-7 |
| **Pengembang Aplikasi SEB / CBT Kampus** | Deploy binary Rust `unpak_cbt_api` ter-hardening, eksekusi uji beban staging bersama BPSI, verifikasi mekanisme *auto-retry* & indikator simpan jawaban di frontend React/SEB (agar gangguan sinyal sesaat di perangkat peserta otomatis dicoba ulang tanpa membuat peserta panik), serta pendampingan *war-room* saat Hari-H. | H-10 s.d. Hari-H |
| **Panitia PMB** | Membagi peserta ke dalam sesi gelombang sesuai kapasitas teruji (mis. maks. 500–1.000 peserta/sesi), mewajibkan simulasi/trial SEB (memanfaatkan mode `EnableTrial`) bagi calon mahasiswa sebelum ujian resmi, dan menyiapkan SOP eskalasi cepat / reschedule apabila kendala berasal dari perangkat/koneksi peserta. | H-7 s.d. Hari-H |

---

## 7. Referensi Artefak Teknis
- `migrations/002_performance_indexes.sql` — Skrip penambahan 11 indeks non-destruktif MariaDB.
- `crates/api/examples/seb_load_test.rs` — Harness uji beban SEB massal + verifikasi integritas jawaban, Redis, dan SignalR.
- `k6/seed_1m_ujian.py` & `k6/seb_frontend_chain_stress.js` — Seeder 1 juta `ujian` + 5 juta `ujian_cbt` dan skrip stress test independen `k6` berdurasi 5 menit mengikuti chain frontend `Ujian.jsx → UjianDetail.jsx → SoalUjian.jsx`.
- `crates/api/src/lib.rs` — Endpoint readiness `GET /health/ready`.
- `crates/common/src/infrastructure/database.rs` & `config.rs` — Pengaturan batas pool `DB_MAX_CONNECTIONS` / `DB_MIN_CONNECTIONS` / `DB_ACQUIRE_TIMEOUT_SECS`.
- `crates/modules/ujian/src/application/commands.rs` & `crates/modules/ujian/src/infrastructure/mysql_repository.rs` — Perbaikan deadlock transaksi/gap-lock, bulk insert `ujian_cbt`, paralelisasi `tokio::join!`, dan transaksi atomik `UnitOfWork` untuk `ujian`/`ujian_cbt` + `log_ujian`.
