![Laravel Rust Buffer](banners/laravel-rust-buffer.png)

# Laravel Rust Buffer

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-buffer?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-buffer/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-buffer/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-buffer/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-buffer?style=flat-square)](LICENSE.md)

[Buffer](https://buffer.com/) API client for [Laravel for Rust](https://laravel.com/rust): user, profiles and posting schedules, pending and sent updates, and creating, editing, sharing, deleting and shuffling posts.

Rust port of [jeffersongoncalves/laravel-buffer](https://github.com/jeffersongoncalves/laravel-buffer). The PHP package throws on a failed call; here it's an `Err`.

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-buffer = { git = "https://github.com/jeffersongoncalves/laravel-rust-buffer" }
```

```rust
providers.add(laravel_rust_buffer::BufferServiceProvider);
```

| Env | Default | |
|---|---|---|
| `BUFFER_ACCESS_TOKEN` | empty | Sent as a bearer token |
| `BUFFER_BASE_URL` | `https://api.bufferapp.com/1` | |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_buffer::{Buffer, NewUpdate, Page};

async fn post(buffer: Inject<Buffer>) -> laravel::Result<()> {
    let profiles = buffer.profiles().list().await?;
    buffer
        .updates()
        .create(&NewUpdate {
            profile_ids: vec!["5f1c...".into()],
            text: "New release out!".into(),
            scheduled_at: Some("2026-12-10T12:00:00Z".into()),
            ..NewUpdate::default()
        })
        .await?;
    let queue = buffer.updates().pending("5f1c...", Page { count: Some(20), ..Page::default() }).await?;
    Ok(())
}
```

| Call | |
|---|---|
| `info()`, `user()`, `deauthorize()` | |
| `profiles()` | `list`, `get(id)`, `schedules(id)` |
| `updates()` | `get(id)`, `pending(profile, page)`, `sent(profile, page)`, `create(&NewUpdate)`, `update(id, text, scheduled_at)`, `share(id)`, `destroy(id)`, `shuffle(profile)` |

POSTs are form-encoded, as Buffer expects. Every call returns the API's JSON as `serde_json::Value`; `get`/`post` reach any other endpoint.

## Errors

`Result<Value, BufferError>`: `Api { status, message, body }` with Buffer's `error` or `message`, `Http(..)`.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
