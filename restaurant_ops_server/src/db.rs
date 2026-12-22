//! Everything that touches SQLite. One connection behind a lock is plenty here:
//! a restaurant sends a few requests per second and each query takes microseconds.

use std::path::Path;

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    error::{ApiError, ApiResult},
    models::*,
    seed::{self, DAY, HOUR},
};

/// The kitchen target. After this a waiting order is `late`.
pub const LATE_AFTER_MS: i64 = 25 * 60_000;

const SCHEMA: &str = "
CREATE TABLE meta (key TEXT PRIMARY KEY, value INTEGER NOT NULL);
CREATE TABLE categories (id TEXT PRIMARY KEY, name TEXT NOT NULL, sort INTEGER NOT NULL);
CREATE TABLE dishes (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, note TEXT NOT NULL, price INTEGER NOT NULL,
  category_id TEXT NOT NULL REFERENCES categories(id), extras TEXT NOT NULL,
  available INTEGER NOT NULL, sort INTEGER NOT NULL);
CREATE TABLE staff (id TEXT PRIMARY KEY, name TEXT NOT NULL, role TEXT NOT NULL);
CREATE TABLE tables (
  id TEXT PRIMARY KEY, area TEXT NOT NULL, seats INTEGER NOT NULL,
  waiter_id TEXT NOT NULL REFERENCES staff(id),
  guests INTEGER, seated_at INTEGER, call_reason TEXT, called_at INTEGER);
CREATE TABLE orders (
  id INTEGER PRIMARY KEY AUTOINCREMENT, table_id TEXT NOT NULL REFERENCES tables(id),
  waiter_id TEXT NOT NULL REFERENCES staff(id), chef_id TEXT REFERENCES staff(id),
  guests INTEGER NOT NULL, status TEXT NOT NULL,
  version INTEGER NOT NULL DEFAULT 1, edited INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL, sent_at INTEGER, started_at INTEGER, ready_at INTEGER,
  served_at INTEGER, closed_at INTEGER, void_reason TEXT);
CREATE INDEX orders_by_table ON orders(table_id, status);
CREATE INDEX orders_by_close ON orders(closed_at);
CREATE TABLE order_lines (
  order_id INTEGER NOT NULL REFERENCES orders(id) ON DELETE CASCADE, position INTEGER NOT NULL,
  dish_id TEXT NOT NULL REFERENCES dishes(id), name TEXT NOT NULL, qty INTEGER NOT NULL,
  unit_price INTEGER NOT NULL, extras TEXT NOT NULL, note TEXT NOT NULL,
  PRIMARY KEY (order_id, position));
PRAGMA user_version = 1;
";

pub struct Db {
    connection: Connection,
}

fn time(ms: i64) -> Time {
    DateTime::<Utc>::from_timestamp_millis(ms).unwrap_or_default()
}

fn list(json: String) -> Vec<String> {
    serde_json::from_str(&json).unwrap_or_default()
}

impl Db {
    /// Opens the file, or creates and fills it. Returns `true` when it is new.
    pub fn open(path: &Path, now: i64) -> rusqlite::Result<(Self, bool)> {
        Self::prepare(Connection::open(path)?, now)
    }

    /// Checked before `--reset` deletes a file the user named with `--db`.
    pub fn is_ours(path: &Path) -> bool {
        Connection::open(path).is_ok_and(|connection| {
            connection.query_row("SELECT count(*) FROM meta WHERE key = 'day_start'", [], |row| row.get(0)) == Ok(1)
        })
    }

    pub fn in_memory(now: i64) -> rusqlite::Result<Self> {
        Ok(Self::prepare(Connection::open_in_memory()?, now)?.0)
    }

    fn prepare(mut connection: Connection, now: i64) -> rusqlite::Result<(Self, bool)> {
        connection.pragma_update(None, "foreign_keys", true)?;
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        let is_new = version == 0;
        if is_new {
            // All or nothing: a half-written file would look valid on the next start.
            let tx = connection.transaction()?;
            tx.execute_batch(SCHEMA)?;
            seed::fill(&tx, now)?;
            tx.commit()?;
        }
        Ok((Self { connection }, is_new))
    }

    fn meta(&self, key: &str) -> rusqlite::Result<i64> {
        self.connection.query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| row.get(0))
    }

    pub fn seeded_at(&self) -> rusqlite::Result<i64> {
        self.meta("seeded_at")
    }

    /// A working day is 24 hours from the first hour of the seeded evening, so the reports
    /// make sense at any time of day and in any time zone.
    fn day_start(&self, now: i64) -> rusqlite::Result<i64> {
        let first = self.meta("day_start")?;
        Ok(first + (now - first).div_euclid(DAY) * DAY)
    }

    // ---------- Menu and staff ----------

    pub fn categories(&self) -> ApiResult<Vec<Category>> {
        let mut query = self.connection.prepare_cached("SELECT id, name FROM categories ORDER BY sort")?;
        let rows = query.query_map([], |row| Ok(Category { id: row.get(0)?, name: row.get(1)? }))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn dishes(&self, category: Option<&str>, search: Option<&str>) -> ApiResult<Vec<Dish>> {
        let mut query = self.connection.prepare_cached(
            "SELECT id, category_id, name, note, price, extras, available FROM dishes
             WHERE (?1 IS NULL OR category_id = ?1) AND (?2 IS NULL OR instr(lower(name || ' ' || note), lower(?2)) > 0)
             ORDER BY sort",
        )?;
        let rows = query.query_map(params![category, search.map(str::trim)], Self::read_dish)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn dish(&self, id: &str) -> ApiResult<Dish> {
        let mut query = self
            .connection
            .prepare_cached("SELECT id, category_id, name, note, price, extras, available FROM dishes WHERE id = ?1")?;
        query.query_row([id], Self::read_dish).optional()?.ok_or_else(|| ApiError::not_found(format!("Dish \"{id}\"")))
    }

    fn read_dish(row: &Row) -> rusqlite::Result<Dish> {
        let id: String = row.get(0)?;
        Ok(Dish {
            image: format!("/images/{id}.png"),
            id,
            category_id: row.get(1)?,
            name: row.get(2)?,
            note: row.get(3)?,
            price: row.get(4)?,
            extras: list(row.get(5)?),
            available: row.get(6)?,
        })
    }

    pub fn set_available(&self, id: &str, available: bool) -> ApiResult<Dish> {
        self.connection.execute("UPDATE dishes SET available = ?2 WHERE id = ?1", params![id, available])?;
        self.dish(id)
    }

    pub fn staff(&self) -> ApiResult<Vec<Staff>> {
        let mut query = self.connection.prepare_cached("SELECT id, name, role FROM staff ORDER BY rowid")?;
        let rows = query.query_map([], |row| Ok(Staff { id: row.get(0)?, name: row.get(1)?, role: row.get(2)? }))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn shift(&self, staff_id: &str, now: i64) -> ApiResult<Shift> {
        let name: String = self
            .connection
            .query_row("SELECT name FROM staff WHERE id = ?1 AND role = 'waiter'", [staff_id], |row| row.get(0))
            .optional()?
            .ok_or_else(|| ApiError::not_found(format!("Waiter \"{staff_id}\"")))?;
        let start = self.day_start(now)?;
        let (orders, guests, sales) = self.connection.query_row(
            "SELECT count(*), coalesce(sum(guests), 0),
                    coalesce(sum((SELECT sum(qty * unit_price) FROM order_lines WHERE order_id = orders.id)), 0)
             FROM orders WHERE waiter_id = ?1 AND status = 'closed' AND closed_at >= ?2",
            params![staff_id, start],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        let mut query = self.connection.prepare_cached(
            "SELECT DISTINCT table_id FROM orders WHERE waiter_id = ?1 AND status NOT IN ('closed', 'voided') ORDER BY table_id",
        )?;
        let open_tables = query.query_map([staff_id], |row| row.get(0))?.collect::<Result<_, _>>()?;
        Ok(Shift { staff_id: staff_id.into(), name, orders, guests, sales, open_tables })
    }

    // ---------- Tables ----------

    pub fn tables(&self, now: i64) -> ApiResult<Vec<Table>> {
        let mut query = self.connection.prepare_cached("SELECT id FROM tables ORDER BY id")?;
        let ids: Vec<String> = query.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?;
        ids.iter().map(|id| self.table(id, now)).collect()
    }

    pub fn table(&self, id: &str, now: i64) -> ApiResult<Table> {
        let orders = self.open_orders(id, now)?;
        let has = |status| orders.iter().any(|order: &Order| order.status == status);
        let mut query = self.connection.prepare_cached(
            "SELECT t.id, area, seats, s.name, guests, seated_at, call_reason, called_at
             FROM tables t JOIN staff s ON s.id = t.waiter_id WHERE t.id = ?1",
        )?;
        query
            .query_row([id], |row| {
                let reason: Option<String> = row.get(6)?;
                let call = match (reason.as_deref(), row.get::<_, Option<i64>>(7)?) {
                    (Some("bill"), Some(at)) => Some(Call { reason: CallReason::Bill, at: time(at) }),
                    (Some(_), Some(at)) => Some(Call { reason: CallReason::Help, at: time(at) }),
                    _ => None,
                };
                let status = match call.as_ref().map(|call| call.reason) {
                    Some(CallReason::Help) => TableStatus::Calling,
                    Some(CallReason::Bill) => TableStatus::BillRequested,
                    None if has(OrderStatus::Ready) => TableStatus::Ready,
                    None if has(OrderStatus::Preparing) => TableStatus::Preparing,
                    None if has(OrderStatus::Pending) => TableStatus::Pending,
                    None if has(OrderStatus::Creating) => TableStatus::Creating,
                    None if has(OrderStatus::Served) => TableStatus::Served,
                    None => TableStatus::Free,
                };
                Ok(Table {
                    id: row.get(0)?,
                    area: row.get(1)?,
                    seats: row.get(2)?,
                    waiter: row.get(3)?,
                    status,
                    late: orders.iter().any(|order| order.late),
                    guests: row.get(4)?,
                    seated_at: row.get::<_, Option<i64>>(5)?.map(time),
                    call,
                    total: orders.iter().map(|order| order.total).sum(),
                    order_ids: orders.iter().map(|order| order.id).collect(),
                })
            })
            .optional()?
            .ok_or_else(|| ApiError::not_found(format!("Table \"{id}\"")))
    }

    fn open_orders(&self, table: &str, now: i64) -> ApiResult<Vec<Order>> {
        self.orders(None, Some(table), now)
    }

    /// Seats guests at a table with no orders and opens a draft for them.
    pub fn seat(&mut self, table: &str, guests: i64, now: i64) -> ApiResult<Order> {
        if !(1..=20).contains(&guests) {
            return Err(ApiError::bad_request("guests must be between 1 and 20."));
        }
        if !self.table(table, now)?.order_ids.is_empty() {
            return Err(ApiError::conflict("table_busy", format!("Table {table} is already taken.")));
        }
        let tx = self.connection.transaction()?;
        tx.execute(
            "UPDATE tables SET guests = ?2, seated_at = coalesce(seated_at, ?3), call_reason = NULL, called_at = NULL WHERE id = ?1",
            params![table, guests, now],
        )?;
        let id = Self::insert_order(&tx, table, guests, now)?;
        tx.commit()?;
        self.order(id, now)
    }

    /// Another round for guests who already ordered.
    pub fn new_round(&mut self, table: &str, now: i64) -> ApiResult<Order> {
        let orders = self.open_orders(table, now)?;
        let Some(first) = orders.first() else {
            self.table(table, now)?;
            return Err(ApiError::conflict("table_free", format!("Seat guests at table {table} first.")));
        };
        if let Some(draft) = orders.iter().find(|order| order.status == OrderStatus::Creating) {
            return Err(ApiError::conflict("draft_open", format!("Order #{} is still being created.", draft.id))
                .with("orderId", draft.id));
        }
        let id = Self::insert_order(&self.connection, table, first.guests, now)?;
        self.order(id, now)
    }

    fn insert_order(db: &Connection, table: &str, guests: i64, now: i64) -> rusqlite::Result<i64> {
        db.execute(
            "INSERT INTO orders (table_id, waiter_id, guests, status, created_at)
             SELECT id, waiter_id, ?2, 'creating', ?3 FROM tables WHERE id = ?1",
            params![table, guests, now],
        )?;
        Ok(db.last_insert_rowid())
    }

    pub fn call(&self, table: &str, reason: CallReason, now: i64) -> ApiResult<Table> {
        let current = self.table(table, now)?;
        if reason == CallReason::Bill && current.order_ids.is_empty() {
            return Err(ApiError::conflict("nothing_to_bill", format!("Table {table} has no orders yet.")));
        }
        self.connection.execute(
            "UPDATE tables SET call_reason = ?2, called_at = ?3 WHERE id = ?1",
            params![table, reason.as_str(), now],
        )?;
        self.table(table, now)
    }

    pub fn answer_call(&self, table: &str, now: i64) -> ApiResult<Table> {
        self.connection.execute("UPDATE tables SET call_reason = NULL, called_at = NULL WHERE id = ?1", [table])?;
        self.free_if_empty(table)?;
        self.table(table, now)
    }

    fn free_if_empty(&self, table: &str) -> rusqlite::Result<()> {
        self.connection.execute(
            "UPDATE tables SET guests = NULL, seated_at = NULL, call_reason = NULL, called_at = NULL
             WHERE id = ?1 AND NOT EXISTS
               (SELECT 1 FROM orders WHERE table_id = ?1 AND status NOT IN ('closed', 'voided'))",
            [table],
        )?;
        Ok(())
    }

    pub fn bill(&self, table: &str, now: i64) -> ApiResult<Bill> {
        let current = self.table(table, now)?;
        let orders: Vec<Order> =
            self.open_orders(table, now)?.into_iter().filter(|order| order.status != OrderStatus::Creating).collect();
        if orders.is_empty() {
            return Err(ApiError::conflict("nothing_to_bill", format!("Table {table} has no orders yet.")));
        }
        Ok(Bill {
            table_id: current.id,
            guests: current.guests.unwrap_or(orders[0].guests),
            waiter: current.waiter,
            order_ids: orders.iter().map(|order| order.id).collect(),
            total: orders.iter().map(|order| order.total).sum(),
            lines: orders.into_iter().flat_map(|order| order.lines).collect(),
            closed_at: None,
        })
    }

    pub fn close_table(&mut self, table: &str, now: i64) -> ApiResult<Bill> {
        if let Some(order) = self.open_orders(table, now)?.iter().find(|order| order.status != OrderStatus::Served) {
            return Err(ApiError::conflict(
                "not_served",
                format!("Order #{} is {}. Serve it first.", order.id, order.status.as_str()),
            )
            .with("orderId", order.id));
        }
        let mut bill = self.bill(table, now)?;
        self.connection.execute(
            "UPDATE orders SET status = 'closed', closed_at = ?2, version = version + 1 WHERE table_id = ?1 AND status = 'served'",
            params![table, now],
        )?;
        self.free_if_empty(table)?;
        bill.closed_at = Some(time(now));
        Ok(bill)
    }

    // ---------- Orders ----------

    /// Open orders, oldest first. `status` can also ask for `closed` or `voided`.
    pub fn orders(&self, status: Option<OrderStatus>, table: Option<&str>, now: i64) -> ApiResult<Vec<Order>> {
        let mut query = self.connection.prepare_cached(
            "SELECT id FROM orders
             WHERE (?1 IS NOT NULL AND status = ?1 OR ?1 IS NULL AND status NOT IN ('closed', 'voided'))
               AND (?2 IS NULL OR table_id = ?2)
             ORDER BY coalesce(sent_at, created_at), id",
        )?;
        let ids: Vec<i64> = query
            .query_map(params![status.map(OrderStatus::as_str), table], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        ids.into_iter().map(|id| self.order(id, now)).collect()
    }

    pub fn order(&self, id: i64, now: i64) -> ApiResult<Order> {
        let mut query = self.connection.prepare_cached(
            "SELECT dish_id, name, qty, unit_price, extras, note FROM order_lines WHERE order_id = ?1 ORDER BY position",
        )?;
        let lines: Vec<OrderLine> = query
            .query_map([id], |row| {
                let (qty, unit_price): (i64, i64) = (row.get(2)?, row.get(3)?);
                Ok(OrderLine {
                    dish_id: row.get(0)?,
                    name: row.get(1)?,
                    qty,
                    unit_price,
                    total: qty * unit_price,
                    extras: list(row.get(4)?),
                    note: row.get(5)?,
                })
            })?
            .collect::<Result<_, _>>()?;

        let mut query = self.connection.prepare_cached(
            "SELECT o.id, table_id, w.name, c.name, guests, status, version, edited,
                    created_at, sent_at, started_at, ready_at, served_at, closed_at
             FROM orders o JOIN staff w ON w.id = o.waiter_id LEFT JOIN staff c ON c.id = o.chef_id WHERE o.id = ?1",
        )?;
        query
            .query_row([id], |row| {
                let status = OrderStatus::parse(&row.get::<_, String>(5)?).ok_or(rusqlite::Error::InvalidQuery)?;
                let sent_at: Option<i64> = row.get(9)?;
                let waiting = matches!(status, OrderStatus::Pending | OrderStatus::Preparing);
                let at = |index| row.get::<_, Option<i64>>(index).map(|ms| ms.map(time));
                Ok(Order {
                    id: row.get(0)?,
                    table_id: row.get(1)?,
                    waiter: row.get(2)?,
                    chef: row.get(3)?,
                    guests: row.get(4)?,
                    status,
                    late: waiting && sent_at.is_some_and(|sent| now - sent > LATE_AFTER_MS),
                    version: row.get(6)?,
                    edited: row.get(7)?,
                    total: lines.iter().map(|line| line.total).sum(),
                    lines,
                    created_at: time(row.get(8)?),
                    sent_at: at(9)?,
                    started_at: at(10)?,
                    ready_at: at(11)?,
                    served_at: at(12)?,
                    closed_at: at(13)?,
                })
            })
            .optional()?
            .ok_or_else(|| ApiError::not_found(format!("Order #{id}")))
    }

    /// Replaces the lines of a draft, or of an order the kitchen hasn't started.
    pub fn set_lines(&mut self, id: i64, change: SetLines, now: i64) -> ApiResult<Order> {
        let order = self.order(id, now)?;
        if !matches!(order.status, OrderStatus::Creating | OrderStatus::Pending) {
            return Err(ApiError::conflict(
                "wrong_status",
                format!("Order #{id} is {}. Add a new round instead.", order.status.as_str()),
            ));
        }
        if change.version.is_some_and(|version| version != order.version) {
            return Err(ApiError::conflict("changed_elsewhere", format!("Order #{id} changed on another phone."))
                .with("version", order.version));
        }
        if change.lines.is_empty() && order.status == OrderStatus::Pending {
            return Err(ApiError::bad_request("A sent order needs at least one line."));
        }
        let mut lines = Vec::with_capacity(change.lines.len());
        for line in change.lines {
            if !(1..=99).contains(&line.qty) {
                return Err(ApiError::bad_request("qty must be between 1 and 99."));
            }
            let dish = self.dish(&line.dish_id)?;
            if !dish.available && !order.lines.iter().any(|old| old.dish_id == dish.id) {
                return Err(sold_out(&dish.id, &dish.name));
            }
            lines.push((dish, line));
        }

        let tx = self.connection.transaction()?;
        tx.execute("DELETE FROM order_lines WHERE order_id = ?1", [id])?;
        for (position, (dish, line)) in lines.iter().enumerate() {
            tx.execute(
                "INSERT INTO order_lines VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    id,
                    position as i64,
                    dish.id,
                    dish.name,
                    line.qty,
                    dish.price,
                    serde_json::to_string(&line.extras).unwrap_or_else(|_| "[]".into()),
                    line.note.trim()
                ],
            )?;
        }
        tx.execute("UPDATE orders SET version = version + 1, edited = (status = 'pending') WHERE id = ?1", [id])?;
        tx.commit()?;
        self.order(id, now)
    }

    /// Moves an order along its lifecycle. Asking for the status it already has is fine,
    /// so a repeated tap or a retry never fails.
    pub fn set_status(&mut self, id: i64, change: SetStatus, now: i64) -> ApiResult<Order> {
        let order = self.order(id, now)?;
        let next = change.status;
        if order.status == next {
            return Ok(order);
        }
        if !order.status.can_become(next) {
            return Err(ApiError::conflict(
                "wrong_status",
                format!("Order #{id} is {}, so it can't become {}.", order.status.as_str(), next.as_str()),
            )
            .with("status", order.status.as_str()));
        }
        if order.status == OrderStatus::Creating {
            if order.lines.is_empty() {
                return Err(ApiError::conflict("empty_order", format!("Order #{id} has no dishes yet.")));
            }
            for line in &order.lines {
                if !self.dish(&line.dish_id)?.available {
                    return Err(sold_out(&line.dish_id, &line.name));
                }
            }
        }
        if let Some(chef) = &change.chef
            && !self.staff()?.iter().any(|person| person.role == "chef" && person.id == *chef)
        {
            return Err(ApiError::not_found(format!("Chef \"{chef}\"")));
        }
        // An undo also clears the time of the step it takes back.
        let times = match (order.status, next) {
            (OrderStatus::Creating, _) => "sent_at = ?3",
            (_, OrderStatus::Pending) => "started_at = NULL",
            (OrderStatus::Ready, OrderStatus::Preparing) => "ready_at = NULL",
            (_, OrderStatus::Preparing) => "started_at = ?3",
            (_, OrderStatus::Ready) => "ready_at = ?3",
            _ => "served_at = ?3",
        };
        self.connection.execute(
            &format!(
                "UPDATE orders SET status = ?2, chef_id = coalesce(?4, chef_id), version = version + 1, {times} WHERE id = ?1"
            ),
            params![id, next.as_str(), now, change.chef],
        )?;
        self.order(id, now)
    }

    /// Throws away a draft the kitchen never saw.
    pub fn delete_draft(&self, id: i64, now: i64) -> ApiResult<String> {
        let order = self.order(id, now)?;
        if order.status != OrderStatus::Creating {
            return Err(ApiError::conflict("wrong_status", format!("Order #{id} was already sent.")));
        }
        self.connection.execute("DELETE FROM orders WHERE id = ?1", [id])?;
        self.free_if_empty(&order.table_id)?;
        Ok(order.table_id)
    }

    pub fn void(&self, id: i64, reason: &str, now: i64) -> ApiResult<Order> {
        let order = self.order(id, now)?;
        if reason.trim().is_empty() {
            return Err(ApiError::bad_request("Say why the order is voided."));
        }
        if !order.status.is_open() {
            return Err(ApiError::conflict(
                "wrong_status",
                format!("Order #{id} is already {}.", order.status.as_str()),
            ));
        }
        self.connection.execute(
            "UPDATE orders SET status = 'voided', closed_at = ?2, void_reason = ?3, version = version + 1 WHERE id = ?1",
            params![id, now, reason.trim()],
        )?;
        self.free_if_empty(&order.table_id)?;
        self.order(id, now)
    }

    // ---------- Reports ----------

    pub fn report(&self, range: &str, now: i64) -> ApiResult<Report> {
        let today = self.day_start(now)?;
        let (from, to, step) = match range {
            "today" => (today, now, HOUR),
            "yesterday" => (today - DAY, today, HOUR),
            "week" => (today - 6 * DAY, now, DAY),
            _ => return Err(ApiError::not_found(format!("Report \"{range}\" (try today, yesterday or week)"))),
        };
        let (sales, orders, guests) = self.totals(from, to)?;
        // Only a fair comparison counts: the sales must go back to the first day of the older period.
        let oldest: Option<i64> =
            self.connection
                .query_row("SELECT min(closed_at) FROM orders WHERE status = 'closed'", [], |row| row.get(0))?;
        let before = match oldest {
            Some(oldest) if oldest < from - 6 * DAY => self.totals(from - 7 * DAY, to - 7 * DAY)?.0,
            _ => 0,
        };

        let mut query = self.connection.prepare_cached(
            "SELECT (closed_at - ?1) / ?3, sum(qty * unit_price) FROM orders JOIN order_lines ON order_id = orders.id
             WHERE status = 'closed' AND closed_at >= ?1 AND closed_at <= ?2 GROUP BY 1",
        )?;
        let sums: Vec<(i64, i64)> =
            query.query_map([from, to, step], |row| Ok((row.get(0)?, row.get(1)?)))?.collect::<Result<_, _>>()?;
        // Quiet hours are part of the picture, but the empty end of a finished day is not.
        let last = if range == "yesterday" { sums.last().map_or(0, |sum| sum.0) } else { (to - from) / step };
        let chart = (0..=last)
            .map(|n| ChartPoint {
                at: time(from + n * step),
                sales: sums.iter().find(|sum| sum.0 == n).map_or(0, |sum| sum.1),
            })
            .collect();

        let mut query = self.connection.prepare_cached(
            "SELECT dish_id, name, sum(qty), sum(qty * unit_price) AS sales FROM orders JOIN order_lines ON order_id = orders.id
             WHERE status = 'closed' AND closed_at >= ?1 AND closed_at <= ?2 GROUP BY dish_id ORDER BY sales DESC, dish_id",
        )?;
        let top_dishes = query
            .query_map([from, to], |row| {
                Ok(TopDish { dish_id: row.get(0)?, name: row.get(1)?, sold: row.get(2)?, sales: row.get(3)? })
            })?
            .collect::<Result<_, _>>()?;

        Ok(Report {
            range: range.into(),
            from: time(from),
            to: time(to),
            sales,
            orders,
            guests,
            average: if orders == 0 { 0 } else { sales / orders },
            change_percent: (before > 0).then(|| ((sales - before) as f64 / before as f64 * 100.0).round() as i64),
            chart,
            top_dishes,
        })
    }

    fn totals(&self, from: i64, to: i64) -> rusqlite::Result<(i64, i64, i64)> {
        self.connection.query_row(
            "SELECT coalesce(sum((SELECT sum(qty * unit_price) FROM order_lines WHERE order_id = orders.id)), 0),
                    count(*), coalesce(sum(guests), 0)
             FROM orders WHERE status = 'closed' AND closed_at >= ?1 AND closed_at <= ?2",
            [from, to],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
    }
}

fn sold_out(id: &str, name: &str) -> ApiError {
    ApiError::conflict("sold_out", format!("{name} is sold out.")).with("dishId", id)
}
