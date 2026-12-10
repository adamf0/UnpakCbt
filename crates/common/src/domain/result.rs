use crate::domain::Error;

pub type DomainResult<T> = Result<T, Error>;
