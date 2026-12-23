use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::{
    errors::AppError,
    models::{Workspace, WorkspaceRole, WorkspaceType},
};

/// Runs two inserts; the caller must pass a connection inside a transaction.
pub async fn create_with_owner(
    conn: &mut PgConnection,
    name: &str,
    r#type: WorkspaceType,
    user_id: Uuid,
) -> Result<Workspace, AppError> {
    let workspace: Workspace = sqlx::query_as(
        "INSERT INTO workspaces (name, type, currency) VALUES ($1, $2, 'IDR') RETURNING id, name, type, currency, created_at, updated_at",
    )
    .bind(name)
    .bind(r#type)
    .fetch_one(&mut *conn)
    .await
    .map_err(|e| AppError::Internal(format!("creating workspace: {e}")))?;

    sqlx::query("INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1, $2, $3)")
        .bind(workspace.id)
        .bind(user_id)
        .bind(WorkspaceRole::Owner)
        .execute(&mut *conn)
        .await
        .map_err(|e| AppError::Internal(format!("creating workspace member: {e}")))?;

    Ok(workspace)
}

pub async fn find_by_user_id(pool: &PgPool, user_id: Uuid) -> Result<Vec<Workspace>, AppError> {
    // Both registration workspaces share one transaction timestamp, so the
    // type breaks the tie and keeps Personal first.
    sqlx::query_as(
        "SELECT w.id, w.name, w.type, w.currency, w.created_at, w.updated_at
         FROM workspaces w
         JOIN workspace_members wm ON wm.workspace_id = w.id
         WHERE wm.user_id = $1
         ORDER BY w.created_at, w.type DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Internal(format!("finding workspaces by user: {e}")))
}

pub async fn create_default_categories(
    conn: &mut PgConnection,
    workspace_id: Uuid,
    workspace_type: WorkspaceType,
) -> Result<(), AppError> {
    let (income, expense): (&[&str], &[&str]) = match workspace_type {
        WorkspaceType::Personal => (
            &[
                "Gaji",
                "Freelance",
                "Dari Usaha",
                "Bonus & THR",
                "Hadiah",
                "Investasi",
                "Lainnya",
            ],
            &[
                "Makan & Minum",
                "Belanja Harian",
                "Transportasi",
                "Tempat Tinggal",
                "Tagihan & Internet",
                "Kesehatan",
                "Pendidikan",
                "Hiburan",
                "Keluarga",
                "Cicilan",
                "Donasi & Zakat",
                "Lainnya",
            ],
        ),
        WorkspaceType::Business => (
            &["Penjualan", "Jasa", "Setoran Modal", "Lainnya"],
            &[
                "Bahan & Stok",
                "Operasional",
                "Gaji & Upah",
                "Pemasaran",
                "Hosting & Software",
                "Peralatan",
                "Pengiriman",
                "Pajak & Administrasi",
                "Cicilan",
                "Ambilan Pemilik",
                "Lainnya",
            ],
        ),
    };

    for (category_type, names) in [("income", income), ("expense", expense)] {
        sqlx::query(
            "INSERT INTO categories (workspace_id, name, type) SELECT $1, name, $2 FROM unnest($3::text[]) AS name",
        )
        .bind(workspace_id)
        .bind(category_type)
        .bind(names)
        .execute(&mut *conn)
        .await
        .map_err(|e| AppError::Internal(format!("creating default categories: {e}")))?;
    }

    Ok(())
}

pub async fn is_member(pool: &PgPool, workspace_id: Uuid, user_id: Uuid) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM workspace_members WHERE workspace_id = $1 AND user_id = $2)",
    )
    .bind(workspace_id)
    .bind(user_id)
    .fetch_one(pool)
    .await?)
}

pub async fn rename(pool: &PgPool, workspace_id: Uuid, name: &str) -> Result<Workspace, AppError> {
    Ok(sqlx::query_as(
        "UPDATE workspaces SET name = $2, updated_at = now() WHERE id = $1 RETURNING id, name, type, currency, created_at, updated_at",
    )
    .bind(workspace_id)
    .bind(name)
    .fetch_one(pool)
    .await?)
}
