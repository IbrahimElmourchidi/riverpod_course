use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use futures_util::StreamExt;
use http_body_util::BodyExt;
use restaurant_ops_server::{
    api::{AppState, ENDPOINTS, now, router},
    db::Db,
    models::Chaos,
    seed::HOUR,
};
use serde_json::{Value, json};
use tower::ServiceExt;

fn server_with(chaos: Chaos) -> Router {
    router(AppState::new(Db::in_memory(now()).unwrap(), "123456".into(), chaos, false))
}

fn server() -> Router {
    server_with(Chaos::default())
}

async fn send(app: &Router, method: &str, path: &str, body: Value, token: &str) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(path).header("content-type", "application/json");
    if !token.is_empty() {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    let body = if body.is_null() { Body::empty() } else { Body::from(body.to_string()) };
    let response = app.clone().oneshot(request.body(body).unwrap()).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

async fn ok(app: &Router, method: &str, path: &str, body: Value) -> Value {
    let (status, value) = send(app, method, path, body, "").await;
    assert!(status.is_success(), "{method} {path} answered {status}: {value}");
    value
}

async fn fails(app: &Router, method: &str, path: &str, body: Value, expected: u16, code: &str) -> Value {
    let (status, value) = send(app, method, path, body, "").await;
    assert_eq!((status.as_u16(), value["error"]["code"].as_str()), (expected, Some(code)), "{method} {path}: {value}");
    assert!(value["error"]["message"].as_str().is_some_and(|text| !text.is_empty()));
    value["error"].clone()
}

#[tokio::test]
async fn the_evening_matches_the_design() {
    let app = server();
    let tables = ok(&app, "GET", "/tables", Value::Null).await;
    let seen: Vec<(&str, &str, i64)> = tables
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t["id"].as_str().unwrap(), t["status"].as_str().unwrap(), t["total"].as_i64().unwrap()))
        .collect();
    assert_eq!(
        seen,
        [
            ("T01", "preparing", 130),
            ("T02", "calling", 0),
            ("T03", "pending", 70),
            ("T04", "creating", 65),
            ("T05", "ready", 105),
            ("T06", "served", 75),
            ("T07", "billRequested", 90),
            ("T08", "free", 0),
            ("T09", "served", 215),
            ("T10", "free", 0),
            ("T11", "served", 160),
            ("T12", "free", 0),
        ]
    );
    let orders = ok(&app, "GET", "/orders", Value::Null).await;
    assert_eq!(orders.as_array().unwrap().len(), 8);
    assert_eq!(orders.as_array().unwrap().iter().map(|o| o["total"].as_i64().unwrap()).sum::<i64>(), 910);
    assert!(orders.as_array().unwrap().iter().all(|o| o["late"] == false));
    assert_eq!(ok(&app, "GET", "/dishes", Value::Null).await.as_array().unwrap().len(), 12);
    assert_eq!(ok(&app, "GET", "/dishes?category=ful", Value::Null).await.as_array().unwrap().len(), 3);
    assert_eq!(ok(&app, "GET", "/dishes?search=TAHINI&category=ful", Value::Null).await.as_array().unwrap().len(), 1);
    assert_eq!(ok(&app, "GET", "/dishes?search=koshary", Value::Null).await, json!([]));
}

/// The numbers must not depend on the clock: check every hour of the day and its edges.
#[test]
fn reports_match_the_design_at_any_time_of_day() {
    let midnight = 1_798_000_000_000_i64 / HOUR * HOUR;
    for hour in 0..24 {
        for offset in [0, 1, 11 * 60_000, HOUR - 1] {
            let now = midnight + hour * HOUR + offset;
            let db = Db::in_memory(now).unwrap();
            let today = db.report("today", now).unwrap();
            assert_eq!(
                (today.sales, today.orders, today.guests, today.average),
                (4420, 34, 89, 130),
                "{hour}h +{offset}"
            );
            assert_eq!(today.change_percent, Some(12));
            let hours: Vec<i64> = today.chart.iter().map(|point| point.sales).collect();
            assert_eq!(hours, [280, 520, 610, 390, 240, 310, 560, 870, 640]);
            assert_eq!((today.top_dishes[0].name.as_str(), today.top_dishes[0].sold), ("Ful with Tahini", 28));
            assert_eq!(db.report("yesterday", now).unwrap().sales, 6180);
            let week = db.report("week", now).unwrap();
            assert_eq!((week.chart.len(), week.sales), (7, 4420 + 6180 + 5600 + 6820 + 7570 + 5350 + 5060));
            assert_eq!(week.change_percent, None, "the week before has only one day of sales");
        }
    }
}

#[test]
fn the_next_day_starts_empty() {
    let start = 1_798_000_000_000;
    let db = Db::in_memory(start).unwrap();
    let tomorrow = start + 24 * HOUR;
    assert_eq!(db.report("today", tomorrow).unwrap().sales, 0);
    assert_eq!(db.report("yesterday", tomorrow).unwrap().sales, 4420);
    assert!(db.order(1041, tomorrow).unwrap().late);
}

#[tokio::test]
async fn a_table_goes_from_calling_to_closed() {
    let app = server();
    let order = ok(&app, "POST", "/tables/T02/seat", json!({ "guests": 4 })).await;
    assert_eq!((order["id"].as_i64(), order["status"].as_str()), (Some(1043), Some("creating")));
    let table = ok(&app, "GET", "/tables/T02", Value::Null).await;
    assert_eq!((&table["status"], &table["call"]), (&json!("creating"), &Value::Null));
    fails(&app, "POST", "/tables/T02/seat", json!({ "guests": 2 }), 409, "table_busy").await;
    fails(&app, "PATCH", "/orders/1043", json!({ "status": "pending" }), 409, "empty_order").await;

    let lines = json!({ "lines": [
        { "dishId": "ful-with-tahini", "qty": 2, "extras": ["Extra tahini"], "note": "Less salt, please" },
        { "dishId": "ful-with-tomato", "qty": 1, "extras": ["No onion"] },
        { "dishId": "stuffed-tameya", "qty": 2 },
    ]});
    let order = ok(&app, "PUT", "/orders/1043/lines", lines).await;
    assert_eq!((order["total"].as_i64(), order["edited"].as_bool()), (Some(185), Some(false)));
    assert_eq!(order["lines"][0]["note"], "Less salt, please");

    ok(&app, "PATCH", "/orders/1043", json!({ "status": "pending" })).await;
    let again = ok(&app, "PATCH", "/orders/1043", json!({ "status": "pending" })).await;
    assert_eq!(again["version"], 3, "a second Send changes nothing");
    fails(&app, "PATCH", "/orders/1043", json!({ "status": "ready" }), 409, "wrong_status").await;

    let cooking = ok(&app, "PATCH", "/orders/1043", json!({ "status": "preparing", "chef": "tawfik" })).await;
    assert_eq!(cooking["chef"], "Tawfik");
    let undone = ok(&app, "PATCH", "/orders/1043", json!({ "status": "pending" })).await;
    assert_eq!((&undone["startedAt"], undone["sentAt"].is_string()), (&Value::Null, true));
    ok(&app, "PATCH", "/orders/1043", json!({ "status": "preparing" })).await;
    fails(&app, "PUT", "/orders/1043/lines", json!({ "lines": [] }), 409, "wrong_status").await;
    ok(&app, "PATCH", "/orders/1043", json!({ "status": "ready" })).await;
    fails(&app, "POST", "/tables/T02/close", Value::Null, 409, "not_served").await;
    ok(&app, "PATCH", "/orders/1043", json!({ "status": "served" })).await;

    let round = ok(&app, "POST", "/tables/T02/orders", Value::Null).await["id"].as_i64().unwrap();
    fails(&app, "POST", "/tables/T02/orders", Value::Null, 409, "draft_open").await;
    ok(&app, "PUT", &format!("/orders/{round}/lines"), json!({ "lines": [{ "dishId": "mint-tea", "qty": 4 }] })).await;
    for status in ["pending", "preparing", "ready", "served"] {
        ok(&app, "PATCH", &format!("/orders/{round}"), json!({ "status": status })).await;
    }

    ok(&app, "POST", "/tables/T02/call", json!({ "reason": "bill" })).await;
    assert_eq!(ok(&app, "GET", "/tables/T02", Value::Null).await["status"], "billRequested");
    assert_eq!(ok(&app, "GET", "/tables/T02/bill", Value::Null).await["total"], 245);
    let bill = ok(&app, "POST", "/tables/T02/close", Value::Null).await;
    assert!(bill["closedAt"].is_string());
    let table = ok(&app, "GET", "/tables/T02", Value::Null).await;
    assert_eq!((&table["status"], &table["guests"], &table["call"]), (&json!("free"), &Value::Null, &Value::Null));
    let report = ok(&app, "GET", "/reports/today", Value::Null).await;
    assert_eq!((report["sales"].as_i64(), report["orders"].as_i64()), (Some(4665), Some(36)));
}

#[tokio::test]
async fn edits_after_sending_are_marked_and_checked() {
    let app = server();
    let edit = |version: i64| json!({ "version": version, "lines": [{ "dishId": "ful-with-tomato", "qty": 3 }] });
    let order = ok(&app, "PUT", "/orders/1041/lines", edit(1)).await;
    assert_eq!((order["edited"].as_bool(), order["version"].as_i64()), (Some(true), Some(2)));
    let error = fails(&app, "PUT", "/orders/1041/lines", edit(1), 409, "changed_elsewhere").await;
    assert_eq!(error["version"], 2);
    fails(&app, "PUT", "/orders/1041/lines", json!({ "lines": [] }), 400, "bad_request").await;
}

#[tokio::test]
async fn a_sold_out_dish_stops_new_orders_only() {
    let app = server();
    assert_eq!(ok(&app, "PATCH", "/dishes/stuffed-tameya", json!({ "available": false })).await["available"], false);
    let add = json!({ "lines": [{ "dishId": "stuffed-tameya", "qty": 1 }] });
    let error = fails(&app, "PUT", "/orders/1042/lines", add, 409, "sold_out").await;
    assert_eq!(error["dishId"], "stuffed-tameya");
    // T05 already has it on the pass.
    ok(&app, "PATCH", "/orders/1039", json!({ "status": "served" })).await;
    // A draft that already holds the dish can't be sent.
    ok(&app, "PATCH", "/dishes/ful-with-tahini", json!({ "available": false })).await;
    fails(&app, "PATCH", "/orders/1042", json!({ "status": "pending" }), 409, "sold_out").await;
}

#[tokio::test]
async fn leaving_a_draft_or_a_call_frees_the_table() {
    let app = server();
    ok(&app, "DELETE", "/orders/1042", Value::Null).await;
    assert_eq!(ok(&app, "GET", "/tables/T04", Value::Null).await["status"], "free");
    fails(&app, "DELETE", "/orders/1041", Value::Null, 409, "wrong_status").await;
    let table = ok(&app, "DELETE", "/tables/T02/call", Value::Null).await;
    assert_eq!((&table["status"], &table["guests"]), (&json!("free"), &Value::Null));
    assert_eq!(ok(&app, "DELETE", "/tables/T07/call", Value::Null).await["status"], "served");
    fails(&app, "POST", "/tables/T08/call", json!({ "reason": "bill" }), 409, "nothing_to_bill").await;
    fails(&app, "POST", "/tables/T08/orders", Value::Null, 409, "table_free").await;
    fails(&app, "POST", "/tables/T99/orders", Value::Null, 404, "not_found").await;
}

#[tokio::test]
async fn only_the_manager_voids_and_five_wrong_pins_lock() {
    let app = server();
    let why = json!({ "reason": "Wrong table" });
    fails(&app, "POST", "/orders/1035/void", why.clone(), 401, "manager_only").await;
    let token = ok(&app, "POST", "/login", json!({ "pin": "123456" })).await["token"].as_str().unwrap().to_owned();
    assert_eq!(token.len(), 32);
    let (status, order) = send(&app, "POST", "/orders/1035/void", why, &token).await;
    assert_eq!((status, &order["status"]), (StatusCode::OK, &json!("voided")));
    assert_eq!(ok(&app, "GET", "/tables/T07", Value::Null).await["status"], "free");
    assert_eq!(ok(&app, "GET", "/reports/today", Value::Null).await["sales"], 4420);

    for left in (1..=4).rev() {
        let error = fails(&app, "POST", "/login", json!({ "pin": "000000" }), 401, "wrong_pin").await;
        assert_eq!(error["triesLeft"], left);
    }
    fails(&app, "POST", "/login", json!({ "pin": "000000" }), 423, "locked").await;
    fails(&app, "POST", "/login", json!({ "pin": "123456" }), 423, "locked").await;
}

#[tokio::test]
async fn chaos_fails_and_delays_on_purpose() {
    let app = server_with(Chaos { delay_ms: 0, fail_percent: 100 });
    fails(&app, "PATCH", "/orders/1041", json!({ "status": "preparing" }), 503, "chaos").await;
    ok(&app, "GET", "/health", Value::Null).await;
    ok(&app, "PUT", "/server/chaos", json!({ "delayMs": 150 })).await;
    let start = std::time::Instant::now();
    let order = ok(&app, "GET", "/orders/1041", Value::Null).await;
    assert!(start.elapsed().as_millis() >= 150);
    assert_eq!(order["status"], "pending", "the failed request changed nothing");
    fails(&app, "PUT", "/server/chaos", json!({ "failPercent": 101 }), 400, "bad_request").await;
}

#[tokio::test]
async fn every_error_has_the_same_shape() {
    let app = server();
    fails(&app, "GET", "/nothing", Value::Null, 404, "no_such_address").await;
    fails(&app, "POST", "/dishes", Value::Null, 405, "wrong_method").await;
    fails(&app, "GET", "/orders/abc", Value::Null, 404, "not_found").await;
    fails(&app, "GET", "/orders?status=cooking", Value::Null, 400, "bad_request").await;
    fails(&app, "POST", "/tables/T08/seat", json!({ "guests": "four" }), 400, "bad_request").await;
    fails(&app, "POST", "/tables/T08/seat", json!({ "guests": 0 }), 400, "bad_request").await;
}

#[tokio::test]
async fn phones_hear_about_changes() {
    let app = server();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let served = app.clone();
    tokio::spawn(async move { axum::serve(listener, served).await.unwrap() });

    let (mut socket, _) =
        tokio_tungstenite::connect_async(format!("ws://{address}/ws?name=Omar&role=waiter")).await.unwrap();
    let mut next = async |wanted: &str| loop {
        let message =
            tokio::time::timeout(std::time::Duration::from_secs(5), socket.next()).await.unwrap().unwrap().unwrap();
        if let Ok(text) = message.to_text()
            && let Ok(event) = serde_json::from_str::<Value>(text)
            && event["type"] == wanted
        {
            return event;
        }
    };
    next("hello").await;
    let devices = ok(&app, "GET", "/server", Value::Null).await["devices"].clone();
    assert_eq!((&devices[0]["name"], &devices[0]["online"]), (&json!("Omar"), &json!(true)));

    ok(&app, "PATCH", "/orders/1041", json!({ "status": "preparing" })).await;
    assert_eq!(next("order.updated").await["order"]["status"], "preparing");
    assert_eq!(next("table.updated").await["table"]["status"], "preparing");
    ok(&app, "PATCH", "/dishes/hibiscus-cooler", json!({ "available": false })).await;
    assert_eq!(next("dish.updated").await["dish"]["available"], false);

    drop(socket);
    for _ in 0..50 {
        if ok(&app, "GET", "/server", Value::Null).await["devices"][0]["online"] == false {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("the closed phone still shows as online");
}

#[tokio::test]
async fn the_docs_list_every_address_and_nothing_else() {
    let app = server();
    let docs = include_str!("../docs/README.md");
    for (method, path, _) in ENDPOINTS {
        assert!(docs.contains(&format!("\n| `{method}` | [`{path}`](#")), "the list misses {method} {path}");
        assert!(docs.contains(&format!("\n`{method} {path}`\n")), "no section explains {method} {path}");
        let real = path.replace("{range}", "today").replace("{file}", "mint-tea.png").replace("{id}", "x");
        let (_, value) = send(&app, method, &real, Value::Null, "").await;
        let code = value["error"]["code"].as_str().unwrap_or("");
        assert!(!["no_such_address", "wrong_method"].contains(&code), "{method} {path} has no handler");
    }
    assert_eq!(docs.matches("` | [`/").count(), ENDPOINTS.len(), "the list has an address the server doesn't have");
}

#[test]
fn the_database_survives_a_restart() {
    let path = std::env::temp_dir().join(format!("restaurant-ops-test-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let start = now();
    let (mut db, is_new) = Db::open(&path, start).unwrap();
    assert!(is_new);
    db.seat("T08", 2, start).unwrap();
    drop(db);
    let (db, is_new) = Db::open(&path, start + 1000).unwrap();
    assert!(!is_new);
    assert_eq!(db.table("T08", start + 1000).unwrap().order_ids, [1043]);
    assert!(Db::is_ours(&path));
    drop(db);
    std::fs::remove_file(&path).unwrap();
}
