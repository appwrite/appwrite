---
title: Rust types for Auth, Emails and Validators
date: 2026-11-30
tag: Release
packages: auth, emails, query, validators
---

`utopia-auth`, `utopia-emails`, `utopia-query` and `utopia-validators` are at `0.1.1`.

- [`utopia-auth`](/auth) has a `service` feature with password hashes (Argon2id, bcrypt, scrypt, phpass and more), JSON Web Tokens signed with HS256 or RS256, OAuth2 and passkeys.
- [`utopia-emails`](/emails) has a `service` feature with address parsing and the email validators as Rust types.
- [`utopia-validators`](/validators) has an `object` feature with the validators as Rust values, for text, numbers, URLs, hostnames, IP addresses and combinations of them.
- [`utopia-query`](/query) adds `Builder::bulk_insert_sparse` for ClickHouse, where each row keeps only its own columns. A SQLite query no longer gets its `ESCAPE` clause twice.
