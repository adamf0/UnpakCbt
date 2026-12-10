# Architectural Decision Records — UnpakCbt (C# -> Rust)

All decisions below were agreed upon with the user during `rust-anything` Whole-App Step 1 grilling.

## ADR-001: Modular Monolith Cargo Workspace (CQRS + Repository + DDD)
- **Status**: accepted (2026-11-24)
- **Context**: `UnpakCbt-master` is a .NET 8 Modular Monolith with 7 business modules (`Account`, `BankSoal`, `TemplatePertanyaan`, `TemplateJawaban`, `JadwalUjian`, `Ujian`, `Laporan`), shared `Common` kernel, and 4 cross-module `PublicApi` contracts. Cross-module pairs (`BankSoal` <-> `JadwalUjian`, `TemplatePertanyaan` <-> `TemplateJawaban`) call each other via `PublicApi` interfaces.
- **Decision**: Structure `/Users/adamf/Documents/project_rust/UnpakCbt` as a 13-crate Cargo workspace:
  - `crates/common` (`domain`, `application`, `infrastructure`, `presentation`)
  - 4 separate `*_public_api` crates (`bank_soal_public_api`, `template_pertanyaan_public_api`, `template_jawaban_public_api`, `jadwal_ujian_public_api`) so Cargo enforces cross-module boundaries at compile time and eliminates cycles
  - 7 modular crates under `crates/modules/*` (`account`, `bank_soal`, `template_pertanyaan`, `template_jawaban`, `jadwal_ujian`, `ujian`, `laporan`), each organized strictly into `domain/`, `application/{commands,queries}`, `infrastructure/`, and `presentation/`
  - `crates/api` composition root binary
- **Consequences**: Modules can never import each other's internals, only `*_public_api` traits/DTOs. All 4 `PublicApi` implementations depend only on `MySqlPool` (acyclic composition).

## ADR-002: Rust Web, Persistence, Caching, Real-time, and OpenAPI Stack
- **Status**: accepted (2026-11-24)
- **Context**: C# uses ASP.NET Core 8 Minimal APIs, EF Core + Dapper (MySQL), StackExchange.Redis, SignalR (`/JadwalUjianHub`), Swashbuckle/Swagger, FluentValidation, and MediatR.
- **Decision**:
  - HTTP / Middleware: `axum 0.8` + `tokio` + `tower-http` (CORS, gzip compression, static `/uploads`, tracing, panic catching)
  - Database: `sqlx 0.8` (MySQL/MariaDB async pool + explicit `sqlx::Transaction` for `UnitOfWork`)
  - Redis: `redis 0.27` (`ConnectionManager` + `tokio-comp`) for `CounterRepository` (`counter_<jadwal_uuid>`)
  - OpenAPI: `utoipa 5` + `utoipa-swagger-ui 9` mounted at `/swagger` with Bearer JWT scheme and `/api` server prefix when `Mode=prod`
  - Real-time: Custom SignalR JSON Protocol v1 wire-compatible implementation over Axum WebSocket + `POST /JadwalUjianHub/negotiate` so existing `@microsoft/signalr` React clients connect without any frontend modification
  - Logging: `tracing` + `tracing-subscriber`
- **Consequences**: Zero frontend changes required; single fast static-linked native binary with low memory footprint.

## ADR-003: Wire-Contract Preservation + Fixing C# Internal Runtime Bugs
- **Status**: accepted (2026-11-24)
- **Context**: Full C# audit uncovered critical bugs (broken paging SQL in 3 modules, inverted sort direction, broken image delete double-path, `.jpg`/`image/jpeg` rejection, `PUT /TemplatePertanyaan` image wipe, `CreateUjian` post-commit quota check without rollback, `RescheduleUjian` resetting Redis counter to 0, `DeleteUjian` wrong Redis key, `CancelUjian` NRE, `UpdateUjian` missing `return` & ignoring `Status`, `UpdateCbt` impossible time window `sekarang < mulai && sekarang > akhir`, `AllDoneUjian` overwriting `cancel` to `done`, background job rethrowing exceptions and crashing host, `SecurityHeadersMiddleware` clobbering CORS, WIB vs `DateTime.UtcNow` mismatch, unwired `GlobalExceptionHandler` and gzip).
- **Decision**: Fix ALL internal bugs above (including atomic transactions in `CreateUjian`/`RescheduleUjian`/`UpdateUjian`/`DeleteUjian`, consistent WIB `Asia/Jakarta` timezone configurable via `APP_TIMEZONE`/`TZ`, and resilient background worker), while preserving 100% of the HTTP wire contract:
  - Exact route paths, HTTP methods, camelCase JSON field names (including intentional wire typo `"kouta"` on `JadwalUjian`, fixing `GET /JadwalUjian/active` alias so `kouta` is no longer `null`)
  - Exact RFC 7231 `ProblemDetails` JSON format (`type`, `title`, `status`, `detail`, `errors`) and HTTP status mappings (`ErrorType::Problem -> 400`, `Validation -> 400`, `NotFound -> 404`, `Conflict -> 409`, `Failure -> 500`, `TokenValidator` claim errors -> `417`)
  - Exact JWT contract (`HS256`, `sub`, `jti = <uuidv4>-a1f8`, 5-hour expiry, `ClockSkew = 0`)
  - Exact legacy environment variable compatibility (`ConnectionStrings__Database` in both ADO.NET and URL format, `Issuer`, `Audience`, `Sub`, `Key_Signed`, `Mode`, `UrlReact`, `EnableTrial`, `IdBankSoalTrial`, `Redis__ConnectionString`)
- **Consequences**: Drop-in replacement for existing frontend and Docker deployment with significantly higher correctness and reliability.

## ADR-004: Account Passwords, Hard-Blocked Ujian Endpoints, and Dead Code Removal
- **Status**: accepted (2026-11-24)
- **Context**: C# Account stores plaintext passwords after `Sanitizer.Sanitize` (HTML-encoding special chars) and skips `status == 'active'` check on login. Three `Ujian` endpoints (`POST /Ujian`, `DELETE /Ujian/{id}/{noReg}`, `DELETE /Ujian/Cancel/{id}/{noReg}`) are hard-blocked returning `400 "Fitur diblock ..."`. MinIO, WeatherForecast, Xss.cs, and Class1.cs are dead code.
- **Decision**:
  1. `Account`: Enforce `status == "active"` during authentication; do NOT corrupt passwords with HTML-encoding on create/update; support Argon2id (`$argon2id$...`) verification alongside seamless plaintext & legacy sanitized-plaintext fallback for existing DB accounts (configurable via `ACCOUNT_HASH_PASSWORDS=false` default to remain compatible with external DB readers if any, or `true` for Argon2id hashing).
  2. Hard-blocked Ujian endpoints: Remain blocked by default (returning exact `400 "Fitur diblock ..."`), unlockable via `ENABLE_UJIAN_MUTATION=true` (also allows full automated E2E testing of the complete Ujian lifecycle!).
  3. Remove all dead code (`WeatherForecast`, `MinIO`, `Xss.cs`, `Class1.cs`, unused `IDateTimeProvider` stub).
- **Consequences**: Zero breaking changes for existing DB accounts and production safety locks, while closing security holes and enabling full test coverage.

## ADR-005: Database Schema & No Runtime Auto-DDL
- **Status**: accepted (2026-11-24)
- **Context**: `dump-unpak_cbt-202502051414-dev.sql` lacks tables `user` and `log_ujian`, and columns `bank_soal.{status,disabled}`, `ujian.{coba_ujian,keputusan,tanggal_respon}`, `ujian_cbt.trial` that the C# codebase queries.
- **Decision**: Ship complete consolidated `migrations/001_schema.sql` for dev/CI/test setup, and never execute destructive auto-DDL migrations at production startup.
- **Consequences**: Safe against production `unpak_seb` MariaDB/MySQL databases while giving reproducible local/CI tests.

## ADR-006: Verification & Quality Gates
- **Status**: accepted (2026-11-24)
- **Context**: `.NET` SDK is unavailable locally for live C# black-box recording, while `rustc 1.99.1`, `cargo`, MariaDB 10.4.28, and Redis are available locally.
- **Decision**: Enforce strict Rust quality gates (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, zero `unwrap`/`expect`/`panic!` in fallible paths) plus comprehensive unit tests, HTTP router integration tests, and full live E2E tests against MariaDB (`unpak_cbt_rust_test`) + Redis + SignalR WebSocket.
- **Consequences**: Every single module, SQL query, validation rule, auth flow, file upload, Redis counter, SignalR event, and background worker is empirically verified.
