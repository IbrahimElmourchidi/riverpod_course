# Restaurant Ops server

The backend of the Restaurant Ops app: one file, nothing to install. It keeps its data in
`restaurant.db` (SQLite), created next to the program on the first run with 12 dishes,
12 tables, 8 open orders and a week of sales.

## Run it

Download the file for your system from the
[releases page](https://github.com/IbrahimElmourchidi/riverpod_course/releases), unpack it, and
open a terminal in its folder.

| System | Command | First run |
|---|---|---|
| Windows | `.\restaurant_ops_server.exe` | SmartScreen may warn: **More info → Run anyway** |
| Linux | `./restaurant_ops_server` | |
| macOS | `./restaurant_ops_server` | Blocked? Run `xattr -d com.apple.quarantine restaurant_ops_server` once |

The warnings appear because the files aren't signed. They are built from this source code by
[GitHub Actions](../.github/workflows/server.yml), and each release has a `SHA256SUMS.txt`.

Open <http://localhost:8080> to see that it works. Every request the app sends is printed in the
terminal.

## Which address does the app use?

| The app runs on | Address |
|---|---|
| Linux, Windows, macOS, a browser, the iOS simulator | `http://localhost:8080` |
| Android emulator | `http://10.0.2.2:8080` |
| Android phone on a USB cable | `adb reverse tcp:8080 tcp:8080`, then `http://localhost:8080` |
| Any phone on the same Wi-Fi | start the server with `--lan` and use the address it prints |

`adb reverse` also works for the emulator, so one address can serve both.

## Options

| Option | What it does |
|---|---|
| `--reset` | delete the data and start a fresh evening |
| `--delay 2000` | every request waits 2 seconds: watch the loading states |
| `--fail 30` | 30% of requests fail: watch the error and retry states |
| `--lan` | accept phones on the same Wi-Fi (off by default) |
| `--port 9000` | use another port |
| `--db path/to/file.db` | keep the data somewhere else |
| `--pin 654321` | manager PIN, `123456` by default |

Slow and failing can also be changed while the server runs:

```sh
curl -X PUT localhost:8080/server/chaos -H 'content-type: application/json' -d '{"delayMs": 2000, "failPercent": 30}'
```

A request that fails on purpose never changes any data.

## Addresses

Prices are whole EGP, times are UTC. A wrong request answers with
`{"error": {"code": "table_busy", "message": "Table T01 is already taken."}}`.

| Method | Address | What it does |
|---|---|---|
| `GET` | `/health` | Is the server up? |
| `GET` | `/server` | Version, start time, connected phones, slow/fail switches |
| `PUT` | `/server/chaos` | Make the server slow or unreliable: `{"delayMs": 2000, "failPercent": 30}` |
| `GET` | `/staff` | Waiters, chefs and the manager |
| `GET` | `/staff/{id}/shift` | What a waiter sold today and which tables are still open |
| `POST` | `/login` | Manager PIN: `{"pin": "123456"}`. Returns a token |
| `GET` | `/categories` | The 4 menu categories |
| `GET` | `/dishes` | The menu. Filters: `/dishes?category=ful&search=tahini` |
| `GET` | `/dishes/{id}` | One dish |
| `PATCH` | `/dishes/{id}` | Switch a dish on or off: `{"available": false}` |
| `GET` | `/images/{file}` | Dish pictures |
| `GET` | `/tables` | All 12 tables with their status |
| `GET` | `/tables/{id}` | One table |
| `POST` | `/tables/{id}/seat` | Seat guests and open a draft order: `{"guests": 4}` |
| `POST` | `/tables/{id}/orders` | Another round for the same guests |
| `POST` | `/tables/{id}/call` | Call the waiter: `{"reason": "help"}` or `"bill"` |
| `DELETE` | `/tables/{id}/call` | The waiter answered |
| `GET` | `/tables/{id}/bill` | Everything the table ordered |
| `POST` | `/tables/{id}/close` | Close the bill and free the table |
| `GET` | `/orders` | Open orders, oldest first. Filters: `/orders?status=pending&table=T01` |
| `GET` | `/orders/{id}` | One order |
| `PUT` | `/orders/{id}/lines` | Replace the lines: `{"lines": [{"dishId": "mint-tea", "qty": 2}]}` |
| `PATCH` | `/orders/{id}` | Move it along: `{"status": "pending"}`, then preparing, ready, served |
| `DELETE` | `/orders/{id}` | Throw away a draft |
| `POST` | `/orders/{id}/void` | Manager only: `{"reason": "Wrong table"}` |
| `GET` | `/reports/{range}` | Sales for today, yesterday or week |
| `GET` | `/ws` | Live updates (WebSocket): `/ws?name=Omar&role=waiter` |
| `GET` | `/` | A page that lists these addresses |

An order moves `creating → pending → preparing → ready → served → closed`. The kitchen can take
one step back (Undo). Asking for the status an order already has is not an error.

## Live updates

Connect to `ws://localhost:8080/ws?name=Omar&role=waiter`. The server sends JSON messages:

| `type` | Also contains | When |
|---|---|---|
| `hello` | `version` | right after connecting |
| `order.updated` | `order` | an order was created, edited, moved, closed or voided |
| `order.deleted` | `orderId`, `tableId` | a draft was thrown away |
| `table.updated` | `table` | a table's status, guests, call or total changed |
| `dish.updated` | `dish` | a dish was switched on or off |
| `devices.updated` | `devices` | a phone connected or left |
| `refresh` | | this phone missed messages: load everything again |

The phone only listens. Changes go through the addresses above.

## Build it yourself

```sh
cargo test
cargo run --release -- --reset
```

You need [Rust](https://rustup.rs) and a C compiler (SQLite is compiled into the program).

This server is for learning on your own computer. It has no real accounts or encryption: don't put
it on the internet.
