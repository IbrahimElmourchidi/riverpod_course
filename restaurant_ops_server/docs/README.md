# Restaurant Ops API

<p>
  <img src="../assets/dishes/ful-with-tahini.png" width="120" alt="Ful with Tahini">
  <img src="../assets/dishes/alexandrian-ful.png" width="120" alt="Alexandrian Ful">
  <img src="../assets/dishes/stuffed-tameya.png" width="120" alt="Stuffed Ta'meya">
  <img src="../assets/dishes/baladi-salad.png" width="120" alt="Baladi Salad">
  <img src="../assets/dishes/hibiscus-cooler.png" width="120" alt="Hibiscus Cooler">
</p>

Everything the app can ask the Bait El Fool server: the menu, the tables, the orders, the bill and
the reports. Not running yet? [Start the server](../README.md#run-it) first.

- [Try it](#try-it)
- [The basics](#the-basics)
- [All addresses](#all-addresses)
- [Menu](#menu) · [Tables](#tables) · [Orders](#orders) · [Staff and reports](#staff-and-reports) · [Server](#server) · [Live updates](#live-updates)
- [What the answers contain](#what-the-answers-contain)
- [Errors](#errors)

## Try it

With the server running, open these in your browser:

- <http://localhost:8080/dishes>: the menu
- <http://localhost:8080/tables>: the 12 tables
- <http://localhost:8080/orders>: what the kitchen is working on

A browser can only read. To change something, use an app like [Bruno](https://www.usebruno.com) or
[Postman](https://www.postman.com), or the terminal:

**Linux and macOS**

```sh
curl -X POST localhost:8080/tables/T08/seat -H 'content-type: application/json' -d '{"guests": 4}'
```

**Windows (PowerShell)**

```powershell
Invoke-RestMethod -Method Post http://localhost:8080/tables/T08/seat -ContentType 'application/json' -Body '{"guests": 4}'
```

### One order from start to finish

On fresh data this order gets the number 1043. If yours is different, use the `id` you got in step 1.

| | Who | Request | Body |
|---|---|---|---|
| 1 | Waiter seats 4 guests | `POST /tables/T08/seat` | `{"guests": 4}` |
| 2 | Waiter writes the order | `PUT /orders/1043/lines` | `{"lines": [{"dishId": "mint-tea", "qty": 2}]}` |
| 3 | Waiter sends it | `PATCH /orders/1043` | `{"status": "pending"}` |
| 4 | Chef starts cooking | `PATCH /orders/1043` | `{"status": "preparing", "chef": "tawfik"}` |
| 5 | Chef is done | `PATCH /orders/1043` | `{"status": "ready"}` |
| 6 | Waiter serves it | `PATCH /orders/1043` | `{"status": "served"}` |
| 7 | Guests ask for the bill | `POST /tables/T08/call` | `{"reason": "bill"}` |
| 8 | Waiter closes the table | `POST /tables/T08/close` | |

Made a mess? Stop the server and start it with `--reset` for a fresh evening.

## The basics

| | |
|---|---|
| **Address** | `http://localhost:8080`. For an emulator or a real phone, see [which address to use](../README.md#which-address-does-the-app-use). |
| **Format** | JSON both ways. When you send a body, add the header `Content-Type: application/json`. |
| **Prices** | Whole Egyptian pounds: `35` means EGP 35. |
| **Times** | UTC, like `2026-12-22T18:11:00.000Z`. Convert them to local time before showing them. |
| **`null`** | "Not yet" or "nothing": `servedAt` is `null` until the order is served. |
| **Sign-in** | Not needed, except to [void an order](#void-an-order). |
| **Wrong id** | Always `404` `not_found`, so the sections below don't repeat it. |

In the tables below, **Where** tells you where a value goes:

| Where | Example |
|---|---|
| address | `/tables/T08`: `T08` is part of the address |
| query | `/dishes?category=ful`: after the `?` |
| body | `{"guests": 4}`: in the JSON you send |

### The life of an order

```mermaid
flowchart LR
    creating --> pending --> preparing --> ready --> served --> closed
    style creating fill:#2F6FB0,stroke:#2F6FB0,color:#FFFFFF
    style pending fill:#F2A619,stroke:#F2A619,color:#2A1B14
    style preparing fill:#F26A2E,stroke:#F26A2E,color:#2A1B14
    style ready fill:#1F7A47,stroke:#1F7A47,color:#FFFFFF
    style served fill:#6E5D52,stroke:#6E5D52,color:#FFFFFF
    style closed fill:#2A1B14,stroke:#9A8A7E,color:#FFFFFF
```

| Status | Who does it | What it means |
|---|---|---|
| `creating` | Waiter | Guests are seated, the order isn't sent yet |
| `pending` | Waiter | Sent to the kitchen |
| `preparing` | Chef | Cooking |
| `ready` | Chef | Waiting for the waiter |
| `served` | Waiter | On the table |
| `closed` | Waiter | The bill is closed |

An order can't skip a step. The chef can undo one step: `preparing` back to `pending`, or `ready` back to
`preparing`. The manager can also void any open order; it becomes `voided`.

## All addresses

| Method | Address | What it does |
|---|---|---|
| **Menu** | | |
| `GET` | [`/categories`](#get-the-categories) | The 4 menu categories |
| `GET` | [`/dishes`](#get-the-menu) | The menu, with search |
| `GET` | [`/dishes/{id}`](#get-one-dish) | One dish |
| `PATCH` | [`/dishes/{id}`](#switch-a-dish-on-or-off) | Switch a dish on or off |
| `GET` | [`/images/{file}`](#get-a-dish-picture) | Dish pictures |
| **Tables** | | |
| `GET` | [`/tables`](#get-all-tables) | All 12 tables with their status |
| `GET` | [`/tables/{id}`](#get-one-table) | One table |
| `POST` | [`/tables/{id}/seat`](#seat-guests) | Seat guests and open an order |
| `POST` | [`/tables/{id}/orders`](#add-another-round) | Another round for the same guests |
| `POST` | [`/tables/{id}/call`](#call-the-waiter) | Call the waiter or ask for the bill |
| `DELETE` | [`/tables/{id}/call`](#answer-a-call) | The waiter answered |
| `GET` | [`/tables/{id}/bill`](#get-the-bill) | Everything the table ordered |
| `POST` | [`/tables/{id}/close`](#close-a-table) | Close the bill and free the table |
| **Orders** | | |
| `GET` | [`/orders`](#get-the-orders) | Open orders, oldest first |
| `GET` | [`/orders/{id}`](#get-one-order) | One order |
| `PUT` | [`/orders/{id}/lines`](#change-the-dishes-of-an-order) | Change the dishes of an order |
| `PATCH` | [`/orders/{id}`](#move-an-order-to-its-next-status) | Move an order to its next status |
| `DELETE` | [`/orders/{id}`](#throw-away-a-draft) | Throw away a draft |
| `POST` | [`/orders/{id}/void`](#void-an-order) | Cancel a sent order (manager) |
| **Staff and reports** | | |
| `GET` | [`/staff`](#get-the-staff) | Waiters, chefs and the manager |
| `GET` | [`/staff/{id}/shift`](#get-a-waiters-shift) | What a waiter sold today |
| `POST` | [`/login`](#sign-in-as-the-manager) | Manager PIN |
| `GET` | [`/reports/{range}`](#get-a-sales-report) | Sales for today, yesterday or the week |
| **Server** | | |
| `GET` | [`/health`](#check-that-the-server-is-up) | Is the server up? |
| `GET` | [`/server`](#get-the-server-details) | Version and connected phones |
| `PUT` | [`/server/chaos`](#make-the-server-slow-or-unreliable) | Make the server slow or unreliable |
| `GET` | [`/ws`](#live-updates) | Live updates (WebSocket) |
| `GET` | [`/`](#open-the-home-page) | A page that lists these addresses |

---

## Menu

### Get the categories

`GET /categories`

```json
[
  { "id": "ful", "name": "Ful" },
  { "id": "tameya", "name": "Ta'meya" },
  { "id": "sides", "name": "Sides" },
  { "id": "drinks", "name": "Drinks" }
]
```

### Get the menu

`GET /dishes`

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `category` | query | text | no | Only this category: `ful`, `tameya`, `sides` or `drinks` |
| `search` | query | text | no | Only dishes with this text in their name or note. Capital letters don't matter |

**You get** a list of [dishes](#dish). Nothing found is an empty list `[]`, not an error.

<details>
<summary>Example: <code>GET /dishes?category=ful&search=tahini</code></summary>

```json
[
  {
    "id": "ful-with-tahini",
    "categoryId": "ful",
    "name": "Ful with Tahini",
    "note": "Tahini, cumin, olive oil",
    "price": 35,
    "extras": ["Extra tahini", "No onion", "No cumin", "Extra bread"],
    "available": true,
    "image": "/images/ful-with-tahini.png"
  }
]
```

</details>

### Get one dish

`GET /dishes/{id}`

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `id` | address | text | yes | The dish, like `mint-tea` |

**You get** one [dish](#dish).

### Switch a dish on or off

`PATCH /dishes/{id}`

For when the kitchen runs out of something. A dish that is off can't be added to an order.

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `id` | address | text | yes | The dish, like `hibiscus-cooler` |
| `available` | body | true / false | yes | `false` = sold out |

```json
{ "available": false }
```

**You get** the changed [dish](#dish).

### Get a dish picture

`GET /images/{file}`

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `file` | address | text | yes | The file name, like `mint-tea.png` |

**You get** a PNG, 640 × 640. You don't have to build this address: every dish has it in `image`. Put
the server address in front: `http://localhost:8080/images/mint-tea.png`.

---

## Tables

Table ids go from `T01` to `T12`. T01 to T08 are in the hall, T09 to T12 on the terrace.

### Get all tables

`GET /tables`

**You get** a list of 12 [tables](#table).

### Get one table

`GET /tables/{id}`

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `id` | address | text | yes | The table, like `T01` |

**You get** one [table](#table).

<details>
<summary>Example: <code>GET /tables/T01</code></summary>

```json
{
  "id": "T01",
  "area": "Hall",
  "seats": 4,
  "waiter": "Omar",
  "status": "preparing",
  "late": false,
  "guests": 4,
  "seatedAt": "2026-12-22T11:45:51.689Z",
  "call": null,
  "total": 130,
  "orderIds": [1040]
}
```

</details>

### Seat guests

`POST /tables/{id}/seat`

Seats guests at a table with no open orders, and opens an empty order for them.

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `id` | address | text | yes | The table, like `T08` |
| `guests` | body | number | yes | 1 to 20 |

```json
{ "guests": 4 }
```

**You get** `201` and the new [order](#order), with the status `creating` and no lines yet.

| If it fails | Why |
|---|---|
| `409` `table_busy` | The table already has an open order |

### Add another round

`POST /tables/{id}/orders`

Opens a new empty order for guests who already ordered. There is no body.

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `id` | address | text | yes | The table, like `T01` |

**You get** `201` and the new [order](#order).

| If it fails | Why |
|---|---|
| `409` `table_free` | Nobody sits there. [Seat guests](#seat-guests) first |
| `409` `draft_open` | The table has an order you didn't send yet. Its number is in `orderId` |

### Call the waiter

`POST /tables/{id}/call`

The guests press a button on the table screen.

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `id` | address | text | yes | The table, like `T02` |
| `reason` | body | text | yes | `help` or `bill` |

```json
{ "reason": "bill" }
```

**You get** the [table](#table). Its status is now `calling` or `billRequested`.

| If it fails | Why |
|---|---|
| `409` `nothing_to_bill` | They asked for the bill but have no orders |

### Answer a call

`DELETE /tables/{id}/call`

The waiter is at the table, so the call goes away.

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `id` | address | text | yes | The table, like `T02` |

**You get** the [table](#table) with `"call": null`.

### Get the bill

`GET /tables/{id}/bill`

Everything the table ordered, all rounds together. An order you didn't send yet isn't on it.

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `id` | address | text | yes | The table, like `T01` |

**You get** a [bill](#bill).

<details>
<summary>Example: <code>GET /tables/T01/bill</code></summary>

```json
{
  "tableId": "T01",
  "guests": 4,
  "waiter": "Omar",
  "orderIds": [1040],
  "lines": [
    {
      "dishId": "ful-with-tahini",
      "name": "Ful with Tahini",
      "qty": 2,
      "unitPrice": 35,
      "total": 70,
      "extras": [],
      "note": ""
    },
    {
      "dishId": "tameya-with-salad",
      "name": "Ta'meya with Salad",
      "qty": 2,
      "unitPrice": 30,
      "total": 60,
      "extras": ["Extra salad"],
      "note": ""
    }
  ],
  "total": 130,
  "closedAt": null
}
```

</details>

| If it fails | Why |
|---|---|
| `409` `nothing_to_bill` | The table has no sent orders |

### Close a table

`POST /tables/{id}/close`

Closes the bill, counts it in today's sales and frees the table. There is no body.

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `id` | address | text | yes | The table, like `T06` |

**You get** the final [bill](#bill), with `closedAt` filled in.

| If it fails | Why |
|---|---|
| `409` `not_served` | One order isn't served yet. Its number is in `orderId` |
| `409` `nothing_to_bill` | The table has no orders |

---

## Orders

Order ids are numbers, like `1040`.

### Get the orders

`GET /orders`

Without parameters you get every open order, oldest first: what the kitchen needs.

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `status` | query | text | no | Only this status: `creating`, `pending`, `preparing`, `ready`, `served`, `closed` or `voided` |
| `table` | query | text | no | Only this table, like `T01` |

**You get** a list of [orders](#order).

Examples: `/orders?status=pending`, `/orders?table=T01`, `/orders?status=closed&table=T01`

### Get one order

`GET /orders/{id}`

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `id` | address | number | yes | The order, like `1040` |

**You get** one [order](#order).

<details>
<summary>Example: <code>GET /orders/1040</code></summary>

```json
{
  "id": 1040,
  "tableId": "T01",
  "waiter": "Omar",
  "chef": "Tawfik",
  "guests": 4,
  "status": "preparing",
  "late": false,
  "version": 1,
  "edited": false,
  "lines": [
    {
      "dishId": "ful-with-tahini",
      "name": "Ful with Tahini",
      "qty": 2,
      "unitPrice": 35,
      "total": 70,
      "extras": [],
      "note": ""
    },
    {
      "dishId": "tameya-with-salad",
      "name": "Ta'meya with Salad",
      "qty": 2,
      "unitPrice": 30,
      "total": 60,
      "extras": ["Extra salad"],
      "note": ""
    }
  ],
  "total": 130,
  "createdAt": "2026-12-22T11:47:51.689Z",
  "sentAt": "2026-12-22T11:48:51.689Z",
  "startedAt": "2026-12-22T11:57:51.689Z",
  "readyAt": null,
  "servedAt": null,
  "closedAt": null
}
```

</details>

### Change the dishes of an order

`PUT /orders/{id}/lines`

Works until the kitchen starts cooking (`creating` and `pending`). Send **all** the lines, not only
the new ones: what you send replaces what was there.

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `id` | address | number | yes | The order, like `1043` |
| `lines` | body | list | yes | The dishes. `[]` empties a draft |
| `lines[].dishId` | body | text | yes | The dish, like `mint-tea` |
| `lines[].qty` | body | number | yes | 1 to 99 |
| `lines[].extras` | body | list of text | no | Like `["Extra tahini"]`. The dish suggests some in its own `extras` |
| `lines[].note` | body | text | no | A note for the chef |
| `version` | body | number | no | The `version` you last saw. If someone else changed the order since then, you get an error instead of overwriting their change |

```json
{
  "lines": [
    { "dishId": "ful-with-tahini", "qty": 2, "extras": ["Extra tahini"] },
    { "dishId": "mint-tea", "qty": 2, "note": "One without sugar" }
  ],
  "version": 1
}
```

**You get** the changed [order](#order). The server fills in the names, prices and totals.

| If it fails | Why |
|---|---|
| `409` `wrong_status` | The kitchen already started. [Add another round](#add-another-round) instead |
| `409` `changed_elsewhere` | The `version` you sent is old. The current one is in `version` |
| `409` `sold_out` | A dish was switched off. Which one is in `dishId` |

### Move an order to its next status

`PATCH /orders/{id}`

See [the life of an order](#the-life-of-an-order) for the allowed steps. Asking for the status the
order already has is fine: nothing changes and it isn't an error.

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `id` | address | number | yes | The order, like `1043` |
| `status` | body | text | yes | `pending`, `preparing`, `ready` or `served` |
| `chef` | body | text | no | Who cooks it: `tawfik` or `hassan` |

```json
{ "status": "preparing", "chef": "tawfik" }
```

**You get** the changed [order](#order).

| If it fails | Why |
|---|---|
| `409` `wrong_status` | That step isn't allowed. The current status is in `status` |
| `409` `empty_order` | You can't send an order without dishes |
| `409` `sold_out` | A dish was switched off before you sent the order. Which one is in `dishId` |

To close an order, [close its table](#close-a-table).

### Throw away a draft

`DELETE /orders/{id}`

Only for an order that wasn't sent (`creating`). If the table has nothing else, it becomes free.

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `id` | address | number | yes | The order, like `1043` |

**You get** `204` and an empty answer.

| If it fails | Why |
|---|---|
| `409` `wrong_status` | It was already sent. Only the manager can [void](#void-an-order) it |

### Void an order

`POST /orders/{id}/void`

Cancels an open order. Only the manager can do this, so [sign in](#sign-in-as-the-manager) first and
send the token you got.

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `Authorization` | header | text | yes | `Bearer ` and then the token |
| `id` | address | number | yes | The order, like `1041` |
| `reason` | body | text | yes | Why it is cancelled |

```sh
curl -X POST localhost:8080/orders/1041/void \
  -H 'authorization: Bearer 477ddaa4a442d5f50ffcbc12745b1155' \
  -H 'content-type: application/json' \
  -d '{"reason": "Wrong table"}'
```

**You get** the [order](#order) with the status `voided`.

| If it fails | Why |
|---|---|
| `401` `manager_only` | No token, or an old one. Tokens stop working when the server restarts |
| `409` `wrong_status` | The order is already closed or voided |

---

## Staff and reports

### Get the staff

`GET /staff`

```json
[
  { "id": "omar", "name": "Omar", "role": "waiter" },
  { "id": "mona", "name": "Mona", "role": "waiter" },
  { "id": "tawfik", "name": "Tawfik", "role": "chef" },
  { "id": "hassan", "name": "Hassan", "role": "chef" },
  { "id": "farouk", "name": "Farouk", "role": "manager" }
]
```

### Get a waiter's shift

`GET /staff/{id}/shift`

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `id` | address | text | yes | A waiter: `omar` or `mona` |

```json
{
  "staffId": "omar",
  "name": "Omar",
  "orders": 15,
  "guests": 36,
  "sales": 1905,
  "openTables": ["T01", "T03", "T04", "T05", "T06"]
}
```

`orders`, `guests` and `sales` count today's closed orders. `openTables` are the ones to hand over.

### Sign in as the manager

`POST /login`

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `pin` | body | text | yes | `123456`, unless you started the server with `--pin`. It is text, so keep the quotes |

```json
{ "pin": "123456" }
```

**You get**

```json
{ "token": "477ddaa4a442d5f50ffcbc12745b1155", "name": "Farouk", "role": "manager" }
```

| If it fails | Why |
|---|---|
| `401` `wrong_pin` | How many tries are left is in `triesLeft` |
| `423` `locked` | 5 wrong tries. How long to wait is in `retryAfterSeconds` (5 minutes) |

### Get a sales report

`GET /reports/{range}`

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `range` | address | text | yes | `today`, `yesterday` or `week` (the last 7 days) |

**You get** a [report](#report).

<details>
<summary>Example: <code>GET /reports/today</code> (the lists are shortened)</summary>

```json
{
  "range": "today",
  "from": "2026-12-22T03:00:00Z",
  "to": "2026-12-22T11:58:53.312Z",
  "sales": 4420,
  "orders": 34,
  "guests": 89,
  "average": 130,
  "changePercent": 12,
  "chart": [
    { "at": "2026-12-22T03:00:00Z", "sales": 280 },
    { "at": "2026-12-22T04:00:00Z", "sales": 520 }
  ],
  "topDishes": [
    { "dishId": "ful-with-tahini", "name": "Ful with Tahini", "sold": 28, "sales": 980 },
    { "dishId": "stuffed-tameya", "name": "Stuffed Ta'meya", "sold": 17, "sales": 680 }
  ]
}
```

</details>

---

## Server

### Check that the server is up

`GET /health`

```json
{ "status": "ok" }
```

This address is never slow and never fails on purpose.

### Get the server details

`GET /server`

```json
{
  "version": "0.1.1",
  "startedAt": "2026-12-22T18:00:00.000Z",
  "chaos": { "delayMs": 0, "failPercent": 0 },
  "devices": [
    { "name": "Omar", "role": "waiter", "online": true, "lastSeen": "2026-12-22T18:11:00.000Z" }
  ]
}
```

`devices` are the phones that use [live updates](#live-updates).

### Make the server slow or unreliable

`PUT /server/chaos`

See how your app behaves on a bad day. It stays on until you change it or restart the server.

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `delayMs` | body | number | no | Every request waits this many milliseconds, up to 30000 |
| `failPercent` | body | number | no | How many requests out of 100 fail, up to 100 |

```json
{ "delayMs": 2000, "failPercent": 30 }
```

A value you leave out becomes 0, so `{}` makes the server normal again. A request that fails on
purpose answers `503` `chaos` and never changes any data. `/health`, `/server`, `/images` and `/ws`
aren't affected.

### Open the home page

`GET /`

Open <http://localhost:8080> in a browser. The page shows that the server is running and lists every
address.

---

## Live updates

`GET /ws`

A WebSocket: one connection that stays open, so the server can tell every phone about a change the
moment it happens. When the waiter sends an order, the kitchen sees it without asking.

| Parameter | Where | Type | Required | What it is |
|---|---|---|---|---|
| `name` | query | text | no | Who is on this phone, like `Omar`. The manager sees it in the list of phones |
| `role` | query | text | no | Like `waiter`, `kitchen` or `guest` |

```text
ws://localhost:8080/ws?name=Omar&role=waiter
```

Every message is JSON, and its `type` says what happened:

| `type` | It also has | When |
|---|---|---|
| `hello` | `version` | You just connected |
| `order.updated` | `order`: the whole [order](#order) | An order was created, edited, moved, closed or voided |
| `order.deleted` | `orderId`, `tableId` | A draft was thrown away |
| `table.updated` | `table`: the whole [table](#table) | A table's status, guests, call or total changed |
| `dish.updated` | `dish`: the whole [dish](#dish) | A dish was switched on or off |
| `devices.updated` | `devices`: all [phones](#device) | A phone connected or left |
| `refresh` | | This phone missed some messages. Load everything again |

```json
{ "type": "order.deleted", "orderId": 1043, "tableId": "T08" }
```

The phone only listens here. To change something, use the addresses above.

---

## What the answers contain

### Dish

| Field | Type | What it is |
|---|---|---|
| `id` | text | Like `ful-with-tahini` |
| `categoryId` | text | `ful`, `tameya`, `sides` or `drinks` |
| `name` | text | |
| `note` | text | What is in it |
| `price` | number | EGP |
| `extras` | list of text | Changes the guest can ask for. They are free |
| `available` | true / false | `false` = sold out |
| `image` | text | The [picture's](#get-a-dish-picture) address, without the server part |

### Table

| Field | Type | What it is |
|---|---|---|
| `id` | text | `T01` to `T12` |
| `area` | text | `Hall` or `Terrace` |
| `seats` | number | |
| `waiter` | text | The waiter's name |
| `status` | text | See below |
| `late` | true / false | One of its orders is late |
| `guests` | number or `null` | `null` when the table is free |
| `seatedAt` | time or `null` | |
| `call` | object or `null` | `reason` (`help` or `bill`) and `at` (when they called) |
| `total` | number | EGP, all open orders together |
| `orderIds` | list of numbers | Its open orders |

A table with several orders shows the most urgent status. From most to least urgent:

| `status` | Meaning |
|---|---|
| `calling` | The guests need the waiter |
| `billRequested` | The guests want the bill |
| `ready` | Food is waiting to be served |
| `preparing` | The kitchen is cooking |
| `pending` | Sent, the kitchen didn't start |
| `creating` | The waiter is still writing the order |
| `served` | Everything is on the table |
| `free` | Nobody sits there |

### Order

| Field | Type | What it is |
|---|---|---|
| `id` | number | Like `1040` |
| `tableId` | text | |
| `waiter` | text | The waiter's name |
| `chef` | text or `null` | The chef's name |
| `guests` | number | |
| `status` | text | See [the life of an order](#the-life-of-an-order) |
| `late` | true / false | Sent more than 25 minutes ago and still not ready |
| `version` | number | Goes up with every change |
| `edited` | true / false | The waiter changed the dishes after sending |
| `lines` | list | See below |
| `total` | number | EGP |
| `createdAt` | time | |
| `sentAt` `startedAt` `readyAt` `servedAt` `closedAt` | time or `null` | When each step happened |

Each line:

| Field | Type | What it is |
|---|---|---|
| `dishId` | text | |
| `name` | text | |
| `qty` | number | |
| `unitPrice` | number | EGP for one |
| `total` | number | `qty` × `unitPrice` |
| `extras` | list of text | |
| `note` | text | Empty text when there is none |

### Bill

| Field | Type | What it is |
|---|---|---|
| `tableId` | text | |
| `guests` | number | |
| `waiter` | text | The waiter's name |
| `orderIds` | list of numbers | The orders on this bill |
| `lines` | list | Same as the lines of an [order](#order) |
| `total` | number | EGP |
| `closedAt` | time or `null` | `null` until the table is closed |

### Report

| Field | Type | What it is |
|---|---|---|
| `range` | text | `today`, `yesterday` or `week` |
| `from` `to` | time | The period it covers |
| `sales` | number | EGP |
| `orders` | number | Closed orders |
| `guests` | number | |
| `average` | number | EGP per order |
| `changePercent` | number or `null` | Compared with the same time one week earlier. `null` when there is no older data |
| `chart` | list | `at` and `sales`: one point per hour, or per day for `week` |
| `topDishes` | list | `dishId`, `name`, `sold` and `sales`, best seller first |

A restaurant day doesn't start at midnight here. It starts at the first hour of the sample evening,
so today's report is never empty, whatever time you start the server.

### Device

| Field | Type | What it is |
|---|---|---|
| `name` | text | |
| `role` | text | |
| `online` | true / false | |
| `lastSeen` | time | |

---

## Errors

Every error has the same shape. Show `message` to a person and use `code` in your code:

```json
{ "error": { "code": "table_busy", "message": "Table T01 is already taken." } }
```

| Status | `code` | What happened | It also has |
|---|---|---|---|
| `400` | `bad_request` | Something in your request is missing or wrong. `message` says what | |
| `401` | `wrong_pin` | Wrong manager PIN | `triesLeft` |
| `401` | `manager_only` | Sign in as the manager first | |
| `404` | `not_found` | No such dish, table, order, person or report | |
| `404` | `no_such_address` | This address doesn't exist. Check the spelling | |
| `405` | `wrong_method` | The address exists, but not with this method | |
| `409` | `table_busy` | The table is taken | |
| `409` | `table_free` | Nobody sits at the table | |
| `409` | `draft_open` | The table has an order that wasn't sent | `orderId` |
| `409` | `empty_order` | The order has no dishes | |
| `409` | `sold_out` | A dish is switched off | `dishId` |
| `409` | `wrong_status` | Not possible in the order's current status | sometimes `status` |
| `409` | `changed_elsewhere` | Someone changed the order before you | `version` |
| `409` | `not_served` | An order must be served first | `orderId` |
| `409` | `nothing_to_bill` | The table has no orders | |
| `423` | `locked` | Too many wrong PINs | `retryAfterSeconds` |
| `500` | `database` | A problem in the server itself | |
| `503` | `chaos` | Failed [on purpose](#make-the-server-slow-or-unreliable). Try again | |

What the numbers mean: `200` worked, `201` created something new, `204` worked and there is nothing
to send back, `4xx` the request has a problem, `5xx` the server has a problem.
