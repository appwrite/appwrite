# Utopia for Rust

The site of the Utopia libraries in Rust, and of Appwrite's move onto them: a TanStack Start app designed as a printed engineering catalogue (warm paper and ink, the wordmark's red dot as the one accent, Archivo titles, Geist text, Geist Mono code and labels, square corners and hairline rules; tokens in `src/styles.css`).

The site is about the crates, for Rust developers: the home page (the latest release, the crates, their API, examples and source in figures, and Appwrite drawn as a circuit board of the crates its parts are built from, `src/components/Factory.tsx`), the catalog by category, and a page per crate with its getting started guide, overview, modules and items. Libraries still only in PHP are not listed there.

Everything about PHP is on one page, **Rust vs PHP** (`/vs-php`): how far each Utopia library has moved from PHP to Rust, the benchmarks against PHP, one API in both languages, and how a library moves (`content/vs-php.md`). Each library's status is **Rust** (the extension serves it and no PHP is left), **Partly Rust**, **Rust, switchable** (served when switched on, PHP kept to fall back to) or **PHP**. `/vs-php/<lib>` holds a library's classes on each side, its benchmarks and its examples beside their PHP twins. `/benchmarks` and `/<lib>/benchmarks` redirect there.

The **Map** (`/map`) draws every crate and Appwrite as a chord, grouped by category, with a ribbon for each Cargo dependency and for each crate Appwrite imports. The **Changelog** (`/changelog`) is one Markdown file per entry in `content/changelog/`, named by its date: `2026-12-30.md`, then `2026-12-30-1.md` for the next entry that day, which sorts first (frontmatter: `title`, `date`, optional `tag`, comma-separated `packages`). **Contributing** (`/contributing`) is `content/contributing.md`, one section per `## ` heading.

## Share cards

Every page carries Open Graph and Twitter tags (`src/lib/share.ts`). The site-wide cover is `public/og.png`: the logo and the tagline, drawn by hand. Each library and category has its own card, with its category, title, crate, description and counts, rendered by `bun run og` (`scripts/og.tsx`: satori lays it out in the site's fonts from `scripts/og/fonts`, resvg rasterises it) into `public/og/`, which is not committed; `bun run build` runs it first. Image addresses are absolute, on the site's public address (`SITE` in `src/lib/share.ts`, <https://utopia-rs.dev>).

## Run

```bash
cd apps/utopia/docs
bun install
bun run generate
bun run dev
```

The app serves on <http://localhost:3200>. `bun run generate` (`scripts/generate.ts`) writes `data/` (not committed); `bun run build` runs it first, then `bun run start` serves the production build. It needs the whole repository and network access to docs.rs and crates.io (and to GitHub, for the crates' stars), not Rust; rustdoc JSON is cached in `node_modules/.cache/rustdoc`. A crate not yet on crates.io is left off the site until its release; one whose documentation docs.rs failed to build is listed without its modules and items.

## Deploy

<https://utopia-rs.dev> (also <https://utopia-docs.appwrite.network>) is Appwrite Sites: project `utopia`, site `docs`, connected to this repository's `main`. Sites builds from the repository root, because the generator reads the whole repository: install `bun install --frozen-lockfile --cwd apps/utopia/docs`, build `bun run --cwd apps/utopia/docs build` (one shell runs both, so neither can `cd`), output `./apps/utopia/docs/dist/client`. A push to `main` that touches a source of the site deploys it.

## Where the content comes from

| Content | Source |
|---|---|
| Libraries | the crates in `crates/utopia/*` (their `Cargo.toml`), `packages/*`, and the `utopia-php/*` packages in `composer.lock`; the ones in `unlisted` in `content/categories.json` are left off |
| Debug only | `debug` in `content/categories.json`: libraries listed only while the hidden debug menu is open (type `pink` anywhere but a text field; again to close). Their pages exist, their names and cards show in purple, and the site-wide figures never count them |
| Category | a crate's `[package.metadata.utopia]` `category` in its `Cargo.toml`, one of the categories `content/categories.json` defines (the build fails otherwise); for a library still only in PHP, the `libraries` map in that file |
| Status | the library's `Library` in `crates/extension/src` (stable, or `switchable: true`), and whether its PHP package still declares classes |
| PHP classes served from Rust | `crates/extension/tests/libraries.expected`, matched to packages by their PSR-4 namespaces |
| Size | lines in the crate's `src/` and in the PHP package's `src/` |
| Overview, modules, items, examples | the crate's rustdoc JSON from docs.rs (`https://docs.rs/crate/<name>/<version>/json`); the crate docs' closing `# PHP` section goes to the library's vs PHP page instead |
| Getting started | `guide.md` next to the crate's `Cargo.toml` |
| GitHub repository and stars | the crate's mirror, `utopia-rs/<name>` (its package name without `utopia-`), where its release pushes it, and that repository's stars from the GitHub API at build time; left off when GitHub does not answer |
| Benchmarks | `tests/compat/<lib>/bench.json` from `bin/compat bench`, else the snapshot in `content/benchmarks/<lib>.json` |
| Dependencies and the map | the crates' manifests and `Cargo.lock`, the packages' `composer.json`, and the Appwrite server's imports in `app/` and `src/Appwrite` |
| The home page's board | each part of Appwrite (API modules, workers, schedulers, realtime, MQTT) with the libraries its files import |

## Writing the crate docs

The crate's `//!` docs describe it for a Rust developer: what it does and how to use it, with no PHP in the prose. Everything about the PHP library it replaces (the package, the `| PHP | Rust |` table of classes and methods, where behaviour differs) goes in one closing section headed `# PHP`, which the site moves to the library's vs PHP page. Rust examples keep their PHP twin right after them, as below; the crate's pages show the Rust alone.

## Writing examples

Put an example in a doc comment as a Rust code block, and its PHP twin right after it:

````rust
/// `getHost()`.
///
/// ```
/// use utopia_dsn::Dsn;
///
/// let dsn = Dsn::parse("redis://cache:6379")?;
/// assert_eq!(dsn.host(), "cache");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// ```php
/// use Utopia\DSN\DSN;
///
/// echo (new DSN('redis://cache:6379'))->getHost(), "\n"; // cache
/// ```
pub fn host(&self) -> &str
````

The Rust block is a doctest: `cargo test` compiles and runs it. The page shows it as written and copies the complete program (rustdoc's rules: `# ` lines hidden, wrapped in `fn main`). The PHP block is shown beside it on the library's vs PHP page, as the call Appwrite makes; the extension answers it from the same crate. The crate's own pages show the Rust alone.

## Writing a getting started guide

A crate gets a **Getting started** section from `guide.md` next to its `Cargo.toml`: a short introduction, then one `## ` section per task ("Read options from the query string"), each with a sentence of context, a Rust example and its PHP twin, written exactly as above. The page keeps the guide's order and lists its sections under "On this page". The crate compiles the guide into its doctests, so `cargo test` runs every Rust example in it:

```rust
/// The getting started guide (`guide.md`), compiled and run with the doctests.
#[cfg(doctest)]
#[doc = include_str!("../guide.md")]
pub struct GettingStarted;
```

See [`crates/utopia/dsn/guide.md`](../../../crates/utopia/dsn/guide.md).
