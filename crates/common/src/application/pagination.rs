use crate::domain::{DomainResult, Error};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, MySql, MySqlPool, QueryBuilder, mysql::MySqlRow};
use utoipa::ToSchema;

/// Filter item mirroring `UnpakCbt.Common.Application.SortAndFilter.SearchColumn`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SearchColumn {
    #[serde(alias = "Key")]
    pub key: String,
    #[serde(alias = "Val")]
    pub val: Value,
    #[serde(rename = "type", alias = "Type")]
    pub filter_type: String,
}

/// Sort item mirroring `UnpakCbt.Common.Application.SortAndFilter.SortColumn`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SortColumn {
    #[serde(alias = "Key")]
    pub key: String,
    #[serde(alias = "Val")]
    pub val: String,
}

fn default_page() -> i64 {
    1
}

fn default_page_size() -> i64 {
    10
}

/// Shared paging request DTO compatible with both PascalCase (`SearchTerm`, `SearchColumns`,
/// `SortColumn`) and camelCase JSON payloads from existing C# clients/Swagger.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PagingRequest {
    #[serde(rename = "SearchTerm", alias = "searchTerm", default)]
    pub search_term: Option<String>,
    #[serde(
        rename = "SearchColumns",
        alias = "searchColumns",
        alias = "SearchColumn",
        alias = "searchColumn",
        default
    )]
    pub search_columns: Option<Vec<SearchColumn>>,
    #[serde(rename = "SortColumn", alias = "sortColumn", default)]
    pub sort_column: Option<Vec<SortColumn>>,
    #[serde(default = "default_page", alias = "Page")]
    pub page: i64,
    #[serde(rename = "pageSize", alias = "PageSize", default = "default_page_size")]
    pub page_size: i64,
}

/// Paginated response mirroring `PagedList<T>` camelCase JSON contract.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PagedList<T> {
    pub items: Vec<T>,
    pub page: i64,
    pub page_size: i64,
    pub total_count: i64,
    pub has_next_page: bool,
    pub has_previous_page: bool,
}

impl<T> PagedList<T> {
    pub fn new(items: Vec<T>, page: i64, page_size: i64, total_count: i64) -> Self {
        let has_next_page = page.saturating_mul(page_size) < total_count;
        let has_previous_page = page > 1;
        Self {
            items,
            page,
            page_size,
            total_count,
            has_next_page,
            has_previous_page,
        }
    }
}

/// Whitelisted API key -> real SQL column expression mapping.
#[derive(Debug, Clone, Copy)]
pub struct AllowSearchColumn {
    pub key: &'static str,
    pub sql_column: &'static str,
}

/// Validation result separating search/sort registry errors so modules return their exact domain codes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PagingValidationError {
    InvalidPage,
    InvalidPageSize,
    InvalidSearchColumns(Vec<String>),
    InvalidSortColumns(Vec<String>),
}

/// Validates page bounds and verifies all requested search/sort keys exist in `allow_search`.
pub fn validate_paging_filters(
    request: &PagingRequest,
    allow_search: &[AllowSearchColumn],
) -> Result<(), PagingValidationError> {
    if request.page < 1 {
        return Err(PagingValidationError::InvalidPage);
    }
    if request.page_size < 1 {
        return Err(PagingValidationError::InvalidPageSize);
    }

    if let Some(cols) = &request.search_columns {
        let invalid: Vec<String> = cols
            .iter()
            .filter(|c| c.key != "string")
            .filter(|c| !allow_search.iter().any(|a| a.key == c.key))
            .map(|c| c.key.clone())
            .collect();
        if !invalid.is_empty() {
            return Err(PagingValidationError::InvalidSearchColumns(invalid));
        }
    }

    if let Some(sorts) = &request.sort_column {
        let invalid: Vec<String> = sorts
            .iter()
            .filter(|s| s.key != "string")
            .filter(|s| !allow_search.iter().any(|a| a.key == s.key))
            .map(|s| s.key.clone())
            .collect();
        if !invalid.is_empty() {
            return Err(PagingValidationError::InvalidSortColumns(invalid));
        }
    }

    Ok(())
}

fn json_value_to_string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn apply_where_clauses<'a>(
    qb: &mut QueryBuilder<'a, MySql>,
    request: &'a PagingRequest,
    allow_search: &[AllowSearchColumn],
) {
    let trimmed_term = request
        .search_term
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(term) = trimmed_term {
        if !allow_search.is_empty() {
            let pattern = format!("%{term}%");
            qb.push(" WHERE (");
            for (idx, col) in allow_search.iter().enumerate() {
                if idx > 0 {
                    qb.push(" OR ");
                }
                qb.push(col.sql_column);
                qb.push(" LIKE ");
                qb.push_bind(pattern.clone());
            }
            qb.push(")");
        }
        return;
    }

    let Some(cols) = request.search_columns.as_deref() else {
        return;
    };

    let mut has_clause = false;
    for col in cols {
        if col.key == "string" {
            continue;
        }
        let Some(allowed) = allow_search.iter().find(|a| a.key == col.key) else {
            continue;
        };

        let filter_type = col.filter_type.to_lowercase();
        match filter_type.as_str() {
            "text" => {
                if let Some(text) = col.val.as_str() {
                    qb.push(if has_clause { " AND " } else { " WHERE " });
                    qb.push(allowed.sql_column);
                    qb.push(" LIKE ");
                    qb.push_bind(format!("%{text}%"));
                    has_clause = true;
                }
            }
            "range" => {
                if let Some(arr) = col.val.as_array() {
                    let values: Vec<String> = arr.iter().filter_map(json_value_to_string).collect();
                    if !values.is_empty() {
                        qb.push(if has_clause { " AND " } else { " WHERE " });
                        qb.push(allowed.sql_column);
                        qb.push(" IN (");
                        let mut separated = qb.separated(", ");
                        for v in values {
                            separated.push_bind(v);
                        }
                        qb.push(")");
                        has_clause = true;
                    }
                }
            }
            "between" => {
                if let Some(arr) = col.val.as_array()
                    && arr.len() == 2
                    && let (Some(v1), Some(v2)) =
                        (json_value_to_string(&arr[0]), json_value_to_string(&arr[1]))
                {
                    qb.push(if has_clause { " AND " } else { " WHERE " });
                    qb.push(allowed.sql_column);
                    qb.push(" BETWEEN ");
                    qb.push_bind(v1);
                    qb.push(" AND ");
                    qb.push_bind(v2);
                    has_clause = true;
                }
            }
            _ => {}
        }
    }
}

fn apply_order_by(
    qb: &mut QueryBuilder<'_, MySql>,
    request: &PagingRequest,
    allow_search: &[AllowSearchColumn],
    default_order_by: &str,
) {
    let valid_sorts: Vec<(&'static str, &'static str)> = request
        .sort_column
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .filter(|s| s.key != "string")
        .filter_map(|s| {
            let allowed = allow_search.iter().find(|a| a.key == s.key)?;
            // Fixed C# DynamicQueryBuilder bug: DESC means DESC and ASC means ASC (no inversion).
            let dir = if s.val.eq_ignore_ascii_case("DESC") {
                "DESC"
            } else {
                "ASC"
            };
            Some((allowed.sql_column, dir))
        })
        .collect();

    qb.push(" ORDER BY ");
    if valid_sorts.is_empty() {
        qb.push(default_order_by);
    } else {
        for (idx, (sql_col, dir)) in valid_sorts.iter().enumerate() {
            if idx > 0 {
                qb.push(", ");
            }
            qb.push(*sql_col);
            qb.push(" ");
            qb.push(*dir);
        }
    }
}

/// Runs a parameterized count + paginated fetch query safely using `sqlx::QueryBuilder`.
/// `base_select_from` must NOT include trailing `WHERE` or `ORDER BY` clauses.
pub async fn execute_paged_query<T>(
    pool: &MySqlPool,
    base_select_from: &str,
    request: &PagingRequest,
    allow_search: &[AllowSearchColumn],
    default_order_by: &str,
    empty_data_error: Error,
) -> DomainResult<PagedList<T>>
where
    T: for<'r> FromRow<'r, MySqlRow> + Send + Unpin,
{
    let mut count_qb: QueryBuilder<'_, MySql> = QueryBuilder::new("SELECT COUNT(*) FROM (");
    count_qb.push(base_select_from);
    apply_where_clauses(&mut count_qb, request, allow_search);
    count_qb.push(") AS countQuery");

    let total_count: i64 = count_qb.build_query_scalar().fetch_one(pool).await?;

    let offset = (request.page - 1).saturating_mul(request.page_size);

    let mut data_qb: QueryBuilder<'_, MySql> = QueryBuilder::new(base_select_from);
    apply_where_clauses(&mut data_qb, request, allow_search);
    apply_order_by(&mut data_qb, request, allow_search, default_order_by);
    data_qb.push(" LIMIT ");
    data_qb.push_bind(request.page_size);
    data_qb.push(" OFFSET ");
    data_qb.push_bind(offset);

    let items: Vec<T> = data_qb.build_query_as().fetch_all(pool).await?;
    if items.is_empty() {
        return Err(empty_data_error);
    }

    Ok(PagedList::new(
        items,
        request.page,
        request.page_size,
        total_count,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALLOW: &[AllowSearchColumn] = &[
        AllowSearchColumn {
            key: "judul",
            sql_column: "bank_soal.judul",
        },
        AllowSearchColumn {
            key: "status",
            sql_column: "bank_soal.status",
        },
    ];

    #[test]
    fn validates_page_and_registry() {
        let req = PagingRequest {
            search_term: None,
            search_columns: Some(vec![SearchColumn {
                key: "unknown".to_string(),
                val: Value::String("x".to_string()),
                filter_type: "text".to_string(),
            }]),
            sort_column: None,
            page: 1,
            page_size: 10,
        };
        assert_eq!(
            validate_paging_filters(&req, ALLOW),
            Err(PagingValidationError::InvalidSearchColumns(vec![
                "unknown".to_string()
            ]))
        );

        let bad_page = PagingRequest {
            search_term: None,
            search_columns: None,
            sort_column: None,
            page: 0,
            page_size: 10,
        };
        assert_eq!(
            validate_paging_filters(&bad_page, ALLOW),
            Err(PagingValidationError::InvalidPage)
        );
    }

    #[test]
    fn sort_direction_is_not_inverted() {
        let req = PagingRequest {
            search_term: None,
            search_columns: None,
            sort_column: Some(vec![
                SortColumn {
                    key: "judul".to_string(),
                    val: "DESC".to_string(),
                },
                SortColumn {
                    key: "status".to_string(),
                    val: "ASC".to_string(),
                },
            ]),
            page: 1,
            page_size: 10,
        };
        let mut qb: QueryBuilder<'_, MySql> = QueryBuilder::new("SELECT * FROM bank_soal");
        apply_order_by(&mut qb, &req, ALLOW, "bank_soal.uuid ASC");
        assert_eq!(
            qb.sql(),
            "SELECT * FROM bank_soal ORDER BY bank_soal.judul DESC, bank_soal.status ASC"
        );
    }

    #[test]
    fn paged_list_flags_are_exact() {
        let page1 = PagedList::new(vec![1, 2], 1, 2, 5);
        assert!(page1.has_next_page);
        assert!(!page1.has_previous_page);

        let page3 = PagedList::new(vec![5], 3, 2, 5);
        assert!(!page3.has_next_page);
        assert!(page3.has_previous_page);
    }
}
