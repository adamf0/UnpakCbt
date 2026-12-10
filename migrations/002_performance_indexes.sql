-- Recommended Non-Destructive Performance Indexes for Mass SEB Exam Execution
-- Targets the exact hot-path WHERE/JOIN columns used during concurrent SEB exams
-- (PUT /Ujian/Cbt, GET /Ujian/Cbt/{uuid}, PUT /Ujian/Start, PUT /Ujian/Done,
--  AllDoneUjianBackgroundJob, GET /JadwalUjian/active).
-- Safe to run on MariaDB 10.4+ (uses IF NOT EXISTS).

CREATE INDEX IF NOT EXISTS `idx_bank_soal_uuid` ON `bank_soal` (`uuid`);
CREATE INDEX IF NOT EXISTS `idx_jadwal_ujian_uuid` ON `jadwal_ujian` (`uuid`);
CREATE INDEX IF NOT EXISTS `idx_jadwal_ujian_tanggal` ON `jadwal_ujian` (`tanggal`);
CREATE INDEX IF NOT EXISTS `idx_template_soal_uuid` ON `template_soal` (`uuid`);
CREATE INDEX IF NOT EXISTS `idx_template_pilihan_uuid` ON `template_pilihan` (`uuid`);
CREATE INDEX IF NOT EXISTS `idx_ujian_uuid` ON `ujian` (`uuid`);
CREATE INDEX IF NOT EXISTS `idx_ujian_status` ON `ujian` (`status`);
CREATE INDEX IF NOT EXISTS `idx_ujian_cbt_lookup` ON `ujian_cbt` (`id_ujian`, `id_template_soal`, `trial`);
CREATE INDEX IF NOT EXISTS `idx_log_ujian_noreg` ON `log_ujian` (`noreg`);
CREATE INDEX IF NOT EXISTS `idx_user_uuid` ON `user` (`uuid`);
CREATE INDEX IF NOT EXISTS `idx_user_username` ON `user` (`username`);
