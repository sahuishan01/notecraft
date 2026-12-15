pub mod db;
pub mod error;
pub mod models;
pub mod quota;
pub mod routes;

use axum::middleware;
use axum::routing::{delete, get, post, put};
use axum::Router;
use sqlx::SqlitePool;
use std::path::PathBuf;
use tower_http::services::{ServeDir, ServeFile};

pub fn build_router(pool: SqlitePool, static_dir: Option<&str>) -> Router {
    let public_api = Router::new()
        .route("/health", get(routes::health::health))
        .route("/auth/me", get(routes::auth::me))
        .route("/auth/register", post(routes::auth::register))
        .route("/auth/login", post(routes::auth::login))
        .route("/auth/logout", post(routes::auth::logout))
        .route(
            "/public/items/{token}",
            get(routes::items::get_public_shared_item),
        )
        .route("/app/update", get(routes::updates::check_update))
        .route("/app/update/download", get(routes::updates::download_update))
        .with_state(pool.clone());

    let protected_api = Router::new()
        .route("/auth/password", post(routes::auth::change_password))
        .route("/users/lookup", get(routes::auth::lookup_users))
        .route(
            "/admin/users",
            get(routes::admin::list_users).post(routes::admin::create_user),
        )
        .route(
            "/admin/users/{id}",
            axum::routing::patch(routes::admin::update_user)
                .delete(routes::admin::delete_user),
        )
        .route(
            "/admin/update-config",
            get(routes::updates::get_admin_update_config)
                .put(routes::updates::put_admin_update_config),
        )
        .route(
            "/items",
            get(routes::items::list_items).post(routes::items::create_item),
        )
        .route(
            "/items/{id}",
            get(routes::items::get_item)
                .patch(routes::items::update_item)
                .delete(routes::items::delete_item),
        )
        .route("/items/{id}/links", put(routes::items::set_links))
        .route("/items/{id}/backlinks", get(routes::items::get_backlinks))
        .route(
            "/items/{id}/shares",
            get(routes::items::list_shares).put(routes::items::upsert_share),
        )
        .route(
            "/items/{id}/shares/{user_id}",
            delete(routes::items::delete_share),
        )
        .route(
            "/items/{id}/public-share",
            get(routes::items::get_public_share_status)
                .post(routes::items::create_or_rotate_public_share)
                .delete(routes::items::delete_public_share),
        )
        .route("/plugins", get(routes::plugins::list_plugins))
        .route("/plugins/{id}", put(routes::plugins::upsert_plugin))
        .route(
            "/plugins/{id}/kv/{key}",
            get(routes::plugins::get_kv).put(routes::plugins::set_kv),
        )
        .layer(middleware::from_fn_with_state(
            pool.clone(),
            routes::auth::require_auth,
        ))
        .with_state(pool);

    let router = Router::new().nest("/api/v1", public_api.merge(protected_api));

    if let Some(dir) = static_dir {
        let index = PathBuf::from(dir).join("index.html");
        let service = ServeDir::new(dir).not_found_service(ServeFile::new(index));
        router.fallback_service(service)
    } else {
        router
    }
}
