use chrono::{Datelike, NaiveDate};
use serde::Deserialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    errors::AppError,
    models::{CategoryType, Transaction, TransactionType},
    repositories::{
        accounts, categories, debts,
        transactions::{self, TransactionRow},
    },
    validation::invalid,
};

/// Keeps totals inside both `i64` and JavaScript's safe integer range.
pub const MAX_AMOUNT: i64 = 1_000_000_000_000;
const MAX_DESCRIPTION_CHARS: usize = 500;

#[derive(Deserialize)]
pub struct TransactionInput {
    amount: i64,
    description: Option<String>,
    transaction_date: NaiveDate,
    #[serde(flatten)]
    kind: Kind,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Kind {
    Income {
        account_id: Uuid,
        category_id: Uuid,
    },
    Expense {
        account_id: Uuid,
        category_id: Uuid,
        /// Marks the expense as a payment for this debt.
        debt_id: Option<Uuid>,
    },
    Transfer {
        from_account_id: Uuid,
        to_account_id: Uuid,
    },
}

pub fn validate_date(field: &str, date: NaiveDate) -> Result<NaiveDate, AppError> {
    if !(1900..=2200).contains(&date.year()) {
        return Err(invalid(field, "Date must be between 1900 and 2200"));
    }
    Ok(date)
}

/// `existing` is the row being replaced: it may keep its archived account and
/// category, which are otherwise not selectable.
async fn validate(
    pool: &PgPool,
    workspace_id: Uuid,
    input: TransactionInput,
    existing: Option<&Transaction>,
) -> Result<TransactionRow, AppError> {
    if !(1..=MAX_AMOUNT).contains(&input.amount) {
        return Err(invalid("amount", "Amount must be 1 to 1000000000000"));
    }
    let description = input
        .description
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty());
    if description
        .as_ref()
        .is_some_and(|text| text.chars().count() > MAX_DESCRIPTION_CHARS || text.contains('\0'))
    {
        return Err(invalid(
            "description",
            "Description must be at most 500 characters",
        ));
    }

    let mut row = TransactionRow {
        r#type: TransactionType::Transfer,
        account_id: None,
        category_id: None,
        debt_id: None,
        from_account_id: None,
        to_account_id: None,
        amount: input.amount,
        description,
        transaction_date: validate_date("transaction_date", input.transaction_date)?,
    };
    match input.kind {
        Kind::Income {
            account_id,
            category_id,
        } => {
            row.r#type = TransactionType::Income;
            row.account_id = Some(account_id);
            row.category_id = Some(category_id);
        }
        Kind::Expense {
            account_id,
            category_id,
            debt_id,
        } => {
            row.debt_id = debt_id;
            row.r#type = TransactionType::Expense;
            row.account_id = Some(account_id);
            row.category_id = Some(category_id);
        }
        Kind::Transfer {
            from_account_id,
            to_account_id,
        } => {
            if from_account_id == to_account_id {
                return Err(invalid("to_account_id", "Accounts must be different"));
            }
            row.from_account_id = Some(from_account_id);
            row.to_account_id = Some(to_account_id);
        }
    }

    let keep: Vec<Uuid> = existing
        .iter()
        .flat_map(|t| [t.account_id, t.from_account_id, t.to_account_id])
        .flatten()
        .collect();
    for (field, id) in [
        ("account_id", row.account_id),
        ("from_account_id", row.from_account_id),
        ("to_account_id", row.to_account_id),
    ] {
        if let Some(id) = id
            && !accounts::is_selectable(pool, workspace_id, id, &keep).await?
        {
            return Err(invalid(field, "Account is not available"));
        }
    }

    if let Some(id) = row.category_id {
        let category_type = match row.r#type {
            TransactionType::Income => CategoryType::Income,
            _ => CategoryType::Expense,
        };
        let keep = existing.and_then(|t| t.category_id);
        if !categories::is_selectable(pool, workspace_id, id, category_type, keep).await? {
            return Err(invalid("category_id", "Category is not available"));
        }
    }

    if let Some(id) = row.debt_id
        && !debts::exists(pool, workspace_id, id).await?
    {
        return Err(invalid("debt_id", "Debt is not available"));
    }

    Ok(row)
}

pub async fn create(
    pool: &PgPool,
    workspace_id: Uuid,
    user_id: Uuid,
    input: TransactionInput,
) -> Result<Transaction, AppError> {
    let row = validate(pool, workspace_id, input, None).await?;
    transactions::create(pool, workspace_id, user_id, &row).await
}

pub async fn replace(
    pool: &PgPool,
    workspace_id: Uuid,
    id: Uuid,
    input: TransactionInput,
) -> Result<Transaction, AppError> {
    let existing = transactions::find(pool, workspace_id, id).await?;
    let row = validate(pool, workspace_id, input, Some(&existing)).await?;
    transactions::replace(pool, workspace_id, id, &row).await
}
