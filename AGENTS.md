# AGENTS.md

Notes for anyone (human or agent) changing this repo. The README covers what
the app is and how to run it; this file covers conventions and the quirks
found while building it. The sibling project tsc-links uses the same stack and
layout.

## Stack

- One Rust crate on [Topcoat](https://github.com/tokio-rs/topcoat) **0.12.1**
  (pinned). Topcoat's `main` branch has breaking changes since that release:
  read docs and source at the `v0.12.1` tag, not `main`. Its `llms.txt` is a
  good API overview.
- SeaORM 2 on Postgres (`migration/` crate for schema changes).
- Auth is our own, server side: argon2id passwords, Google (OIDC) and GitHub
  (OAuth2) with PKCE, opaque DB-backed sessions via `topcoat::session`.
- Rust toolchain pinned to 1.100 (`rust-toolchain.toml`; Topcoat needs ≥ 1.99).

## Where things go

- `src/app.rs` + `src/app/`: the module tree **is** the URL tree
  (`module_router!()`). `/` is the admin page; `app/slug.rs` (`/{name}`) and
  `app/slug/num.rs` (`/{name}/{num}`) are the public redirects. Keep page and
  route functions here; nothing else.
- `src/views/`: page bodies and their procedures (`#[procedure]`).
- `src/features/`: server logic with no markup (auth, links, redirects,
  theme) and the form-post `#[route]`s.
- `src/components/`: Topcoat UI components (copied in by `topcoat ui add`,
  tracked in `components.toml`) plus app components (`toast`, `copy_button`,
  `app_header`, `auth_screens`, `empty`). Registry components may be edited,
  but `topcoat ui update` will then merge with conflict markers.
- `styles.css` is the old SvelteKit app's shadcn theme, not Topcoat's stock
  theme: don't overwrite it with `topcoat ui init` / `topcoat ui update
  --theme`. Its dark tokens exist twice (`.dark` and the
  `prefers-color-scheme` block for the System theme); keep both in sync.
- `examples/`: ops tools that talk to Postgres directly (`db_export`,
  `db_import`, `set_password`). Nothing calls the app over HTTP.

## Public behaviour that must not change

- `GET /{name}` and `GET /{name}/{num}` (`features/redirect.rs`): a hit is
  `302 Found` with only a `Location` header (no `Cache-Control`). Every miss
  is **HTTP 200** with JSON `{"detail": "Wrong URL" | "Link Not Found" |
  "Link Disabled"}`. `/{name}` requires the link to have no `{0}`;
  `/{name}/{num}` requires it. Database errors are an empty 500. Other
  unmatched paths are a plain-text `404 Not found: <path>`.
- OAuth paths are registered with Google / GitHub:
  `/api/auth/{google,github}` and `/api/auth/callback/{google,github}`.
- Every top-level path the app owns must be in `RESERVED`
  (`src/utils/slug.rs`), or a short link could shadow it. Today that is
  `api`, `_topcoat` and the static files in `public/`. Put new form routes
  under `/api/` instead of adding top-level names: existing link ids were
  never restricted, so a new top-level name could already be taken.

## Commands

```sh
PORT=5778 topcoat dev --bin main     # dev server with reload (topcoat dev defaults to :3000)
cargo test --workspace               # unit tests
cargo clippy --workspace --all-targets
topcoat fmt --rustfmt                # the formatter (see below)
./build.sh                           # reproduce the Vercel artifacts
cargo run -p migration -- up         # apply migrations
cargo run --example set_password -- you@example.org --admin   # password login
```

Running `target/debug/main` directly needs a matching bundle first:
`topcoat asset bundle --bin main`. Stop a stray server with `pkill -x main`.

## Formatting

- Use **`topcoat fmt --rustfmt`**: it runs rustfmt and then formats `view!`,
  `attributes!` and other macro bodies.
- Plain `cargo fmt` disagrees with it on macro bodies. Running `cargo fmt`
  after `topcoat fmt` undoes the macro formatting, so don't gate on
  `cargo fmt --check`.
- `topcoat fmt --check` keeps flagging `src/components/checkbox.rs` and
  `src/components/toast.rs` even right after formatting (the formatter is not
  idempotent there). Ignore them.

## Runtime expressions (`$(…)`) quirks

The expression language is a typed subset of Rust, translated to JS. What bit
us (here and in tsc-links):

- **No `&&` / `||`.** Use nested `if`: `if a { b } else { false }`.
- **No `let _ = …`.** Only plain identifiers: `let _js = …`.
- **`raw!` as a statement needs a Rust fallback**, otherwise it lowers to
  `panic!()` and breaks the next statement: `let _js = raw!("js…", ());`.
- **Inside `raw!` JS, `${x}` is a runtime wrapper, not a JS value.** Strings:
  read with `${s}.toString()`, return a string as
  `new (${s}.constructor)(…)`. Events: the DOM event is `${e}.inner`.
- **`.read()` on a record's `bool`/integer field gives a reference** that
  won't type-check in conditions. Use `.get().field` for those.
- `String::contains` wants `&str`: write `hay.contains(query.trim())`.
- Every branch of an `if` must produce the same type; for text that differs
  by mode, render two `<span :hidden=…>` instead.
- Procedure errors can't be inspected in the browser, so procedures return
  `Result<Result<T, String>>` and the inner `Err` is the user-facing message.

## `view!` quirks

- Boolean attributes need a value: `required=""`, `disabled=""`.
- Temporaries passed to component props don't live long enough: hoist them
  into a `let` before `Ok(view! { … })`.
- `:value=$(sig.get())` sets the live value whenever the signal changes; plain
  `value=` is only a default.
- **Never put a `display` utility (`flex`, `grid`, …) on a popover / dropdown
  panel's own `attrs`**: it overrides the browser's hidden state for closed
  `[popover]` elements, so the panel shows on every page load. Wrap the
  content in an inner `<div class="flex …">`.

## Data flow patterns

- **Refresh after a write:** `links_section` reads a `version` signal on the
  server. After a procedure succeeds, the handler calls `version.increment()`,
  which re-renders on the server (signals keep their values).
- **Toasts:** one `Toast` record signal per page, rendered by `toaster` below
  the sticky header (top-right; placed under the header so it never covers the
  account / theme buttons). Bump `seq` on every new toast.
- **Search / column toggles** are browser-only signals; rows and cells get
  `:hidden`. The "No links found." row is a second `<tbody class=
  "filter-empty">`, shown by CSS when every row is hidden (`styles.css`).
- Procedures are served at `/_topcoat/runtime/procedures/<hash>`, so they
  skip page guards: **every procedure and form route must call
  `require_admin(cx)`** (or be one of the sign-in routes).

## Router quirks

- Routing misses reach layers as `Err(NotFoundError)`, not a 404 response,
  and only *pathless* layers see them: register them with
  `LayerFn::new(None::<&Path>, f)` (see `not_found` in `app.rs`).
- `query_params::<T>(cx)?` fails to compile in pages (the error borrows
  `cx`); `match` on it instead.
- A `#[route]` function can't share its name with an imported module (the
  macro generates a module of that name): the redirect handlers are `get`.

## Auth and sessions

- `topcoat::session` issues the token cookie (`__Host-session`, `Secure`,
  `HttpOnly`, `SameSite=Lax`, 7 days). We store only its SHA-256 hash (hex) in
  `session.token_hash` (`features/auth/sessions.rs`). Browsers accept
  `Secure` cookies on `http://localhost`, so local dev works over HTTP.
- `current_user` is memoized per request; banned users count as signed out.
  `role == "admin"` is required for the admin UI and every procedure.
- **Cookies can only be set before the response starts streaming; writing
  later panics.** So sliding expiry (`sessions::refresh_if_due`, at most once
  a day) runs in `gate()`, which pages must call at the top of the handler,
  never from components.
- Sign-in / sign-out are form posts (`/api/auth/sign-in`,
  `/api/auth/sign-out`) that redirect to `/`. Errors use `/?error=<code>`
  (the convention the OAuth callbacks always had); the sign-in card shows the
  code with `_` → space. A failed password sign-in remembers the email in a
  5-minute `sign_in_email` cookie to refill the form.
- OAuth state (CSRF state, PKCE verifier, OIDC nonce) is a **private**
  (encrypted) cookie `oauth_ctx` on `Path=/api/auth`, 10 minutes. The key is
  derived from `JWT_SECRET` (name kept from the JWT era).
- Public sign-up is disabled. Create or reset password logins with
  `cargo run --example set_password -- <email> [--admin]`.
- A provider whose `*_CLIENT_ID` / `*_CLIENT_SECRET` is unset is hidden on the
  sign-in screen. Callback URLs use `AUTH_BASE_URL` (or `FRONTEND_URL`), else
  the request origin.

## Assets

- Tailwind CSS (compiled from `styles.css` by `build.rs`), the Topcoat runtime
  script and icons are Topcoat *assets*, served at `/_topcoat/assets/*` from a
  bundle directory (`manifest.toml` + content-hashed files), not embedded.
- `topcoat dev` / `topcoat asset bundle --bin main` write the bundle to
  `target/<profile>/assets/`; the Vercel function loads `dist/assets/`.
- A bundle must come from the same build as the binary that serves it.

## Deployment (Vercel)

- Pushes to `main` deploy production (GitHub integration), region `sin1`.
  `vercel deploy` makes a preview from the working tree.
- `build.sh` runs before Vercel's own `cargo build --release --bin vercel`. It
  builds the binary and runs `tools/asset-bundle` to write `dist/assets/`,
  which `includeFiles` ships with the function.
- `api/vercel.rs` adapts `Router::handle` to `vercel_runtime` directly and
  streams response bodies through a channel (Topcoat's body is `!Sync`). No
  axum.
- `vercel.json` needs an explicit `/` rewrite: `/:path*` does not match the
  root. Files in `public/` (`favicon.ico`, `robots.txt`) are served by the CDN
  before the rewrite.
- Previews are behind Vercel Authentication: probe them with
  `vercel curl <path> --deployment <url>`.
- OAuth sign-in only works on hosts whose callback URL is registered with the
  provider (production); password sign-in works anywhere.
