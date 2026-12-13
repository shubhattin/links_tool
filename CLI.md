## Dev server

```bash
cargo install topcoat-cli --version 0.12.1 --locked
PORT=5778 topcoat dev --bin main     # rebuilds, bundles assets and reloads on change
```

---

## Environment

| Variable | Used by |
|----------|---------|
| `PG_DATABASE_URL` | the app (`main`, `vercel`), **`migrate`** (or pass **`-u`**), `db_*` examples (default **dev** mode) |
| `PG_DATABASE_URL1` | `db_*` examples with **`--prod`** |
| `DATABASE_SCHEMA` | Optional Postgres search path (default `public`) |
| `PUBLIC_BETTER_AUTH_URL` | Shared Better Auth server (required), e.g. `https://auth.shubhattin.in`; local `http://localhost:5199` |
| `HOST` / `PORT` | Local `main` server (default `127.0.0.1:5778`; `topcoat dev` needs `PORT` set) |

## Build & check

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
topcoat fmt --rustfmt
./build.sh                            # release binary + dist/assets, as on Vercel
```

## SeaORM migrations

The **`migration`** crate provides the **`migrate`** binary. Set **`PG_DATABASE_URL`**, or pass **`-u`** / **`--database-url`**.

```bash
# Apply pending migrations
cargo run -p migration -- up

# Show status
cargo run -p migration -- status

# Roll back last migration
cargo run -p migration -- down -n 1

# Fresh database (destructive)
cargo run -p migration -- fresh
```

### `sea-orm-cli` scaffolding (optional)

Install once, then scaffold new migrations from the **`migration`** crate directory:

```bash
cargo install sea-orm-cli
cd migration
sea-orm-cli migrate generate descriptive_name_here
```

Edit the generated `m*_*.rs` and register it inside `migration/src/lib.rs`.

## Users

Users, passwords and roles live on the shared auth server (my_auth). The admin UI
needs `role = admin` there.

## JSON export / import (dev tooling)

Outputs land under **`./export_out/`** at the Rust project root (**gitignored**; **`db_import`** creates the directory if absent).

| Mode | Flag (default **dev**) | JSON file | DB URL var |
|------|------------------------|-----------|------------|
| **dev** | `--dev` or omit | **`db_data.json`** | **`PG_DATABASE_URL`** |
| **prod** | **`--prod`** | **`db_data_prod.json`** | **`PG_DATABASE_URL1`** |

Pass flags **after** `--` with `cargo run`:

```bash
cargo run --example db_export
cargo run --example db_export -- --prod

cargo run --example db_import
cargo run --example db_import -- --prod
```
