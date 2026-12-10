use crate::domain::{DomainResult, Error};
use async_trait::async_trait;
use std::fmt::Debug;

/// CQRS Command validation contract (equivalent to FluentValidation on IBaseCommand).
pub trait Validate {
    fn validate(&self) -> Result<(), Vec<Error>>;
}

/// CQRS Command Handler contract (equivalent to MediatR ICommandHandler).
#[async_trait]
pub trait CommandHandler<C>: Send + Sync {
    type Response;

    async fn handle(&self, command: C) -> DomainResult<Self::Response>;
}

/// CQRS Query Handler contract (equivalent to MediatR IQueryHandler).
#[async_trait]
pub trait QueryHandler<Q>: Send + Sync {
    type Response;

    async fn handle(&self, query: Q) -> DomainResult<Self::Response>;
}

/// Executes a CQRS command through the standard pipeline:
/// 1. Structured tracing log (start)
/// 2. Validation pipeline (`Validate::validate`) -> returns `Error::validation(...)` on failure
/// 3. CommandHandler execution
/// 4. Structured tracing log (completion / failure)
pub async fn dispatch_command<C, H>(handler: &H, command: C) -> DomainResult<H::Response>
where
    C: Validate + Debug + Send,
    H: CommandHandler<C>,
{
    let request_name = std::any::type_name::<C>();
    tracing::info!(request = request_name, "Processing command");

    if let Err(validation_errors) = command.validate() {
        let err = Error::validation(validation_errors);
        tracing::warn!(request = request_name, error = %err, "Command validation failed");
        return Err(err);
    }

    match handler.handle(command).await {
        Ok(response) => {
            tracing::info!(request = request_name, "Completed command");
            Ok(response)
        }
        Err(err) => {
            tracing::warn!(request = request_name, error = %err, "Completed command with error");
            Err(err)
        }
    }
}

/// Executes a CQRS query through the standard pipeline (logging -> handler;
/// mirrors C# ValidationPipelineBehavior which runs only on commands).
pub async fn dispatch_query<Q, H>(handler: &H, query: Q) -> DomainResult<H::Response>
where
    Q: Debug + Send,
    H: QueryHandler<Q>,
{
    let request_name = std::any::type_name::<Q>();
    tracing::info!(request = request_name, "Processing query");

    match handler.handle(query).await {
        Ok(response) => {
            tracing::info!(request = request_name, "Completed query");
            Ok(response)
        }
        Err(err) => {
            tracing::warn!(request = request_name, error = %err, "Completed query with error");
            Err(err)
        }
    }
}
