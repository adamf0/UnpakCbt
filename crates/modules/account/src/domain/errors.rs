use unpak_cbt_common::domain::Error;
use uuid::Uuid;

pub struct AccountErrors;

impl AccountErrors {
    pub fn invalid_page() -> Error {
        Error::problem("Account.InvalidPage", "Page minimum is 1")
    }

    pub fn invalid_page_size() -> Error {
        Error::problem("Account.InvalidPageSize", "Page size minimun is 1")
    }

    pub fn invalid_search_registry(value: &str) -> Error {
        Error::problem(
            "Account.InvalidSearchRegistry",
            format!("Search column {value} not registered in system"),
        )
    }

    pub fn invalid_sort_registry(value: &str) -> Error {
        Error::problem(
            "Account.InvalidSortRegistry",
            format!("Sort column {value} not registered in system"),
        )
    }

    pub fn invalid_args(value: &str) -> Error {
        Error::problem("Account.InvalidArgs", value)
    }

    pub fn empty_data() -> Error {
        Error::not_found("Account.EmptyData", "Data is not found")
    }

    pub fn not_found(id: Uuid) -> Error {
        Error::problem(
            "Account.NotFound",
            format!("Account with identifier {id} not found"),
        )
    }

    pub fn not_unique(username: &str) -> Error {
        Error::problem(
            "Account.NotUnique",
            format!("Account username {username} is not unique"),
        )
    }

    pub fn invalid_auth() -> Error {
        Error::problem(
            "Account.InvalidAuth",
            "Failed in Authentication due to incorrect username or password",
        )
    }

    pub fn empty_username() -> Error {
        Error::problem(
            "Account.EmptyUsername",
            "Account field username is required",
        )
    }

    pub fn empty_password() -> Error {
        Error::problem(
            "Account.EmptyPassword",
            "Account field password is required",
        )
    }

    pub fn min_password() -> Error {
        Error::problem(
            "Account.MinPassword",
            "Account field password must be at least 8 characters",
        )
    }

    pub fn special_charcter_password() -> Error {
        Error::problem(
            "Account.SpecialCharcterPassword",
            "Account field password must contain special characters",
        )
    }

    pub fn empty_level() -> Error {
        Error::problem("Account.EmptyLevel", "Account field level is required")
    }

    pub fn invalid_level(level: &str) -> Error {
        Error::problem(
            "Account.InvalidLevel",
            format!("Account field level value {level} is not accepted in the system"),
        )
    }
}
