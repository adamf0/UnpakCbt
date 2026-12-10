import http from "k6/http";
import { check, group, sleep } from "k6";
import { SharedArray } from "k6/data";
import { Counter, Rate, Trend } from "k6/metrics";
import exec from "k6/execution";

// ============================================================================
// UnpakCbt Real Frontend Chain Stress Test (k6)
// Mirrors exact API call chain from:
//   1. src/pages/user/Ujian.jsx
//   2. src/pages/user/UjianDetail.jsx
//   3. src/pages/user/SoalUjian.jsx (TPA -> BI -> MTK -> PUT /Ujian/Cbt)
//   4. src/pages/user/UjianDetail.jsx (verify answeredCount -> PUT /Ujian/Done)
// ============================================================================

const BASE_URL = __ENV.BASE_URL || "http://127.0.0.1:8081";
const ANSWERS_PER_SECTION = parseInt(__ENV.ANSWERS_PER_SECTION || "2", 10);
const THINK_TIME_SECS = parseFloat(__ENV.THINK_TIME_SECS || "0.2");

const participants = new SharedArray("participants_50k", function () {
  const raw = open("./participants_50k.csv");
  const lines = raw.split("\n");
  const list = [];
  for (let i = 1; i < lines.length; i++) {
    const line = lines[i].trim();
    if (!line) continue;
    const comma = line.indexOf(",");
    if (comma > 0) {
      list.push({
        uuid: line.slice(0, comma),
        noReg: line.slice(comma + 1),
      });
    }
  }
  return list;
});

// Per-endpoint latency trends
const tGetUjian = new Trend("ep_get_ujian", true);
const tGetJadwal = new Trend("ep_get_jadwal", true);
const tPutStart = new Trend("ep_put_start", true);
const tGetPertanyaanV2 = new Trend("ep_get_pertanyaan_v2", true);
const tGetJawabanV2 = new Trend("ep_get_jawaban_v2", true);
const tGetCbt = new Trend("ep_get_cbt", true);
const tPutCbt = new Trend("ep_put_cbt", true);
const tPutDone = new Trend("ep_put_done", true);

// Business / integrity counters
const cFullChainDone = new Counter("exams_completed_full_chain");
const cAnswersSubmitted = new Counter("answers_submitted_ok");
const cAlreadyDoneRevisits = new Counter("already_done_revisits");
const cChainErrors = new Counter("chain_aborted_errors");
const rChainSuccess = new Rate("chain_success_rate");

export const options = {
  // 5-minute aggressive stress profile: 200 -> 500 -> 1,000 -> 2,000 VUs
  stages: [
    { duration: "30s", target: 200 },
    { duration: "1m", target: 500 },
    { duration: "1m15s", target: 1000 },
    { duration: "1m45s", target: 2000 },
    { duration: "30s", target: 0 },
  ],
  summaryTrendStats: ["avg", "min", "med", "p(90)", "p(95)", "p(99)", "max"],
  thresholds: {
    http_req_failed: ["rate<0.01"],
    chain_success_rate: ["rate>0.99"],
    ep_put_cbt: ["p(95)<2000"],
  },
  // Reuse HTTP keep-alive connections across requests within each VU (matches real SEB browser)
  noConnectionReuse: false,
  batch: 6,
};

const COMMON_HEADERS = {
  "User-Agent":
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) SEB/3.7.0 UnpakK6Stress/1.0",
  Origin: "http://localhost:5175",
  Accept: "application/json",
};

const JSON_HEADERS = Object.assign({}, COMMON_HEADERS, {
  "Content-Type": "application/json",
});

function safeJson(res) {
  try {
    return res.json();
  } catch (_) {
    return null;
  }
}

export default function () {
  const iter = exec.scenario.iterationInTest;
  const p = participants[iter % participants.length];

  let uuidJadwalUjian = null;
  let uuidBankSoal = null;
  let chainOk = true;

  // ===========================================================================
  // 1. Page: src/pages/user/Ujian.jsx (`/maba/{uuid}/{noReg}`)
  // ===========================================================================
  let alreadyDone = false;
  group("1_Ujian.jsx", function () {
    const rUjian = http.get(`${BASE_URL}/Ujian/${p.uuid}/${p.noReg}`, {
      headers: COMMON_HEADERS,
      tags: { page: "Ujian.jsx", endpoint: "GET /Ujian/{uuid}/{noReg}" },
      timeout: "30s",
    });
    tGetUjian.add(rUjian.timings.duration);
    const ujian = safeJson(rUjian);
    const ok1 = check(rUjian, {
      "Ujian.jsx GET /Ujian 200": (r) => r.status === 200,
      "Ujian.jsx payload valid": () =>
        ujian !== null &&
        ujian.uuid === p.uuid &&
        ujian.noReg === p.noReg &&
        Boolean(ujian.uuidJadwalUjian),
    });
    if (!ok1) {
      chainOk = false;
      return;
    }

    uuidJadwalUjian = ujian.uuidJadwalUjian;

    const rJadwal = http.get(`${BASE_URL}/JadwalUjian/${uuidJadwalUjian}`, {
      headers: COMMON_HEADERS,
      tags: { page: "Ujian.jsx", endpoint: "GET /JadwalUjian/{uuid}" },
      timeout: "30s",
    });
    tGetJadwal.add(rJadwal.timings.duration);
    const jadwal = safeJson(rJadwal);
    const ok2 = check(rJadwal, {
      "Ujian.jsx GET /JadwalUjian 200": (r) => r.status === 200,
      "Ujian.jsx has uuidBankSoal": () =>
        jadwal !== null && Boolean(jadwal.uuidBankSoal),
    });
    if (!ok2) {
      chainOk = false;
      return;
    }
    uuidBankSoal = jadwal.uuidBankSoal;

    if (ujian.status === "done") {
      alreadyDone = true;
      cAlreadyDoneRevisits.add(1);
      return;
    }

    if (ujian.status === "active") {
      const rStart = http.put(
        `${BASE_URL}/Ujian/Start`,
        JSON.stringify({ id: p.uuid, noReg: p.noReg }),
        {
          headers: JSON_HEADERS,
          tags: { page: "Ujian.jsx", endpoint: "PUT /Ujian/Start" },
          timeout: "30s",
        },
      );
      tPutStart.add(rStart.timings.duration);
      const okStart = check(rStart, {
        "Ujian.jsx PUT /Ujian/Start 200": (r) => r.status === 200,
      });
      if (!okStart) {
        chainOk = false;
      }
    }
  });

  if (!chainOk) {
    cChainErrors.add(1);
    rChainSuccess.add(false);
    return;
  }
  if (alreadyDone) {
    rChainSuccess.add(true);
    if (THINK_TIME_SECS > 0) sleep(THINK_TIME_SECS);
    return;
  }

  if (THINK_TIME_SECS > 0) sleep(THINK_TIME_SECS);

  // ===========================================================================
  // 2. Page: src/pages/user/UjianDetail.jsx (`/maba/ujian/{uuid}`)
  // ===========================================================================
  group("2_UjianDetail.jsx", function () {
    const rStatus = http.get(`${BASE_URL}/Ujian/${p.uuid}/${p.noReg}`, {
      headers: COMMON_HEADERS,
      tags: { page: "UjianDetail.jsx", endpoint: "GET /Ujian/{uuid}/{noReg}" },
      timeout: "30s",
    });
    tGetUjian.add(rStatus.timings.duration);
    const statusBody = safeJson(rStatus);
    const okStatus = check(rStatus, {
      "UjianDetail GET /Ujian 200 & status=start": (r) =>
        r.status === 200 && statusBody !== null && statusBody.status === "start",
    });
    if (!okStatus) {
      chainOk = false;
      return;
    }

    const rJadwal = http.get(`${BASE_URL}/JadwalUjian/${uuidJadwalUjian}`, {
      headers: COMMON_HEADERS,
      tags: { page: "UjianDetail.jsx", endpoint: "GET /JadwalUjian/{uuid}" },
      timeout: "30s",
    });
    tGetJadwal.add(rJadwal.timings.duration);
    if (!check(rJadwal, { "UjianDetail GET /JadwalUjian 200": (r) => r.status === 200 })) {
      chainOk = false;
      return;
    }

    const rSoal = http.get(
      `${BASE_URL}/TemplatePertanyaan/BankSoalV2/${uuidBankSoal}`,
      {
        headers: COMMON_HEADERS,
        tags: {
          page: "UjianDetail.jsx",
          endpoint: "GET /TemplatePertanyaan/BankSoalV2",
        },
        timeout: "30s",
      },
    );
    tGetPertanyaanV2.add(rSoal.timings.duration);
    const soalList = safeJson(rSoal);
    const okSoal = check(rSoal, {
      "UjianDetail GET /TemplatePertanyaan/BankSoalV2 200": (r) =>
        r.status === 200,
      "UjianDetail 100 soal (TPA:50, BI:25, MTK:25)": () => {
        if (!Array.isArray(soalList) || soalList.length !== 100) return false;
        let tpa = 0;
        let bi = 0;
        let mtk = 0;
        for (let i = 0; i < soalList.length; i++) {
          const t = soalList[i].tipe;
          if (t === "TPA") tpa++;
          else if (t === "BI") bi++;
          else if (t === "MTK") mtk++;
        }
        return tpa === 50 && bi === 25 && mtk === 25;
      },
    });
    if (!okSoal) {
      chainOk = false;
      return;
    }

    const rCbt = http.get(`${BASE_URL}/Ujian/Cbt/${p.uuid}`, {
      headers: COMMON_HEADERS,
      tags: { page: "UjianDetail.jsx", endpoint: "GET /Ujian/Cbt/{uuid}" },
      timeout: "30s",
    });
    tGetCbt.add(rCbt.timings.duration);
    const cbtList = safeJson(rCbt);
    const okCbt = check(rCbt, {
      "UjianDetail GET /Ujian/Cbt 200 & 100 rows": (r) =>
        r.status === 200 && Array.isArray(cbtList) && cbtList.length === 100,
    });
    if (!okCbt) {
      chainOk = false;
    }
  });

  if (!chainOk) {
    cChainErrors.add(1);
    rChainSuccess.add(false);
    return;
  }

  // ===========================================================================
  // 3. Page: src/pages/user/SoalUjian.jsx (`/maba/ujian/{uuid}/tipe/{tipe}`)
  //    Executes all 3 categories: TPA, BI (Bahasa Inggris), MTK
  // ===========================================================================
  const expectedSubmittedByTipe = { TPA: 0, BI: 0, MTK: 0 };
  const categories = ["TPA", "BI", "MTK"];

  for (let cIdx = 0; cIdx < categories.length; cIdx++) {
    const tipe = categories[cIdx];
    if (THINK_TIME_SECS > 0) sleep(THINK_TIME_SECS);

    group(`3_SoalUjian.jsx_${tipe}`, function () {
      const rStatus = http.get(`${BASE_URL}/Ujian/${p.uuid}/${p.noReg}`, {
        headers: COMMON_HEADERS,
        tags: { page: "SoalUjian.jsx", endpoint: "GET /Ujian/{uuid}/{noReg}" },
        timeout: "30s",
      });
      tGetUjian.add(rStatus.timings.duration);
      if (!check(rStatus, { "SoalUjian GET /Ujian 200": (r) => r.status === 200 })) {
        chainOk = false;
        return;
      }

      const rJadwal = http.get(`${BASE_URL}/JadwalUjian/${uuidJadwalUjian}`, {
        headers: COMMON_HEADERS,
        tags: { page: "SoalUjian.jsx", endpoint: "GET /JadwalUjian/{uuid}" },
        timeout: "30s",
      });
      tGetJadwal.add(rJadwal.timings.duration);
      if (!check(rJadwal, { "SoalUjian GET /JadwalUjian 200": (r) => r.status === 200 })) {
        chainOk = false;
        return;
      }

      const rSoal = http.get(
        `${BASE_URL}/TemplatePertanyaan/BankSoalV2/${uuidBankSoal}`,
        {
          headers: COMMON_HEADERS,
          tags: {
            page: "SoalUjian.jsx",
            endpoint: "GET /TemplatePertanyaan/BankSoalV2",
          },
          timeout: "30s",
        },
      );
      tGetPertanyaanV2.add(rSoal.timings.duration);
      const soalAll = safeJson(rSoal);
      if (
        !check(rSoal, {
          "SoalUjian GET /TemplatePertanyaan/BankSoalV2 200": (r) =>
            r.status === 200 && Array.isArray(soalAll),
        })
      ) {
        chainOk = false;
        return;
      }

      const rJawaban = http.get(
        `${BASE_URL}/TemplateJawaban/BankSoalV2/${uuidBankSoal}`,
        {
          headers: COMMON_HEADERS,
          tags: {
            page: "SoalUjian.jsx",
            endpoint: "GET /TemplateJawaban/BankSoalV2",
          },
          timeout: "30s",
        },
      );
      tGetJawabanV2.add(rJawaban.timings.duration);
      const jawabanAll = safeJson(rJawaban);
      if (
        !check(rJawaban, {
          "SoalUjian GET /TemplateJawaban/BankSoalV2 200 & 400 choices": (r) =>
            r.status === 200 &&
            Array.isArray(jawabanAll) &&
            jawabanAll.length === 400,
        })
      ) {
        chainOk = false;
        return;
      }

      const rCbt = http.get(`${BASE_URL}/Ujian/Cbt/${p.uuid}`, {
        headers: COMMON_HEADERS,
        tags: { page: "SoalUjian.jsx", endpoint: "GET /Ujian/Cbt/{uuid}" },
        timeout: "30s",
      });
      tGetCbt.add(rCbt.timings.duration);
      if (!check(rCbt, { "SoalUjian GET /Ujian/Cbt 200": (r) => r.status === 200 })) {
        chainOk = false;
        return;
      }

      // Exact frontend filter & sort from SoalUjian.jsx lines 84-86
      const filtered = soalAll
        .filter((item) => item.tipe === tipe)
        .sort((a, b) => a.uuid.localeCompare(b.uuid));

      // Group choices by question UUID once
      const choicesBySoal = {};
      for (let j = 0; j < jawabanAll.length; j++) {
        const jwb = jawabanAll[j];
        if (!choicesBySoal[jwb.uuidTemplateSoal]) {
          choicesBySoal[jwb.uuidTemplateSoal] = [];
        }
        choicesBySoal[jwb.uuidTemplateSoal].push(jwb);
      }

      // Submit answers via PUT /Ujian/Cbt (exact SoalUjian.jsx kirimJawaban payload)
      const count = Math.min(ANSWERS_PER_SECTION, filtered.length);
      for (let qIdx = 0; qIdx < count; qIdx++) {
        const soal = filtered[qIdx];
        const choices = choicesBySoal[soal.uuid] || [];
        if (choices.length !== 4) {
          chainOk = false;
          return;
        }
        const chosen = choices[(iter + qIdx) % 4];
        const rPut = http.put(
          `${BASE_URL}/Ujian/Cbt`,
          JSON.stringify({
            uuidUjian: p.uuid,
            noReg: p.noReg,
            uuidTemplateSoal: soal.uuid,
            uuidJawabanBenar: chosen.uuid,
          }),
          {
            headers: JSON_HEADERS,
            tags: { page: "SoalUjian.jsx", endpoint: "PUT /Ujian/Cbt" },
            timeout: "30s",
          },
        );
        tPutCbt.add(rPut.timings.duration);
        const okPut = check(rPut, {
          "SoalUjian PUT /Ujian/Cbt 200": (r) => r.status === 200,
        });
        if (!okPut) {
          chainOk = false;
          return;
        }
        expectedSubmittedByTipe[tipe]++;
        cAnswersSubmitted.add(1);
      }
    });

    if (!chainOk) {
      cChainErrors.add(1);
      rChainSuccess.add(false);
      return;
    }
  }

  if (THINK_TIME_SECS > 0) sleep(THINK_TIME_SECS);

  // ===========================================================================
  // 4. Return to UjianDetail.jsx -> Verify answeredCount -> PUT /Ujian/Done
  // ===========================================================================
  group("4_UjianDetail_Finish.jsx", function () {
    const rCbtFinal = http.get(`${BASE_URL}/Ujian/Cbt/${p.uuid}`, {
      headers: COMMON_HEADERS,
      tags: { page: "UjianDetail.jsx", endpoint: "GET /Ujian/Cbt/{uuid}" },
      timeout: "30s",
    });
    tGetCbt.add(rCbtFinal.timings.duration);
    const cbtFinal = safeJson(rCbtFinal);
    const okCount = check(rCbtFinal, {
      "UjianDetail final GET /Ujian/Cbt 200": (r) => r.status === 200,
      "UjianDetail answeredCount matches submitted TPA/BI/MTK": () => {
        if (!Array.isArray(cbtFinal)) return false;
        const counted = { TPA: 0, BI: 0, MTK: 0 };
        for (let i = 0; i < cbtFinal.length; i++) {
          const item = cbtFinal[i];
          if (item.uuidTemplatePilihan && item.trial == "False") {
            counted[item.tipe] = (counted[item.tipe] || 0) + 1;
          }
        }
        return (
          counted.TPA >= expectedSubmittedByTipe.TPA &&
          counted.BI >= expectedSubmittedByTipe.BI &&
          counted.MTK >= expectedSubmittedByTipe.MTK
        );
      },
    });
    if (!okCount) {
      chainOk = false;
      return;
    }

    const rDone = http.put(
      `${BASE_URL}/Ujian/Done`,
      JSON.stringify({ id: p.uuid, noReg: p.noReg }),
      {
        headers: JSON_HEADERS,
        tags: { page: "UjianDetail.jsx", endpoint: "PUT /Ujian/Done" },
        timeout: "30s",
      },
    );
    tPutDone.add(rDone.timings.duration);
    const okDone = check(rDone, {
      "UjianDetail PUT /Ujian/Done 200": (r) => r.status === 200,
    });
    if (!okDone) {
      chainOk = false;
      return;
    }
    cFullChainDone.add(1);
  });

  if (chainOk) {
    rChainSuccess.add(true);
  } else {
    cChainErrors.add(1);
    rChainSuccess.add(false);
  }
}
