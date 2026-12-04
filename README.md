# links_tool

Short links (`/{id}` and `/{id}/{num}` redirects) plus an admin UI to manage
them. One Rust crate built with [Topcoat](https://github.com/tokio-rs/topcoat):
server-rendered pages, with sign-in by email/password, Google or GitHub.

Conventions, quirks and deployment details for contributors are in
[AGENTS.md](AGENTS.md); CLI tooling (migrations, DB export/import, password
logins) is in [CLI.md](CLI.md).

## Run locally

```sh
cp .env.example .env.local        # fill in PG_DATABASE_URL, JWT_SECRET, …
cargo install topcoat-cli --version 0.12.1 --locked
cargo run -p migration -- up
cargo run --example set_password -- you@example.org --admin
PORT=5778 topcoat dev --bin main  # http://127.0.0.1:5778, rebuilds on change
```

## Deploy

Pushes to `main` deploy to Vercel. Vercel runs `build.sh`, which builds the
function binary (`api/vercel.rs`) and its asset bundle (`dist/assets/`: CSS,
runtime JS, icons). Run `./build.sh` to produce the same artifacts locally.
