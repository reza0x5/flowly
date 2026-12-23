pub mod config;
pub mod errors;
pub mod extract;
pub mod handlers;
pub mod middleware;
pub mod models;
pub mod rate_limit;
pub mod repositories;
pub mod response;
pub mod routes;
pub mod services;
pub mod state;
pub mod validation;

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");
