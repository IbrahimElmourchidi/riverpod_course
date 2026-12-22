//! The JSON the app sees. Field names are camelCase, prices are whole EGP,
//! times are UTC (`2026-12-22T18:11:00.000Z`).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub type Time = DateTime<Utc>;

/// One lifecycle for the whole app. The waiter sets `Pending` and `Served`,
/// the kitchen sets `Preparing` and `Ready`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OrderStatus {
    Creating,
    Pending,
    Preparing,
    Ready,
    Served,
    Closed,
    Voided,
}

impl OrderStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Creating => "creating",
            Self::Pending => "pending",
            Self::Preparing => "preparing",
            Self::Ready => "ready",
            Self::Served => "served",
            Self::Closed => "closed",
            Self::Voided => "voided",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "creating" => Self::Creating,
            "pending" => Self::Pending,
            "preparing" => Self::Preparing,
            "ready" => Self::Ready,
            "served" => Self::Served,
            "closed" => Self::Closed,
            "voided" => Self::Voided,
            _ => return None,
        })
    }

    pub fn is_open(self) -> bool {
        !matches!(self, Self::Closed | Self::Voided)
    }

    /// Forward steps, plus one step back for the kitchen's Undo.
    pub fn can_become(self, next: Self) -> bool {
        use OrderStatus::*;
        matches!(
            (self, next),
            (Creating, Pending)
                | (Pending, Preparing)
                | (Preparing, Ready)
                | (Ready, Served)
                | (Preparing, Pending)
                | (Ready, Preparing)
        )
    }
}

/// What one tile on the tables screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TableStatus {
    Free,
    Calling,
    Creating,
    Pending,
    Preparing,
    Ready,
    Served,
    BillRequested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CallReason {
    Help,
    Bill,
}

impl CallReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Help => "help",
            Self::Bill => "bill",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Category {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dish {
    pub id: String,
    pub category_id: String,
    pub name: String,
    pub note: String,
    pub price: i64,
    pub extras: Vec<String>,
    pub available: bool,
    pub image: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Staff {
    pub id: String,
    pub name: String,
    pub role: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Call {
    pub reason: CallReason,
    pub at: Time,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Table {
    pub id: String,
    pub area: String,
    pub seats: i64,
    pub waiter: String,
    pub status: TableStatus,
    /// An order has waited longer than the kitchen target.
    pub late: bool,
    pub guests: Option<i64>,
    pub seated_at: Option<Time>,
    pub call: Option<Call>,
    pub total: i64,
    pub order_ids: Vec<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderLine {
    pub dish_id: String,
    pub name: String,
    pub qty: i64,
    pub unit_price: i64,
    pub total: i64,
    pub extras: Vec<String>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Order {
    pub id: i64,
    pub table_id: String,
    pub waiter: String,
    pub chef: Option<String>,
    pub guests: i64,
    pub status: OrderStatus,
    pub late: bool,
    /// Goes up on every change. Send it back with an edit to detect conflicts.
    pub version: i64,
    /// The waiter changed the lines after sending.
    pub edited: bool,
    pub lines: Vec<OrderLine>,
    pub total: i64,
    pub created_at: Time,
    pub sent_at: Option<Time>,
    pub started_at: Option<Time>,
    pub ready_at: Option<Time>,
    pub served_at: Option<Time>,
    pub closed_at: Option<Time>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bill {
    pub table_id: String,
    pub guests: i64,
    pub waiter: String,
    pub order_ids: Vec<i64>,
    pub lines: Vec<OrderLine>,
    pub total: i64,
    pub closed_at: Option<Time>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChartPoint {
    pub at: Time,
    pub sales: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopDish {
    pub dish_id: String,
    pub name: String,
    pub sold: i64,
    pub sales: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub range: String,
    pub from: Time,
    pub to: Time,
    pub sales: i64,
    pub orders: i64,
    pub guests: i64,
    pub average: i64,
    /// Against the same hours one week earlier. Null when there is nothing to compare with.
    pub change_percent: Option<i64>,
    /// One point per hour, or per day for `week`.
    pub chart: Vec<ChartPoint>,
    pub top_dishes: Vec<TopDish>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shift {
    pub staff_id: String,
    pub name: String,
    pub orders: i64,
    pub guests: i64,
    pub sales: i64,
    pub open_tables: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub name: String,
    pub role: String,
    pub online: bool,
    pub last_seen: Time,
}

// ---------- What the app sends ----------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewLine {
    pub dish_id: String,
    pub qty: i64,
    #[serde(default)]
    pub extras: Vec<String>,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Deserialize)]
pub struct SetLines {
    pub lines: Vec<NewLine>,
    pub version: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct SetStatus {
    pub status: OrderStatus,
    pub chef: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Seat {
    pub guests: i64,
}

#[derive(Debug, Deserialize)]
pub struct CallWaiter {
    pub reason: CallReason,
}

#[derive(Debug, Deserialize)]
pub struct SetAvailable {
    pub available: bool,
}

#[derive(Debug, Deserialize)]
pub struct VoidOrder {
    pub reason: String,
}

#[derive(Debug, Deserialize)]
pub struct Login {
    pub pin: String,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Chaos {
    pub delay_ms: u64,
    pub fail_percent: u64,
}
