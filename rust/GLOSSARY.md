# Domain & Code Glossary — UnpakCbt (C# -> Rust)

| C# Term / Symbol | Rust Crate / Module / Type | Notes |
|---|---|---|
| `UnpakCbt.Common.Domain.Entity` | `unpak_cbt_common::domain::entity::EntityEvents` | Composition-based domain events holder |
| `UnpakCbt.Common.Domain.Result` / `Result<T>` | `unpak_cbt_common::domain::result::DomainResult<T>` (`Result<T, Error>`) | Idiomatic Rust `Result` |
| `UnpakCbt.Common.Domain.Error` / `ErrorType` / `ValidationError` | `unpak_cbt_common::domain::error::{Error, ErrorType}` | `ErrorType` serializes as int `0..4`; `errors: Option<Vec<Error>>` for `ValidationError` |
| `UnpakCbt.Common.Application.Messaging` (`ICommand`, `IQuery`, `MediatR`) | `unpak_cbt_common::application::messaging::{Command, Query, CommandHandler, QueryHandler, Validate, execute_command, execute_query}` | Typed CQRS pipeline (logging -> validation -> handler) |
| `UnpakCbt.Common.Application.Pagingnation` (`PagedList`, `DynamicQueryBuilder`) | `unpak_cbt_common::application::pagination::{PagedList, SearchColumn, SortColumn, DynamicQueryBuilder, PagingRequest}` | Fixed SQL alias mapping & ASC/DESC direction |
| `IUnitOfWork` | `unpak_cbt_common::application::data::UnitOfWork` / `sqlx::Transaction<'_, MySql>` | Real atomic SQL transactions |
| `UnpakCbt.Common.Presentation.ApiResults` | `unpak_cbt_common::presentation::api_results::{ApiError, ProblemDetails}` | Exact RFC 7231 `ProblemDetails` JSON |
| `UnpakCbt.Common.Presentation.Security.TokenValidator` | `unpak_cbt_common::presentation::auth::{AdminAuth, JwtConfig, generate_jwt_token}` | `HS256`, `sub`, `jti = <uuidv4>-a1f8`, 401/417 responses |
| `UnpakCbt.Common.Presentation.Security.Sanitizer` | `unpak_cbt_common::presentation::sanitizer::sanitize` | HTML/script/SQL-keyword sanitizer |
| `UnpakCbt.Common.Presentation.Security.SecurityCheck` | `unpak_cbt_common::presentation::security_check::{not_contain_invalid_characters, is_valid_guid, is_valid_guid_v4}` | Null-safe Unicode control/homoglyph & UUID checks |
| `UnpakCbt.Common.Presentation.FileManager.FileProvider` | `unpak_cbt_common::presentation::file_manager::FileProvider` | Fixed `.jpg`/`image/jpeg`, 5 MB limit, clean delete & rollback |
| `JadwalUjianHub` (SignalR) | `unpak_cbt_common::presentation::signalr::{SignalRHub, UjianDetailPayload}` | SignalR JSON Protocol v1 over WebSocket + `/negotiate` |
| `Account` (`user` table) | `unpak_cbt_account` (`crates/modules/account`) | Login JWT + Account CRUD/Status/Paging |
| `BankSoal` (`bank_soal` table) | `unpak_cbt_bank_soal` + `unpak_cbt_bank_soal_public_api` | Question bank CRUD/Status/Paging |
| `TemplatePertanyaan` (`template_soal` table) | `unpak_cbt_template_pertanyaan` + `unpak_cbt_template_pertanyaan_public_api` | Question CRUD/Image/RemoveImage/BankSoal/BankSoalV2/Paging |
| `TemplateJawaban` (`template_pilihan` table) | `unpak_cbt_template_jawaban` + `unpak_cbt_template_jawaban_public_api` | Answer option CRUD/Image/BankSoal/BankSoalV2/Paging |
| `JadwalUjian` (`jadwal_ujian` table) | `unpak_cbt_jadwal_ujian` + `unpak_cbt_jadwal_ujian_public_api` | Schedule CRUD/Active/Paging + Redis `counter_<uuid>` |
| `Ujian` / `Cbt` / `Log` (`ujian`, `ujian_cbt`, `log_ujian`) | `unpak_cbt_ujian` (`crates/modules/ujian`) | Exam registration, start/done/trial, answer submission, reschedule, SignalR, 5s auto-done worker |
| `Laporan` (`ujian` JOIN `jadwal_ujian`) | `unpak_cbt_laporan` (`crates/modules/laporan`) | Pass/fail total & list reporting (`POST /Laporan/lulus`) |
| `UnpakCbt.Api` (`Program.cs`) | `unpak_cbt_api` (`crates/api`) | Composition root, middleware stack, Swagger UI, static `/uploads`, background worker |
