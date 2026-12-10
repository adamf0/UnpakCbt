pub mod entity;
pub mod error;
pub mod result;

pub use entity::{DomainEvent, EntityEvents};
pub use error::{Error, ErrorType};
pub use result::DomainResult;
