//! The HTTP side: every route, the login guard, and the switches that make the server
//! slow or unreliable on purpose for the loading, error and retry lessons.

use std::{
    collections::{HashMap, HashSet},
    hash::{BuildHasher, Hasher, RandomState},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use axum::{
    Json, Router,
    extract::{Path, Query, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, patch, post, put},
};
use chrono::{DateTime, Local, Utc};
use serde_json::{Value, json};
use tower_http::cors::CorsLayer;

use crate::{
    db::Db,
    error::{ApiError, ApiResult, Body},
    live::{self, Live},
    models::*,
};

const MAX_TRIES: u32 = 5;
const LOCK_FOR: Duration = Duration::from_secs(5 * 60);

/// Method, path, what it does. The home page and `docs/README.md` list exactly these.
pub const ENDPOINTS: [(&str, &str, &str); 28] = [
    ("GET", "/health", "Is the server up?"),
    ("GET", "/server", "Version, start time, connected phones, slow/fail switches"),
    ("PUT", "/server/chaos", "Make the server slow or unreliable: {\"delayMs\": 2000, \"failPercent\": 30}"),
    ("GET", "/staff", "Waiters, chefs and the manager"),
    ("GET", "/staff/{id}/shift", "What a waiter sold today and which tables are still open"),
    ("POST", "/login", "Manager PIN: {\"pin\": \"123456\"}. Returns a token"),
    ("GET", "/categories", "The 4 menu categories"),
    ("GET", "/dishes", "The menu. Filters: /dishes?category=ful&search=tahini"),
    ("GET", "/dishes/{id}", "One dish"),
    ("PATCH", "/dishes/{id}", "Switch a dish on or off: {\"available\": false}"),
    ("GET", "/images/{file}", "Dish pictures"),
    ("GET", "/tables", "All 12 tables with their status"),
    ("GET", "/tables/{id}", "One table"),
    ("POST", "/tables/{id}/seat", "Seat guests and open a draft order: {\"guests\": 4}"),
    ("POST", "/tables/{id}/orders", "Another round for the same guests"),
    ("POST", "/tables/{id}/call", "Call the waiter: {\"reason\": \"help\"} or \"bill\""),
    ("DELETE", "/tables/{id}/call", "The waiter answered"),
    ("GET", "/tables/{id}/bill", "Everything the table ordered"),
    ("POST", "/tables/{id}/close", "Close the bill and free the table"),
    ("GET", "/orders", "Open orders, oldest first. Filters: /orders?status=pending&table=T01"),
    ("GET", "/orders/{id}", "One order"),
    ("PUT", "/orders/{id}/lines", "Replace the lines: {\"lines\": [{\"dishId\": \"mint-tea\", \"qty\": 2}]}"),
    ("PATCH", "/orders/{id}", "Move it along: {\"status\": \"pending\"}, then preparing, ready, served"),
    ("DELETE", "/orders/{id}", "Throw away a draft"),
    ("POST", "/orders/{id}/void", "Manager only: {\"reason\": \"Wrong table\"}"),
    ("GET", "/reports/{range}", "Sales for today, yesterday or week"),
    ("GET", "/ws", "Live updates (WebSocket): /ws?name=Omar&role=waiter"),
    ("GET", "/", "A page that lists these addresses"),
];

const IMAGES: [(&str, &[u8]); 12] = [
    ("ful-with-tahini.png", include_bytes!("../assets/dishes/ful-with-tahini.png")),
    ("ful-with-tomato.png", include_bytes!("../assets/dishes/ful-with-tomato.png")),
    ("alexandrian-ful.png", include_bytes!("../assets/dishes/alexandrian-ful.png")),
    ("tameya-with-salad.png", include_bytes!("../assets/dishes/tameya-with-salad.png")),
    ("stuffed-tameya.png", include_bytes!("../assets/dishes/stuffed-tameya.png")),
    ("tameya-sandwich.png", include_bytes!("../assets/dishes/tameya-sandwich.png")),
    ("fried-eggplant.png", include_bytes!("../assets/dishes/fried-eggplant.png")),
    ("baladi-salad.png", include_bytes!("../assets/dishes/baladi-salad.png")),
    ("pickles-plate.png", include_bytes!("../assets/dishes/pickles-plate.png")),
    ("mint-tea.png", include_bytes!("../assets/dishes/mint-tea.png")),
    ("hibiscus-cooler.png", include_bytes!("../assets/dishes/hibiscus-cooler.png")),
    ("lemon-mint.png", include_bytes!("../assets/dishes/lemon-mint.png")),
];

pub type App = Arc<AppState>;

pub struct AppState {
    db: Mutex<Db>,
    pub live: Live,
    chaos: Mutex<Chaos>,
    pin: String,
    tries: Mutex<(u32, Option<Instant>)>,
    tokens: Mutex<HashSet<String>>,
    started_at: DateTime<Utc>,
    log: bool,
}

impl AppState {
    pub fn new(db: Db, pin: String, chaos: Chaos, log: bool) -> App {
        Arc::new(Self {
            db: Mutex::new(db),
            live: Live::default(),
            chaos: Mutex::new(chaos),
            pin,
            tries: Mutex::default(),
            tokens: Mutex::default(),
            started_at: Utc::now(),
            log,
        })
    }

    fn db(&self) -> MutexGuard<'_, Db> {
        self.db.lock().expect("database lock")
    }

    /// Tells every phone about an order and the table it belongs to.
    fn order_changed(&self, order: &Order) -> ApiResult<()> {
        self.live.send(json!({ "type": "order.updated", "order": order }));
        self.table_changed(&order.table_id)
    }

    fn table_changed(&self, id: &str) -> ApiResult<()> {
        let table = self.db().table(id, now())?;
        self.live.send(json!({ "type": "table.updated", "table": table }));
        Ok(())
    }
}

pub fn router(app: App) -> Router {
    let api = Router::new()
        .route("/server/chaos", put(set_chaos))
        .route("/staff", get(staff))
        .route("/staff/{id}/shift", get(shift))
        .route("/login", post(login))
        .route("/categories", get(categories))
        .route("/dishes", get(dishes))
        .route("/dishes/{id}", get(dish).patch(set_available))
        .route("/tables", get(tables))
        .route("/tables/{id}", get(table))
        .route("/tables/{id}/seat", post(seat))
        .route("/tables/{id}/orders", post(new_round))
        .route("/tables/{id}/call", post(call).delete(answer_call))
        .route("/tables/{id}/bill", get(bill))
        .route("/tables/{id}/close", post(close_table))
        .route("/orders", get(orders))
        .route("/orders/{id}", patch(set_status).get(order).delete(delete_draft))
        .route("/orders/{id}/lines", put(set_lines))
        .route("/orders/{id}/void", post(void))
        .route("/reports/{range}", get(report))
        .layer(middleware::from_fn_with_state(app.clone(), misbehave));

    Router::new()
        .route("/", get(home))
        .route("/health", get(async || Json(json!({ "status": "ok" }))))
        .route("/server", get(server))
        .route("/images/{file}", get(image))
        .route("/ws", get(live::connect))
        .merge(api)
        .fallback(async || ApiError::new(StatusCode::NOT_FOUND, "no_such_address", "Open / to see every address."))
        .method_not_allowed_fallback(async || {
            ApiError::new(
                StatusCode::METHOD_NOT_ALLOWED,
                "wrong_method",
                "This address exists, but not with this method.",
            )
        })
        .layer(middleware::from_fn_with_state(app.clone(), log_request))
        // Lets the app also run in a browser (flutter run -d chrome).
        .layer(CorsLayer::very_permissive())
        .with_state(app)
}

pub fn now() -> i64 {
    Utc::now().timestamp_millis()
}

fn random() -> u64 {
    RandomState::new().build_hasher().finish()
}

// ---------- Middleware ----------

async fn log_request(State(app): State<App>, request: Request, next: Next) -> Response {
    let (method, uri, start) = (request.method().clone(), request.uri().clone(), Instant::now());
    let response = next.run(request).await;
    if app.log {
        let (clock, code) = (Local::now().format("%H:%M:%S"), response.status().as_u16());
        println!("{clock}  {code}  {:>5} ms  {method} {uri}", start.elapsed().as_millis());
    }
    response
}

/// Waits, then maybe fails, before the request does anything: a failed request never changed data.
async fn misbehave(State(app): State<App>, request: Request, next: Next) -> Response {
    if request.uri().path() != "/server/chaos" {
        let chaos = *app.chaos.lock().expect("chaos lock");
        if chaos.delay_ms > 0 {
            tokio::time::sleep(Duration::from_millis(chaos.delay_ms)).await;
        }
        if random() % 100 < chaos.fail_percent {
            return ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "chaos", "The server failed on purpose. Try again.")
                .into_response();
        }
    }
    next.run(request).await
}

// ---------- Server ----------

async fn home() -> Html<String> {
    let rows: String = ENDPOINTS
        .iter()
        .map(|(method, path, about)| {
            format!("<tr><td>{method}<td><code>{path}</code><td>{}", about.replace('<', "&lt;"))
        })
        .collect();
    Html(include_str!("home.html").replace("{{version}}", env!("CARGO_PKG_VERSION")).replace("{{rows}}", &rows))
}

async fn server(State(app): State<App>) -> Json<Value> {
    Json(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "startedAt": app.started_at,
        "chaos": *app.chaos.lock().expect("chaos lock"),
        "devices": app.live.devices(),
    }))
}

async fn set_chaos(State(app): State<App>, Body(chaos): Body<Chaos>) -> ApiResult<Json<Chaos>> {
    if chaos.delay_ms > 30_000 || chaos.fail_percent > 100 {
        return Err(ApiError::bad_request("delayMs goes up to 30000 and failPercent up to 100."));
    }
    *app.chaos.lock().expect("chaos lock") = chaos;
    Ok(Json(chaos))
}

async fn image(Path(file): Path<String>) -> ApiResult<Response> {
    let (_, bytes) =
        IMAGES.iter().find(|image| image.0 == file).ok_or_else(|| ApiError::not_found(format!("Image \"{file}\"")))?;
    Ok(([(header::CONTENT_TYPE, "image/png"), (header::CACHE_CONTROL, "max-age=86400")], *bytes).into_response())
}

async fn login(State(app): State<App>, Body(login): Body<Login>) -> ApiResult<Json<Value>> {
    let mut tries = app.tries.lock().expect("login lock");
    if let Some(until) = tries.1 {
        let left = until.saturating_duration_since(Instant::now()).as_secs();
        if left > 0 {
            return Err(locked(left));
        }
        *tries = (0, None);
    }
    if login.pin != app.pin {
        tries.0 += 1;
        if tries.0 >= MAX_TRIES {
            tries.1 = Some(Instant::now() + LOCK_FOR);
            return Err(locked(LOCK_FOR.as_secs()));
        }
        let left = MAX_TRIES - tries.0;
        let message = format!("Wrong PIN. {left} {} left.", if left == 1 { "try" } else { "tries" });
        return Err(ApiError::new(StatusCode::UNAUTHORIZED, "wrong_pin", message).with("triesLeft", left));
    }
    *tries = (0, None);
    let token = format!("{:016x}{:016x}", random(), random());
    app.tokens.lock().expect("tokens lock").insert(token.clone());
    Ok(Json(json!({ "token": token, "name": "Farouk", "role": "manager" })))
}

fn locked(seconds: u64) -> ApiError {
    ApiError::new(StatusCode::LOCKED, "locked", "Too many tries. Wait a little.").with("retryAfterSeconds", seconds)
}

fn require_manager(app: &App, headers: &HeaderMap) -> ApiResult<()> {
    let token = headers.get(header::AUTHORIZATION).and_then(|value| value.to_str().ok()?.strip_prefix("Bearer "));
    match token {
        Some(token) if app.tokens.lock().expect("tokens lock").contains(token) => Ok(()),
        _ => Err(ApiError::new(StatusCode::UNAUTHORIZED, "manager_only", "Sign in with the manager PIN first.")),
    }
}

// ---------- Staff and menu ----------

async fn staff(State(app): State<App>) -> ApiResult<Json<Vec<Staff>>> {
    Ok(Json(app.db().staff()?))
}

async fn shift(State(app): State<App>, Path(id): Path<String>) -> ApiResult<Json<Shift>> {
    Ok(Json(app.db().shift(&id, now())?))
}

async fn categories(State(app): State<App>) -> ApiResult<Json<Vec<Category>>> {
    Ok(Json(app.db().categories()?))
}

async fn dishes(State(app): State<App>, Query(query): Query<HashMap<String, String>>) -> ApiResult<Json<Vec<Dish>>> {
    let filter = |key: &str| query.get(key).map(String::as_str).filter(|text| !text.is_empty());
    Ok(Json(app.db().dishes(filter("category"), filter("search"))?))
}

async fn dish(State(app): State<App>, Path(id): Path<String>) -> ApiResult<Json<Dish>> {
    Ok(Json(app.db().dish(&id)?))
}

async fn set_available(
    State(app): State<App>,
    Path(id): Path<String>,
    Body(change): Body<SetAvailable>,
) -> ApiResult<Json<Dish>> {
    let dish = app.db().set_available(&id, change.available)?;
    app.live.send(json!({ "type": "dish.updated", "dish": dish }));
    Ok(Json(dish))
}

// ---------- Tables ----------

async fn tables(State(app): State<App>) -> ApiResult<Json<Vec<Table>>> {
    Ok(Json(app.db().tables(now())?))
}

async fn table(State(app): State<App>, Path(id): Path<String>) -> ApiResult<Json<Table>> {
    Ok(Json(app.db().table(&id, now())?))
}

async fn seat(
    State(app): State<App>,
    Path(id): Path<String>,
    Body(seat): Body<Seat>,
) -> ApiResult<(StatusCode, Json<Order>)> {
    let order = app.db().seat(&id, seat.guests, now())?;
    app.order_changed(&order)?;
    Ok((StatusCode::CREATED, Json(order)))
}

async fn new_round(State(app): State<App>, Path(id): Path<String>) -> ApiResult<(StatusCode, Json<Order>)> {
    let order = app.db().new_round(&id, now())?;
    app.order_changed(&order)?;
    Ok((StatusCode::CREATED, Json(order)))
}

async fn call(State(app): State<App>, Path(id): Path<String>, Body(call): Body<CallWaiter>) -> ApiResult<Json<Table>> {
    let table = app.db().call(&id, call.reason, now())?;
    app.live.send(json!({ "type": "table.updated", "table": table }));
    Ok(Json(table))
}

async fn answer_call(State(app): State<App>, Path(id): Path<String>) -> ApiResult<Json<Table>> {
    let table = app.db().answer_call(&id, now())?;
    app.live.send(json!({ "type": "table.updated", "table": table }));
    Ok(Json(table))
}

async fn bill(State(app): State<App>, Path(id): Path<String>) -> ApiResult<Json<Bill>> {
    Ok(Json(app.db().bill(&id, now())?))
}

async fn close_table(State(app): State<App>, Path(id): Path<String>) -> ApiResult<Json<Bill>> {
    let bill = app.db().close_table(&id, now())?;
    for order_id in &bill.order_ids {
        let order = app.db().order(*order_id, now())?;
        app.live.send(json!({ "type": "order.updated", "order": order }));
    }
    app.table_changed(&id)?;
    Ok(Json(bill))
}

// ---------- Orders ----------

fn order_id(text: &str) -> ApiResult<i64> {
    text.parse().map_err(|_| ApiError::not_found(format!("Order \"{text}\"")))
}

async fn orders(State(app): State<App>, Query(query): Query<HashMap<String, String>>) -> ApiResult<Json<Vec<Order>>> {
    let status = match query.get("status").filter(|text| !text.is_empty()) {
        Some(text) => {
            Some(OrderStatus::parse(text).ok_or_else(|| ApiError::bad_request(format!("Unknown status \"{text}\".")))?)
        }
        None => None,
    };
    Ok(Json(app.db().orders(status, query.get("table").map(String::as_str), now())?))
}

async fn order(State(app): State<App>, Path(id): Path<String>) -> ApiResult<Json<Order>> {
    Ok(Json(app.db().order(order_id(&id)?, now())?))
}

async fn set_lines(
    State(app): State<App>,
    Path(id): Path<String>,
    Body(change): Body<SetLines>,
) -> ApiResult<Json<Order>> {
    let order = app.db().set_lines(order_id(&id)?, change, now())?;
    app.order_changed(&order)?;
    Ok(Json(order))
}

async fn set_status(
    State(app): State<App>,
    Path(id): Path<String>,
    Body(change): Body<SetStatus>,
) -> ApiResult<Json<Order>> {
    let order = app.db().set_status(order_id(&id)?, change, now())?;
    app.order_changed(&order)?;
    Ok(Json(order))
}

async fn delete_draft(State(app): State<App>, Path(id): Path<String>) -> ApiResult<StatusCode> {
    let id = order_id(&id)?;
    let table = app.db().delete_draft(id, now())?;
    app.live.send(json!({ "type": "order.deleted", "orderId": id, "tableId": table }));
    app.table_changed(&table)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn void(
    State(app): State<App>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Body(body): Body<VoidOrder>,
) -> ApiResult<Json<Order>> {
    require_manager(&app, &headers)?;
    let order = app.db().void(order_id(&id)?, &body.reason, now())?;
    app.order_changed(&order)?;
    Ok(Json(order))
}

async fn report(State(app): State<App>, Path(range): Path<String>) -> ApiResult<Json<Report>> {
    Ok(Json(app.db().report(&range, now())?))
}
