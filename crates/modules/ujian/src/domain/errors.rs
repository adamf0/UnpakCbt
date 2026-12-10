use unpak_cbt_common::domain::Error;
use uuid::Uuid;

pub struct UjianErrors;

impl UjianErrors {
    pub fn empty_data() -> Error {
        Error::not_found("UjianErrors.EmptyData", "Data is not found")
    }

    pub fn not_found(id: Uuid) -> Error {
        Error::problem(
            "UjianErrors.NotFound",
            format!("Exam schedule with identifier {id} not found"),
        )
    }

    pub fn id_jawaban_benar_not_found(id_jawaban_benar: Uuid) -> Error {
        Error::problem(
            "UjianErrors.IdJawabanBenarNotFound",
            format!("Exam schedule with reference IdjawabanBenar {id_jawaban_benar} not found"),
        )
    }

    pub fn id_jadwal_ujian_not_found(id: i32) -> Error {
        Error::problem(
            "UjianErrors.IdJadwalUjianNotFound",
            format!("Exam schedule with reference IdJadwalUjian {id} not found"),
        )
    }

    pub fn not_found_question_trial() -> Error {
        Error::problem(
            "UjianErrors.NotFoundQuestionTrial",
            "Reference to retrieve trial exam question data not found",
        )
    }

    pub fn no_reg_not_empty() -> Error {
        Error::problem(
            "TemplatePertanyaan.NoRegNotEmpty",
            "The registration reference number in the exam schedule cannot be empty",
        )
    }

    pub fn schedule_exam_not_found(id: Uuid) -> Error {
        Error::problem(
            "UjianErrors.ScheduleExamNotFound",
            format!("Schedule exam with the identifier {id} was not found"),
        )
    }

    pub fn schedule_exam_no_start_exam() -> Error {
        Error::problem(
            "UjianErrors.ScheduleExamNoStartExam",
            "User has not started entering the exam",
        )
    }

    pub fn fail_decrement(key: &str) -> Error {
        Error::problem(
            "UjianErrors.FailDecrement",
            format!("The reference key {key} fail do decrement"),
        )
    }

    pub fn incorrect_reference_no_reg(id: Uuid, no_reg: &str) -> Error {
        Error::problem(
            "UjianErrors.IncorrectReferenceNoReg",
            format!(
                "The {id} reference to the registration number {no_reg} on the exam schedule does not match the actual data"
            ),
        )
    }

    pub fn schedule_exam_cancel_exam() -> Error {
        Error::problem(
            "UjianErrors.ScheduleExamCancelExam",
            "The status exam schedule has been cancelled",
        )
    }

    pub fn schedule_exam_done_exam() -> Error {
        Error::problem(
            "UjianErrors.ScheduleExamDoneExam",
            "The status exam schedule has been done",
        )
    }

    pub fn schedule_exam_not_started_exam() -> Error {
        Error::problem(
            "UjianErrors.ScheduleExamNotStartedExam",
            "The status exam schedule has not started yet",
        )
    }

    pub fn schedule_exam_start_exam() -> Error {
        Error::problem(
            "UjianErrors.ScheduleExamStartExam",
            "The status exam schedule has been started",
        )
    }

    pub fn out_range(mulai: &str, akhir: &str) -> Error {
        Error::problem(
            "UjianErrors.OutRange",
            format!("Request cancelled because exam on {mulai} to {akhir} is still ongoing"),
        )
    }

    pub fn out_range_exam(mulai: &str, akhir: &str) -> Error {
        Error::problem(
            "UjianErrors.OutRangeExam",
            format!("Request cancelled because exam on {mulai} to {akhir}"),
        )
    }

    pub fn empty_data_schedule_format() -> Error {
        Error::problem(
            "UjianErrors.EmptyDataScheduleFormat",
            "The registration reference tanggal, jam mulai & jam keluar in the exam schedule cannot be empty",
        )
    }

    pub fn invalid_schedule_format(kind: &str) -> Error {
        Error::problem(
            "UjianErrors.InvalidScheduleFormat",
            format!("error occurred parsing {kind} exam schedule time"),
        )
    }

    pub fn invalid_range_datetime() -> Error {
        Error::problem(
            "UjianErrors.InvalidRangeDateTime",
            "start date can't greater than end date",
        )
    }

    pub fn quota_exhausted(current: i64, max: i32) -> Error {
        Error::problem(
            "UjianErrors.QuotaExhausted",
            format!("Exam schedule bookings have exceeded the available quota ({current}/{max})"),
        )
    }

    pub fn quota_exhausted2(current: i64, max: i32) -> Error {
        Error::problem(
            "UjianErrors.QuotaExhausted[2]",
            format!("Exam schedule bookings have exceeded the available quota ({current}/{max})"),
        )
    }

    pub fn not_found_reference() -> Error {
        Error::problem(
            "UjianErrors.NotFoundReference",
            "identifier ujian was not found",
        )
    }

    pub fn active_exam(no_reg: &str) -> Error {
        Error::problem(
            "UjianErrors.ActiveExam",
            format!("Exam schedule with registration number {no_reg} is still active"),
        )
    }
}

pub struct CbtErrors;

impl CbtErrors {
    pub fn empty_data() -> Error {
        Error::not_found("CbtErrors.EmptyData", "Data is not found")
    }

    pub fn not_found(uuid_ujian: Uuid, uuid_template_soal: Uuid, no_reg: &str) -> Error {
        Error::not_found(
            "CbtErrors.NotFound",
            format!(
                "Cbt with identifier UuidUjian {uuid_ujian}, uuidTemplateSoal {uuid_template_soal} and NoReg {no_reg} not found"
            ),
        )
    }
}
