//! The evening every fresh database starts with. The numbers match the app's design:
//! 8 open orders, 9 of 12 tables busy, 34 orders closed today for EGP 4,420.
//! All times are relative to the moment of seeding.

use rusqlite::{Connection, params};
use serde_json::json;

pub const HOUR: i64 = 3_600_000;
pub const DAY: i64 = 24 * HOUR;
const MIN: i64 = 60_000;

const CATEGORIES: [(&str, &str, &[&str]); 4] = [
    ("ful", "Ful", &["Extra tahini", "No onion", "No cumin", "Extra bread"]),
    ("tameya", "Ta'meya", &["Extra salad", "Extra tahini", "Extra bread"]),
    ("sides", "Sides", &["Extra bread", "No onion"]),
    ("drinks", "Drinks", &["No sugar", "Less ice"]),
];

const DISHES: [(&str, &str, &str, i64, &str); 12] = [
    ("ful-with-tahini", "Ful with Tahini", "Tahini, cumin, olive oil", 35, "ful"),
    ("ful-with-tomato", "Ful with Tomato", "Tomato, onion, lemon", 35, "ful"),
    ("alexandrian-ful", "Alexandrian Ful", "Pepper, tomato, chili", 45, "ful"),
    ("tameya-with-salad", "Ta'meya with Salad", "Four pieces, green salad", 30, "tameya"),
    ("stuffed-tameya", "Stuffed Ta'meya", "Onion and chili filling", 40, "tameya"),
    ("tameya-sandwich", "Ta'meya Sandwich", "Baladi bread, salad, tahini", 25, "tameya"),
    ("fried-eggplant", "Fried Eggplant", "Garlic and vinegar", 30, "sides"),
    ("baladi-salad", "Baladi Salad", "Tomato, cucumber, parsley", 25, "sides"),
    ("pickles-plate", "Pickles Plate", "Turnip, carrot, lemon", 15, "sides"),
    ("mint-tea", "Mint Tea", "Fresh mint", 15, "drinks"),
    ("hibiscus-cooler", "Hibiscus Cooler", "Cold karkadeh", 25, "drinks"),
    ("lemon-mint", "Lemon Mint", "Fresh lemon, mint, ice", 30, "drinks"),
];

const STAFF: [(&str, &str, &str); 5] = [
    ("omar", "Omar", "waiter"),
    ("mona", "Mona", "waiter"),
    ("tawfik", "Tawfik", "chef"),
    ("hassan", "Hassan", "chef"),
    ("farouk", "Farouk", "manager"),
];

/// (id, seats). T01–T08 are the hall, the rest is the terrace.
const TABLES: [(&str, i64); 12] = [
    ("T01", 4),
    ("T02", 4),
    ("T03", 2),
    ("T04", 4),
    ("T05", 4),
    ("T06", 2),
    ("T07", 2),
    ("T08", 4),
    ("T09", 6),
    ("T10", 2),
    ("T11", 4),
    ("T12", 6),
];

struct Open {
    id: i64,
    table: &'static str,
    guests: i64,
    status: &'static str,
    chef: Option<&'static str>,
    /// Minutes ago: created, sent, started, ready, served.
    ago: [Option<i64>; 5],
    /// (dish, qty, extras, note)
    lines: &'static [(&'static str, i64, &'static [&'static str], &'static str)],
}

const OPEN: [Open; 8] = [
    Open {
        id: 1035,
        table: "T07",
        guests: 2,
        status: "served",
        chef: Some("hassan"),
        ago: [Some(48), Some(47), Some(44), Some(32), Some(31)],
        lines: &[("ful-with-tomato", 1, &[], ""), ("tameya-sandwich", 1, &[], ""), ("mint-tea", 2, &[], "")],
    },
    Open {
        id: 1036,
        table: "T09",
        guests: 5,
        status: "served",
        chef: Some("tawfik"),
        ago: [Some(35), Some(33), Some(30), Some(13), Some(12)],
        lines: &[
            ("ful-with-tahini", 2, &[], ""),
            ("stuffed-tameya", 2, &[], ""),
            ("baladi-salad", 1, &[], ""),
            ("pickles-plate", 1, &[], ""),
            ("hibiscus-cooler", 1, &["Less ice"], ""),
        ],
    },
    Open {
        id: 1037,
        table: "T11",
        guests: 4,
        status: "served",
        chef: Some("hassan"),
        ago: [Some(30), Some(29), Some(25), Some(9), Some(8)],
        lines: &[("alexandrian-ful", 2, &[], ""), ("tameya-with-salad", 1, &[], ""), ("stuffed-tameya", 1, &[], "")],
    },
    Open {
        id: 1038,
        table: "T06",
        guests: 2,
        status: "served",
        chef: Some("tawfik"),
        ago: [Some(43), Some(42), Some(39), Some(27), Some(26)],
        lines: &[("alexandrian-ful", 1, &[], ""), ("mint-tea", 2, &["No sugar"], "")],
    },
    Open {
        id: 1039,
        table: "T05",
        guests: 3,
        status: "ready",
        chef: Some("hassan"),
        ago: [Some(17), Some(16), Some(12), Some(1), None],
        lines: &[("stuffed-tameya", 2, &[], ""), ("baladi-salad", 1, &["No onion"], "")],
    },
    Open {
        id: 1040,
        table: "T01",
        guests: 4,
        status: "preparing",
        chef: Some("tawfik"),
        ago: [Some(11), Some(10), Some(1), None, None],
        lines: &[("ful-with-tahini", 2, &[], ""), ("tameya-with-salad", 2, &["Extra salad"], "")],
    },
    Open {
        id: 1041,
        table: "T03",
        guests: 2,
        status: "pending",
        chef: None,
        ago: [Some(8), Some(6), None, None, None],
        lines: &[("ful-with-tomato", 2, &[], "")],
    },
    Open {
        id: 1042,
        table: "T04",
        guests: 3,
        status: "creating",
        chef: None,
        ago: [Some(3), None, None, None, None],
        lines: &[("ful-with-tahini", 1, &[], ""), ("tameya-with-salad", 1, &[], "")],
    },
];

const CLOSED: &str = include_str!("../seed/closed_orders.txt");

fn price(dish: &str) -> (&'static str, i64) {
    let row = DISHES.iter().find(|row| row.0 == dish).expect("seed names a known dish");
    (row.1, row.3)
}

fn waiter_of(table: &str) -> &'static str {
    if table <= "T06" { "omar" } else { "mona" }
}

pub fn fill(db: &Connection, now: i64) -> rusqlite::Result<()> {
    let this_hour = now - now.rem_euclid(HOUR);
    db.execute("INSERT INTO meta VALUES ('day_start', ?1), ('seeded_at', ?2)", params![this_hour - 8 * HOUR, now])?;

    for (sort, (id, name, _)) in CATEGORIES.iter().enumerate() {
        db.execute("INSERT INTO categories VALUES (?1, ?2, ?3)", params![id, name, sort as i64])?;
    }
    for (sort, (id, name, note, price, category)) in DISHES.iter().enumerate() {
        let extras = CATEGORIES.iter().find(|row| row.0 == *category).expect("known category").2;
        db.execute(
            "INSERT INTO dishes VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7)",
            params![id, name, note, price, category, json!(extras).to_string(), sort as i64],
        )?;
    }
    for (id, name, role) in STAFF {
        db.execute("INSERT INTO staff VALUES (?1, ?2, ?3)", params![id, name, role])?;
    }
    for (id, seats) in TABLES {
        let area = if id <= "T08" { "Hall" } else { "Terrace" };
        db.execute(
            "INSERT INTO tables (id, area, seats, waiter_id) VALUES (?1, ?2, ?3, ?4)",
            params![id, area, seats, waiter_of(id)],
        )?;
    }

    closed_orders(db, now, this_hour)?;

    let mut insert_line = db.prepare("INSERT INTO order_lines VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)")?;
    for order in OPEN {
        let at = |minutes: Option<i64>| minutes.map(|m| now - m * MIN);
        db.execute(
            "INSERT INTO orders (id, table_id, waiter_id, chef_id, guests, status, created_at, sent_at, started_at, ready_at, served_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                order.id, order.table, waiter_of(order.table), order.chef, order.guests, order.status,
                at(order.ago[0]), at(order.ago[1]), at(order.ago[2]), at(order.ago[3]), at(order.ago[4])
            ],
        )?;
        for (n, (dish, qty, extras, note)) in order.lines.iter().enumerate() {
            let (name, price) = price(dish);
            insert_line.execute(params![
                order.id,
                n as i64,
                dish,
                name,
                qty,
                price,
                json!(extras).to_string(),
                note
            ])?;
        }
        db.execute(
            "UPDATE tables SET guests = ?2, seated_at = ?3 WHERE id = ?1",
            params![order.table, order.guests, now - (order.ago[0].unwrap_or(0) + 2) * MIN],
        )?;
    }
    db.execute(
        "UPDATE tables SET guests = 4, seated_at = ?1, call_reason = 'help', called_at = ?2 WHERE id = 'T02'",
        params![now - 2 * MIN, now],
    )?;
    db.execute("UPDATE tables SET call_reason = 'bill', called_at = ?1 WHERE id = 'T07'", params![now - 4 * MIN])?;
    Ok(())
}

/// Tonight's 34 closed orders and the 7 days before, so the reports have something to show.
fn closed_orders(db: &Connection, now: i64, this_hour: i64) -> rusqlite::Result<()> {
    let mut rows: Vec<(i64, Vec<&str>)> = Vec::new();
    for line in CLOSED.lines().filter(|line| !line.starts_with('#')) {
        let cells: Vec<&str> = line.split('|').collect();
        let [day, hour, fraction] =
            [cells[0], cells[1], cells[2]].map(|c| c.parse::<f64>().expect("a number in the seed"));
        // Orders of the current hour must already be closed, so they share the minutes gone by.
        let span = if hour == 0.0 { now - this_hour } else { HOUR };
        let closed_at = this_hour + hour as i64 * HOUR + (span as f64 * fraction) as i64 - day as i64 * DAY;
        rows.push((closed_at, cells));
    }
    rows.sort_by_key(|row| row.0);

    let mut insert_order = db.prepare(
        "INSERT INTO orders (id, table_id, waiter_id, chef_id, guests, status, created_at, sent_at, started_at, ready_at, served_at, closed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 'closed', ?6, ?7, ?8, ?9, ?10, ?11)",
    )?;
    let mut insert_line = db.prepare("INSERT INTO order_lines VALUES (?1, ?2, ?3, ?4, ?5, ?6, '[]', '')")?;
    let first_id = 1035 - rows.len() as i64; // tonight's last closed order is #1034
    for (n, (closed_at, cells)) in rows.iter().enumerate() {
        let id = first_id + n as i64;
        let guests: i64 = cells[3].parse().expect("guests in the seed");
        let chef = if n % 2 == 0 { "tawfik" } else { "hassan" };
        let before = |minutes: i64| closed_at - minutes * MIN;
        insert_order.execute(params![
            id,
            cells[4],
            waiter_of(cells[4]),
            chef,
            guests,
            before(48),
            before(46),
            before(42),
            before(29),
            before(27),
            closed_at
        ])?;
        for (k, item) in cells[5].split(',').enumerate() {
            let (dish, qty) = item.split_once(':').expect("dish:qty in the seed");
            let (name, price) = price(dish);
            insert_line.execute(params![
                id,
                k as i64,
                dish,
                name,
                qty.parse::<i64>().expect("qty in the seed"),
                price
            ])?;
        }
    }
    Ok(())
}
