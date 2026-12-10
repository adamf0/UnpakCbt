#!/usr/bin/env bash
set -euo pipefail

echo "=== UnpakCbt C# -> Rust Cutover Checklist ==="
echo "Keep /Users/adamf/Documents/UnpakCbt-master intact as rollback reference until traffic is verified."
echo ""

read -r -p "[1/4] Verify production DB schema matches migrations/001_schema.sql and press Enter to continue..."

echo "[2/4] Building release binary..."
cargo build --release --bin unpak_cbt_api

read -r -p "[3/4] Start the Rust container/binary on staging port (e.g., PORT=5050) and press Enter to run health check..."
TARGET_URL="${TARGET_URL:-http://127.0.0.1:8080}"
curl -fsS -H "User-Agent: UnpakCbt-Cutover/1.0" "${TARGET_URL}/health"
echo ""
echo "Health check PASSED at ${TARGET_URL}/health"

echo "[4/4] Switch reverse proxy upstream from C# container to Rust container."
echo "Rollback: point reverse proxy back to the previous C# container (zero DB schema changes were required)."
