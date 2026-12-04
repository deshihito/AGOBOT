//! WORLD BOX API グループ g2（担当ルートは api/worldbox/mod.rs の一覧参照）。

use std::sync::Arc;

use axum::routing::{get, post};
use axum::Router;

use crate::AppState;

mod containers;
mod ground_items;
mod instances;
mod machines;
mod objects;
mod plaza;
mod rails;
mod shared;
mod tiles;
mod warp;

#[cfg(test)]
mod tests;

pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/tiles", get(tiles::get_tiles).post(tiles::post_tiles))
        .route(
            "/objects",
            get(objects::get_objects).post(objects::post_objects),
        )
        .route(
            "/containers",
            get(containers::get_containers).post(containers::post_containers),
        )
        .route(
            "/ground-items",
            get(ground_items::get_ground_items).post(ground_items::post_ground_items),
        )
        .route(
            "/machines",
            get(machines::get_machines).post(machines::post_machines),
        )
        .route("/rails", get(rails::get_rails).post(rails::post_rails))
        .route("/warp", get(warp::get_warp).post(warp::post_warp))
        .route("/plaza", post(plaza::post_plaza))
        .route(
            "/instances",
            get(instances::get_instances).post(instances::post_instances),
        )
}
