use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

// =========================================================================
// 1. Models & State Architecture
// =========================================================================

#[derive(Debug, Serialize, Clone)]
struct Product {
    id: u64,
    name: String,
    price: f64,
}

#[derive(Debug, Deserialize)]
struct CreateProductDto {
    name: String,
    price: f64,
}

#[derive(Debug, Deserialize)]
struct UpdateProductDto {
    name: Option<String>,
    price: Option<f64>,
}

// In-memory thread-safe state wrappers
type Db = Arc<RwLock<HashMap<u64, Product>>>;

#[derive(Clone)]
struct AppState {
    db: Db,
    // Atomic counter for unique IDs
    next_id: Arc<RwLock<u64>>,
}

// =========================================================================
// 2. HTTP Error Handling
// =========================================================================

enum ApiError {
    NotFound,
    BadRequest(String),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, error_message) = match self {
            ApiError::NotFound => (StatusCode::NOT_FOUND, "Resource not found"),
            ApiError::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg.as_str()),
        };

        let body = Json(serde_json::json!({ "error": error_message }));
        (status, body).into_response()
    }
}

// =========================================================================
// 3. CRUD Handlers
// =========================================================================

// CREATE
async fn create_product(
    State(state): State<AppState>,
    Json(payload): Json<CreateProductDto>,
) -> Result<(StatusCode, Json<Product>), ApiError> {
    if payload.name.trim().is_empty() {
        return Err(ApiError::BadRequest("Product name cannot be empty".into()));
    }

    let mut next_id = state.next_id.write().unwrap();
    let current_id = *next_id;
    *next_id += 1;

    let product = Product {
        id: current_id,
        name: payload.name,
        price: payload.price,
    };

    let mut db = state.db.write().unwrap();
    db.insert(current_id, product.clone());

    Ok((StatusCode::CREATED, Json(product)))
}

// READ (List All)
async fn list_products(State(state): State<AppState>) -> Json<Vec<Product>> {
    let db = state.db.read().unwrap();
    let products: Vec<Product> = db.values().cloned().collect();
    Json(products)
}

// READ (Get Single)
async fn get_product(
    Path(id): Path<u64>,
    State(state): State<AppState>,
) -> Result<Json<Product>, ApiError> {
    let db = state.db.read().unwrap();
    match db.get(&id) {
        Some(product) => Ok(Json(product.clone())),
        None => Err(ApiError::NotFound),
    }
}

// UPDATE
async fn update_product(
    Path(id): Path<u64>,
    State(state): State<AppState>,
    Json(payload): Json<UpdateProductDto>,
) -> Result<Json<Product>, ApiError> {
    let mut db = state.db.write().unwrap();
    
    let product = db.get_mut(&id).ok_or(ApiError::NotFound)?;

    if let Some(name) = payload.name {
        if name.trim().is_empty() {
            return Err(ApiError::BadRequest("Product name cannot be empty".into()));
        }
        product.name = name;
    }

    if let Some(price) = payload.price {
        product.price = price;
    }

    Ok(Json(product.clone()))
}

// DELETE
async fn delete_product(
    Path(id): Path<u64>,
    State(state): State<AppState>,
) -> Result<StatusCode, ApiError> {
    let mut db = state.db.write().unwrap();
    
    if db.remove(&id).is_some() {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound)
    }
}

// =========================================================================
// 4. Application Bootstrap
// =========================================================================

#[tokio::main]
async fn main() {
    let state = AppState {
        db: Arc::new(RwLock::new(HashMap::new())),
        next_id: Arc::new(RwLock::new(1)),
    };

    let app = Router::new()
        .route("/products", post(create_product).get(list_products))
        .route(
            "/products/:id",
            get(get_product).put(update_product).delete(delete_product),
        )
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await.unwrap();
    println!("🚀 CRUD Server actively listening on http://127.0.0.1:3000");
    
    axum::serve(listener, app).await.unwrap();
}
