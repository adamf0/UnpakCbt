-- Consolidated MySQL / MariaDB Schema for UnpakCbt (Rust Migration)
-- Combines dump-unpak_cbt-202502051414-dev.sql with all tables/columns actively
-- queried by the 7 C# modules (Account, BankSoal, TemplatePertanyaan, TemplateJawaban,
-- JadwalUjian, Ujian, Laporan).
-- NOTE: Provided for local development, CI, and integration testing.
-- The Rust server does NOT execute auto-DDL against production databases.

SET NAMES utf8mb4;

CREATE TABLE IF NOT EXISTS `user` (
  `id` INT(11) NOT NULL AUTO_INCREMENT,
  `uuid` VARCHAR(36) NOT NULL,
  `username` VARCHAR(255) NOT NULL,
  `password` VARCHAR(255) NOT NULL,
  `level` VARCHAR(50) NOT NULL DEFAULT 'admin',
  `status` VARCHAR(50) NOT NULL DEFAULT 'active',
  `created_at` TIMESTAMP NULL DEFAULT CURRENT_TIMESTAMP,
  `updated_at` TIMESTAMP NULL DEFAULT NULL ON UPDATE CURRENT_TIMESTAMP,
  PRIMARY KEY (`id`),
  UNIQUE KEY `user_uuid_IDX` (`uuid`),
  UNIQUE KEY `user_username_IDX` (`username`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE IF NOT EXISTS `bank_soal` (
  `id` INT(11) NOT NULL AUTO_INCREMENT,
  `uuid` VARCHAR(36) DEFAULT NULL,
  `judul` TEXT NOT NULL,
  `rule` TEXT DEFAULT NULL COMMENT '[tgl, gel, part,...]',
  `status` VARCHAR(100) DEFAULT 'non-active',
  `disabled` TINYINT(1) DEFAULT 0,
  `created_at` TIMESTAMP NULL DEFAULT NULL,
  `updated_at` TIMESTAMP NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `bank_soal_uuid_IDX` (`uuid`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE IF NOT EXISTS `jadwal_ujian` (
  `id` INT(11) NOT NULL AUTO_INCREMENT,
  `uuid` VARCHAR(36) DEFAULT NULL,
  `deskripsi` TEXT DEFAULT NULL,
  `kuota` INT(11) DEFAULT NULL COMMENT '-1,0...n',
  `tanggal` VARCHAR(100) NOT NULL,
  `jam_mulai_ujian` VARCHAR(100) NOT NULL,
  `jam_akhir_ujian` VARCHAR(100) NOT NULL,
  `id_bank_soal` INT(11) DEFAULT NULL,
  `created_at` TIMESTAMP NULL DEFAULT NULL,
  `updated_at` TIMESTAMP NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `jadwal_ujian_uuid_IDX` (`uuid`),
  KEY `jadwal_ujian_id_bank_soal_IDX` (`id_bank_soal`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE IF NOT EXISTS `template_soal` (
  `id` INT(11) NOT NULL AUTO_INCREMENT,
  `uuid` VARCHAR(36) DEFAULT NULL,
  `id_bank_soal` INT(11) DEFAULT NULL,
  `tipe` VARCHAR(100) NOT NULL COMMENT 'TPA, Inggris, MTK',
  `pertanyaan_text` TEXT DEFAULT NULL,
  `pertanyaan_img` TEXT DEFAULT NULL,
  `jawaban_benar` INT(11) DEFAULT NULL,
  `bobot` INT(11) DEFAULT NULL,
  `created_at` TIMESTAMP NULL DEFAULT NULL,
  `updated_at` TIMESTAMP NULL DEFAULT NULL,
  `state` VARCHAR(100) DEFAULT NULL COMMENT 'init/null',
  PRIMARY KEY (`id`),
  KEY `template_soal_uuid_IDX` (`uuid`),
  KEY `template_soal_id_bank_soal_IDX` (`id_bank_soal`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE IF NOT EXISTS `template_pilihan` (
  `id` INT(11) NOT NULL AUTO_INCREMENT,
  `uuid` VARCHAR(36) DEFAULT NULL,
  `id_template_soal` INT(11) DEFAULT NULL,
  `jawaban_text` TEXT DEFAULT NULL,
  `jawaban_img` TEXT DEFAULT NULL,
  `created_at` TIMESTAMP NULL DEFAULT NULL,
  `updated_at` TIMESTAMP NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `template_pilihan_uuid_IDX` (`uuid`),
  KEY `template_pilihan_id_template_soal_IDX` (`id_template_soal`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE IF NOT EXISTS `ujian` (
  `id` INT(11) NOT NULL AUTO_INCREMENT,
  `uuid` VARCHAR(36) DEFAULT NULL,
  `no_reg` VARCHAR(100) NOT NULL,
  `id_jadwal_ujian` INT(11) NOT NULL,
  `created_at` TIMESTAMP NULL DEFAULT NULL,
  `updated_at` TIMESTAMP NULL DEFAULT NULL,
  `status` VARCHAR(100) DEFAULT 'active',
  `coba_ujian` INT(11) NOT NULL DEFAULT 0,
  `keputusan` VARCHAR(100) DEFAULT NULL,
  `tanggal_respon` VARCHAR(100) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `ujian_no_reg_IDX` (`no_reg`, `id_jadwal_ujian`) USING BTREE,
  KEY `ujian_uuid_IDX` (`uuid`),
  KEY `ujian_id_jadwal_ujian_IDX` (`id_jadwal_ujian`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE IF NOT EXISTS `ujian_cbt` (
  `id` INT(11) NOT NULL AUTO_INCREMENT,
  `uuid` VARCHAR(36) DEFAULT NULL,
  `id_ujian` INT(11) NOT NULL,
  `id_template_soal` INT(11) DEFAULT NULL,
  `jawaban_benar` INT(11) DEFAULT NULL,
  `trial` TINYINT(1) DEFAULT 0,
  `created_at` TIMESTAMP NULL DEFAULT NULL,
  `updated_at` TIMESTAMP NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `ujian_cbt_uuid_IDX` (`uuid`),
  KEY `ujian_cbt_id_ujian_IDX` (`id_ujian`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE IF NOT EXISTS `log_ujian` (
  `id` INT(11) NOT NULL AUTO_INCREMENT,
  `uuid` VARCHAR(36) NOT NULL,
  `noreg` VARCHAR(100) NOT NULL,
  `event` LONGTEXT NOT NULL,
  `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
  PRIMARY KEY (`id`),
  KEY `log_ujian_uuid_IDX` (`uuid`),
  KEY `log_ujian_noreg_IDX` (`noreg`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;
