# Migration Map — UnpakCbt (C# -> Rust)

**Goal**: Migrate `/Users/adamf/Documents/UnpakCbt-master` (.NET 8 Modular Monolith, 7 modules) to a zero-flaw pure Rust Cargo workspace at `/Users/adamf/Documents/project_rust/UnpakCbt` using CQRS + Repository + DDD Modular Architecture.

**ADR Index**: See [DECISIONS.md](DECISIONS.md) (ADR-001 through ADR-006) and [GLOSSARY.md](GLOSSARY.md).

## Waves & Unit Status

| Wave | Crate / Unit | Dependencies | State | Verification |
|---:|---|---|---|---|
| 0 | Workspace, `migrations/001_schema.sql`, `rust/{DECISIONS,GLOSSARY,MAP}.md` | none | done | Verified |
| 1 | `crates/common` (Domain, CQRS, Pagination, MySQL/Redis, Auth, Sanitizer, FileProvider, SignalR v1) | external | done | 17 unit tests + clippy `-D warnings` |
| 1 | `crates/*_public_api` (4 cross-module contract crates) | `common` | done | Acyclic compile-time isolation verified |
| 2 | `crates/modules/account` | `common` | done | 2 unit tests + live MariaDB E2E |
| 2 | `crates/modules/laporan` | `common` | done | Live MariaDB E2E (total & list) |
| 3 | `crates/modules/bank_soal` | `common`, `bank_soal_public_api`, `jadwal_ujian_public_api` | done | Live MariaDB E2E + PublicApi abort check |
| 3 | `crates/modules/template_pertanyaan` | `common`, `template_pertanyaan_public_api`, `bank_soal_public_api`, `template_jawaban_public_api` | done | Live MariaDB + multipart `.jpg` + RemoveImage E2E |
| 3 | `crates/modules/template_jawaban` | `common`, `template_jawaban_public_api`, `template_pertanyaan_public_api` | done | Live MariaDB + `.jpg`/`.png` upload/replace/delete E2E |
| 4 | `crates/modules/jadwal_ujian` | `common`, `jadwal_ujian_public_api`, `bank_soal_public_api` | done | Live MariaDB + Redis counters + Active + Paging E2E |
| 4 | `crates/modules/ujian` (+ Background Job + SignalR) | `common`, `jadwal_ujian_public_api`, `template_pertanyaan_public_api`, `template_jawaban_public_api` | done | Live MariaDB + Redis + SignalR v1 WS + Background Worker E2E |
| 5 | `crates/api` (Host, Middleware, Swagger UI, `/uploads`, Dockerfile, `docker-compose.yml`, `rust/cutover.sh`) | all modules | done | Release build + full E2E suite |
| 6 | Full Quality Gate (`cargo fmt --check`, `clippy -D warnings`, unit + live MariaDB/Redis/SignalR E2E, release binary) | all crates | done | All checks passed |

## Out of Scope (Dead Code Dropped per ADR-004)
- `WeatherForecastController` / `WeatherForecast`
- Unused `MinIO` (`FileManagerProvider`, `IMinioClient`)
- Unused broken `Xss.cs`
- Empty `Class1.cs` placeholders
