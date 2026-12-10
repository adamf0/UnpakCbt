use crate::domain::DomainResult;
use sqlx::{MySql, MySqlPool, Transaction};

/// Explicit Unit of Work wrapping a real MySQL/MariaDB SQL transaction.
/// Ensures multi-step aggregate mutations (e.g. Ujian + UjianCbt + Log) commit atomically
/// or roll back completely on any failure.
pub struct UnitOfWork<'a> {
    tx: Transaction<'a, MySql>,
}

impl<'a> UnitOfWork<'a> {
    pub async fn begin(pool: &'a MySqlPool) -> DomainResult<Self> {
        let tx = pool.begin().await?;
        Ok(Self { tx })
    }

    pub fn tx_mut(&mut self) -> &mut Transaction<'a, MySql> {
        &mut self.tx
    }

    pub async fn commit(self) -> DomainResult<()> {
        self.tx.commit().await?;
        Ok(())
    }

    pub async fn rollback(self) -> DomainResult<()> {
        self.tx.rollback().await?;
        Ok(())
    }
}
