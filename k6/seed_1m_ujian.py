#!/usr/bin/env python3
"""
Fast repeatable seeder for UnpakCbt k6 stress testing.

Creates isolated database `unpak_cbt_k6_stress` with:
  - 1 bank_soal (active)
  - 100 template_soal (TPA: 50, BI: 25, MTK: 25)
  - 400 template_pilihan (4 choices A/B/C/D per question)
  - 1 jadwal_ujian (active today 00:00..23:59 WIB, kuota = 1,000,000)
  - 1,000,000 ujian rows (unique no_reg, genuine random UUID v4)
  - 5,000,000 ujian_cbt rows (first 50,000 participants x 100 questions each)

Also writes:
  - k6/participants_50k.csv   (uuid,no_reg for the 50,000 active k6 participants)
  - k6/seed_metadata.json     (bankSoalUuid, jadwalUjianUuid, exact counts)
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import uuid
from datetime import datetime
from pathlib import Path
from zoneinfo import ZoneInfo

DB_NAME = os.environ.get("K6_DB_NAME", "unpak_cbt_k6_stress")
MYSQL_HOST = os.environ.get("MYSQL_HOST", "127.0.0.1")
MYSQL_PORT = os.environ.get("MYSQL_PORT", "3307")
MYSQL_USER = os.environ.get("MYSQL_USER", "root")
TOTAL_UJIAN = int(os.environ.get("TOTAL_UJIAN", "1000000"))
ACTIVE_CBT_UJIAN = int(os.environ.get("ACTIVE_CBT_UJIAN", "50000"))

REPO_ROOT = Path(__file__).resolve().parent.parent
K6_DIR = REPO_ROOT / "k6"


def find_mysql_bin() -> str:
    xampp_mysql = "/Applications/XAMPP/xamppfiles/bin/mysql"
    if os.path.isfile(xampp_mysql) and os.access(xampp_mysql, os.X_OK):
        return xampp_mysql
    found = shutil.which("mysql")
    if found:
        return found
    raise RuntimeError("mysql CLI not found")


def run_mysql(mysql_bin: str, sql: str, database: str | None = None) -> str:
    cmd = [
        mysql_bin,
        f"-h{MYSQL_HOST}",
        f"-P{MYSQL_PORT}",
        f"-u{MYSQL_USER}",
        "--local-infile=1",
    ]
    if database:
        cmd.append(database)
    res = subprocess.run(cmd, input=sql, text=True, capture_output=True)
    if res.returncode != 0:
        raise RuntimeError(f"MySQL command failed:\n{res.stderr}")
    return res.stdout


def main() -> None:
    t_start = time.time()
    mysql_bin = find_mysql_bin()
    K6_DIR.mkdir(parents=True, exist_ok=True)
    today_wib = datetime.now(ZoneInfo("Asia/Jakarta")).strftime("%Y-%m-%d")

    print(
        f"[1/6] Creating isolated database `{DB_NAME}` on {MYSQL_HOST}:{MYSQL_PORT} "
        f"(date={today_wib}, ujian={TOTAL_UJIAN:,}, active_cbt={ACTIVE_CBT_UJIAN:,} x 100 = {ACTIVE_CBT_UJIAN * 100:,})..."
    )

    # Create tables with PK only on ujian & ujian_cbt first so bulk LOAD DATA avoids random B-tree thrashing.
    init_sql = f"""
DROP DATABASE IF EXISTS `{DB_NAME}`;
CREATE DATABASE `{DB_NAME}` CHARACTER SET utf8mb4 COLLATE utf8mb4_general_ci;
USE `{DB_NAME}`;
SET NAMES utf8mb4;

CREATE TABLE `user` (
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

CREATE TABLE `bank_soal` (
  `id` INT(11) NOT NULL AUTO_INCREMENT,
  `uuid` VARCHAR(36) DEFAULT NULL,
  `judul` TEXT NOT NULL,
  `rule` TEXT DEFAULT NULL,
  `status` VARCHAR(100) DEFAULT 'non-active',
  `disabled` TINYINT(1) DEFAULT 0,
  `created_at` TIMESTAMP NULL DEFAULT NULL,
  `updated_at` TIMESTAMP NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `bank_soal_uuid_IDX` (`uuid`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `jadwal_ujian` (
  `id` INT(11) NOT NULL AUTO_INCREMENT,
  `uuid` VARCHAR(36) DEFAULT NULL,
  `deskripsi` TEXT DEFAULT NULL,
  `kuota` INT(11) DEFAULT NULL,
  `tanggal` VARCHAR(100) NOT NULL,
  `jam_mulai_ujian` VARCHAR(100) NOT NULL,
  `jam_akhir_ujian` VARCHAR(100) NOT NULL,
  `id_bank_soal` INT(11) DEFAULT NULL,
  `created_at` TIMESTAMP NULL DEFAULT NULL,
  `updated_at` TIMESTAMP NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `jadwal_ujian_uuid_IDX` (`uuid`),
  KEY `jadwal_ujian_id_bank_soal_IDX` (`id_bank_soal`),
  KEY `idx_jadwal_ujian_tanggal` (`tanggal`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `template_soal` (
  `id` INT(11) NOT NULL AUTO_INCREMENT,
  `uuid` VARCHAR(36) DEFAULT NULL,
  `id_bank_soal` INT(11) DEFAULT NULL,
  `tipe` VARCHAR(100) NOT NULL,
  `pertanyaan_text` TEXT DEFAULT NULL,
  `pertanyaan_img` TEXT DEFAULT NULL,
  `jawaban_benar` INT(11) DEFAULT NULL,
  `bobot` INT(11) DEFAULT NULL,
  `created_at` TIMESTAMP NULL DEFAULT NULL,
  `updated_at` TIMESTAMP NULL DEFAULT NULL,
  `state` VARCHAR(100) DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `template_soal_uuid_IDX` (`uuid`),
  KEY `template_soal_id_bank_soal_IDX` (`id_bank_soal`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `template_pilihan` (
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

CREATE TABLE `ujian` (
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
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `ujian_cbt` (
  `id` INT(11) NOT NULL AUTO_INCREMENT,
  `uuid` VARCHAR(36) DEFAULT NULL,
  `id_ujian` INT(11) NOT NULL,
  `id_template_soal` INT(11) DEFAULT NULL,
  `jawaban_benar` INT(11) DEFAULT NULL,
  `trial` TINYINT(1) DEFAULT 0,
  `created_at` TIMESTAMP NULL DEFAULT NULL,
  `updated_at` TIMESTAMP NULL DEFAULT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `log_ujian` (
  `id` INT(11) NOT NULL AUTO_INCREMENT,
  `uuid` VARCHAR(36) NOT NULL,
  `noreg` VARCHAR(100) NOT NULL,
  `event` LONGTEXT NOT NULL,
  `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
  PRIMARY KEY (`id`),
  KEY `log_ujian_uuid_IDX` (`uuid`),
  KEY `log_ujian_noreg_IDX` (`noreg`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;
"""
    run_mysql(mysql_bin, init_sql)

    print("[2/6] Seeding 1 bank_soal, 100 template_soal (TPA:50, BI:25, MTK:25), 400 template_pilihan (A-D), 1 jadwal_ujian...")
    bank_soal_uuid = str(uuid.uuid4())
    jadwal_ujian_uuid = str(uuid.uuid4())

    question_specs: list[tuple[int, str, str]] = []
    # Exact counts requested: TPA=50, Bahasa Inggris (BI)=25, MTK=25
    qid = 1
    for i in range(1, 51):
        question_specs.append((qid, "TPA", f"Soal TPA #{i}: Pilih pola logika yang paling tepat."))
        qid += 1
    for i in range(1, 26):
        question_specs.append((qid, "BI", f"English Question #{i}: Choose the grammatically correct sentence."))
        qid += 1
    for i in range(1, 26):
        question_specs.append((qid, "MTK", f"Soal Matematika #{i}: Hitung nilai x dari persamaan {i}x + {i * 2} = {i * 5}."))
        qid += 1

    ref_lines = [
        "SET autocommit=0;",
        f"INSERT INTO bank_soal (id, uuid, judul, rule, status, disabled) VALUES (1, '{bank_soal_uuid}', 'Bank Soal PMB Stress Test 2026/2027 (100 Soal)', '[2026,1,1]', 'active', 0);",
        f"INSERT INTO jadwal_ujian (id, uuid, deskripsi, kuota, tanggal, jam_mulai_ujian, jam_akhir_ujian, id_bank_soal) VALUES (1, '{jadwal_ujian_uuid}', 'Jadwal Ujian Stress Test k6 PMB 2026/2027', {TOTAL_UJIAN}, '{today_wib}', '00:00', '23:59', 1);",
    ]

    choice_id = 1
    for q_id, tipe, text in question_specs:
        q_uuid = str(uuid.uuid4())
        correct_choice_id = choice_id
        escaped_text = text.replace("'", "''")
        ref_lines.append(
            f"INSERT INTO template_soal (id, uuid, id_bank_soal, tipe, pertanyaan_text, jawaban_benar, bobot, state) "
            f"VALUES ({q_id}, '{q_uuid}', 1, '{tipe}', '{escaped_text}', {correct_choice_id}, 1, NULL);"
        )
        for label in ("A", "B", "C", "D"):
            c_uuid = str(uuid.uuid4())
            ref_lines.append(
                f"INSERT INTO template_pilihan (id, uuid, id_template_soal, jawaban_text) "
                f"VALUES ({choice_id}, '{c_uuid}', {q_id}, 'Pilihan {label} untuk soal {tipe} #{q_id}');"
            )
            choice_id += 1
    ref_lines.append("COMMIT;")
    run_mysql(mysql_bin, "\n".join(ref_lines), DB_NAME)

    with tempfile.TemporaryDirectory(prefix="unpak_cbt_k6_seed_") as tmpdir:
        tmp = Path(tmpdir)
        ujian_tsv = tmp / "ujian.tsv"
        cbt_tsv = tmp / "ujian_cbt.tsv"
        participants_csv = K6_DIR / "participants_50k.csv"

        print(f"[3/6] Generating {TOTAL_UJIAN:,} ujian rows + {ACTIVE_CBT_UJIAN * 100:,} ujian_cbt rows...")
        t_gen = time.time()
        # Use genuine random UUID v4 for all 1,000,000 ujian rows so ujian.uuid index lookups are realistic.
        with open(ujian_tsv, "w", buffering=1024 * 1024) as f_u, open(
            participants_csv, "w", buffering=1024 * 1024
        ) as f_p:
            f_p.write("uuid,no_reg\n")
            chunk_u: list[str] = []
            chunk_p: list[str] = []
            u4 = uuid.uuid4
            for i in range(1, TOTAL_UJIAN + 1):
                u_uuid = str(u4())
                no_reg = f"MABA2026{i:07d}"
                chunk_u.append(f"{i}\t{u_uuid}\t{no_reg}\t1\tactive\t0\n")
                if i <= ACTIVE_CBT_UJIAN:
                    chunk_p.append(f"{u_uuid},{no_reg}\n")
                if len(chunk_u) >= 50_000:
                    f_u.writelines(chunk_u)
                    chunk_u.clear()
                    if chunk_p:
                        f_p.writelines(chunk_p)
                        chunk_p.clear()
            if chunk_u:
                f_u.writelines(chunk_u)
            if chunk_p:
                f_p.writelines(chunk_p)

        # Generate 5,000,000 ujian_cbt rows (50,000 participants x 100 questions) with valid RFC 4122 UUID v4.
        with open(cbt_tsv, "w", buffering=4 * 1024 * 1024) as f_c:
            row_id = 1
            chunk_c: list[str] = []
            for uid in range(1, ACTIVE_CBT_UJIAN + 1):
                for sid in range(1, 101):
                    c_uuid = f"{uid:08x}-{sid:04x}-4a1b-8c2d-{row_id:012x}"
                    chunk_c.append(f"{row_id}\t{c_uuid}\t{uid}\t{sid}\t\\N\t0\n")
                    row_id += 1
                if len(chunk_c) >= 100_000:
                    f_c.writelines(chunk_c)
                    chunk_c.clear()
            if chunk_c:
                f_c.writelines(chunk_c)
        print(f"    TSV generation finished in {time.time() - t_gen:.2f}s")

        print("[4/6] Bulk loading ujian (1,000,000) & ujian_cbt (5,000,000) via LOAD DATA LOCAL INFILE...")
        t_load = time.time()
        load_sql = f"""
SET autocommit=0;
SET unique_checks=0;
SET foreign_key_checks=0;

LOAD DATA LOCAL INFILE '{ujian_tsv}'
INTO TABLE `ujian`
FIELDS TERMINATED BY '\\t'
LINES TERMINATED BY '\\n'
(`id`, `uuid`, `no_reg`, `id_jadwal_ujian`, `status`, `coba_ujian`);
COMMIT;

LOAD DATA LOCAL INFILE '{cbt_tsv}'
INTO TABLE `ujian_cbt`
FIELDS TERMINATED BY '\\t'
LINES TERMINATED BY '\\n'
(`id`, `uuid`, `id_ujian`, `id_template_soal`, `jawaban_benar`, `trial`);
COMMIT;

SET unique_checks=1;
SET foreign_key_checks=1;
SET autocommit=1;
"""
        run_mysql(mysql_bin, load_sql, DB_NAME)
        print(f"    LOAD DATA finished in {time.time() - t_load:.2f}s")

    print("[5/6] Building all production + 002_performance_indexes.sql secondary indexes & analyzing tables...")
    t_idx = time.time()
    index_sql = """
ALTER TABLE `ujian`
  ADD UNIQUE KEY `ujian_no_reg_IDX` (`no_reg`, `id_jadwal_ujian`) USING BTREE,
  ADD KEY `ujian_uuid_IDX` (`uuid`),
  ADD KEY `ujian_id_jadwal_ujian_IDX` (`id_jadwal_ujian`),
  ADD KEY `idx_ujian_status` (`status`);

ALTER TABLE `ujian_cbt`
  ADD KEY `ujian_cbt_uuid_IDX` (`uuid`),
  ADD KEY `ujian_cbt_id_ujian_IDX` (`id_ujian`),
  ADD KEY `idx_ujian_cbt_lookup` (`id_ujian`, `id_template_soal`, `trial`);

ANALYZE TABLE `bank_soal`, `jadwal_ujian`, `template_soal`, `template_pilihan`, `ujian`, `ujian_cbt`, `log_ujian`;
"""
    run_mysql(mysql_bin, index_sql, DB_NAME)
    print(f"    Indexes built in {time.time() - t_idx:.2f}s")

    print("[6/6] Verifying exact seeded row counts & table sizes...")
    verify_sql = """
SELECT 'bank_soal' AS tbl, COUNT(*) AS rows_cnt FROM bank_soal
UNION ALL SELECT 'template_soal_total', COUNT(*) FROM template_soal
UNION ALL SELECT 'template_soal_TPA', COUNT(*) FROM template_soal WHERE tipe = 'TPA'
UNION ALL SELECT 'template_soal_BI', COUNT(*) FROM template_soal WHERE tipe = 'BI'
UNION ALL SELECT 'template_soal_MTK', COUNT(*) FROM template_soal WHERE tipe = 'MTK'
UNION ALL SELECT 'template_pilihan', COUNT(*) FROM template_pilihan
UNION ALL SELECT 'jadwal_ujian', COUNT(*) FROM jadwal_ujian
UNION ALL SELECT 'ujian', COUNT(*) FROM ujian
UNION ALL SELECT 'ujian_cbt', COUNT(*) FROM ujian_cbt;

SELECT table_name, table_rows,
       ROUND(data_length/1024/1024, 1) AS data_mb,
       ROUND(index_length/1024/1024, 1) AS index_mb,
       ROUND((data_length+index_length)/1024/1024, 1) AS total_mb
FROM information_schema.tables
WHERE table_schema = DATABASE()
ORDER BY (data_length+index_length) DESC;
"""
    verify_out = run_mysql(mysql_bin, verify_sql, DB_NAME)
    print(verify_out)

    meta = {
        "database": DB_NAME,
        "mysqlHost": MYSQL_HOST,
        "mysqlPort": int(MYSQL_PORT),
        "tanggal": today_wib,
        "bankSoalUuid": bank_soal_uuid,
        "jadwalUjianUuid": jadwal_ujian_uuid,
        "totalUjian": TOTAL_UJIAN,
        "activeCbtUjian": ACTIVE_CBT_UJIAN,
        "totalUjianCbt": ACTIVE_CBT_UJIAN * 100,
        "questions": {"TPA": 50, "BI": 25, "MTK": 25, "total": 100},
        "choicesPerQuestion": 4,
    }
    meta_path = K6_DIR / "seed_metadata.json"
    meta_path.write_text(json.dumps(meta, indent=2) + "\n")
    print(f"Metadata written to {meta_path}")
    print(f"Total seeding elapsed: {time.time() - t_start:.2f}s")


if __name__ == "__main__":
    main()
