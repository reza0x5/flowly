use axum::{extract::State, http::header, response::IntoResponse};

use crate::{
    errors::AppError,
    extract::Member,
    models::TransactionType,
    repositories::transactions::{self, ExportRow},
    state::AppState,
};

/// Quotes text and stops spreadsheets from running it as a formula.
fn cell(text: Option<&str>) -> String {
    let text = text.unwrap_or_default();
    let guard = if text.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        "'"
    } else {
        ""
    };
    format!("\"{guard}{}\"", text.replace('"', "\"\""))
}

/// Semicolons and the byte order mark let Excel with Indonesian regional
/// settings open the file directly.
fn to_csv(rows: &[ExportRow]) -> String {
    let mut csv =
        String::from("\u{feff}tanggal;jenis;kategori;akun;akun_tujuan;hutang;nominal;catatan\r\n");
    for row in rows {
        let kind = match row.r#type {
            TransactionType::Income => "masuk",
            TransactionType::Expense => "keluar",
            TransactionType::Transfer => "transfer",
        };
        let columns = [
            row.transaction_date.to_string(),
            kind.to_string(),
            cell(row.category.as_deref()),
            cell(row.account.as_deref()),
            cell(row.to_account.as_deref()),
            cell(row.debt.as_deref()),
            row.amount.to_string(),
            cell(row.description.as_deref()),
        ];
        csv.push_str(&columns.join(";"));
        csv.push_str("\r\n");
    }
    csv
}

pub async fn transactions_csv(
    State(state): State<AppState>,
    member: Member,
) -> Result<impl IntoResponse, AppError> {
    let rows = transactions::export(&state.db, member.workspace_id).await?;
    let disposition = format!(
        "attachment; filename=\"flowly-transaksi-{}.csv\"",
        state.config.today()
    );
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        to_csv(&rows),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_are_quoted_and_formulas_disarmed() {
        assert_eq!(cell(None), "\"\"");
        assert_eq!(cell(Some("a;\"b\"\nc")), "\"a;\"\"b\"\"\nc\"");
        assert_eq!(cell(Some("=1+1")), "\"'=1+1\"");
    }
}
