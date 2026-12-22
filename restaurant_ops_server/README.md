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

## What can the app ask for?

The menu, the tables, the orders, the bill, sales reports, and live updates when something changes:

```sh
curl localhost:8080/dishes
curl -X POST localhost:8080/tables/T08/seat -H 'content-type: application/json' -d '{"guests": 4}'
```

**[The API guide](docs/README.md)** explains every address: what to send, what you get back, and what
can go wrong, with examples. The page at <http://localhost:8080> lists them too.

## Build it yourself

```sh
cargo test
cargo run --release -- --reset
```

You need [Rust](https://rustup.rs) and a C compiler (SQLite is compiled into the program).

This server is for learning on your own computer. It has no real accounts or encryption: don't put
it on the internet.
