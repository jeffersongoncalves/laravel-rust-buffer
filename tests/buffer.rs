use laravel::config::Env;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_rust_buffer::{Buffer, BufferConfig, BufferError, NewUpdate, Page};
use serde_json::json;

fn buffer() -> Buffer {
    Buffer::new(BufferConfig {
        access_token: "tok".into(),
        ..BufferConfig::default()
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[tokio::test]
async fn calls_the_api() {
    app()
        .scope(async || {
            let http = client::fake().with("*", json!({ "success": true }));
            let buffer = buffer();
            buffer.profiles().list().await?;
            buffer
                .updates()
                .pending(
                    "p1",
                    Page {
                        count: Some(5),
                        ..Page::default()
                    },
                )
                .await?;
            buffer
                .updates()
                .create(&NewUpdate {
                    profile_ids: vec!["p1".into(), "p2".into()],
                    text: "Hello".into(),
                    now: true,
                    ..NewUpdate::default()
                })
                .await?;

            let sent = http.sent();
            assert_eq!(sent[0].url(), "https://api.bufferapp.com/1/profiles.json");
            assert_eq!(sent[0].header("authorization"), Some("Bearer tok"));
            assert_eq!(
                sent[1].url(),
                "https://api.bufferapp.com/1/profiles/p1/updates/pending.json?count=5"
            );
            assert_eq!(
                sent[2].url(),
                "https://api.bufferapp.com/1/updates/create.json"
            );
            assert_eq!(
                sent[2].body(),
                b"profile_ids%5B%5D=p1&profile_ids%5B%5D=p2&text=Hello&now=true"
            );
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn reports_errors() {
    app()
        .scope(async || {
            let _http = client::fake().with(
                "*",
                client::response()
                    .status(403)
                    .json(json!({ "error": "Permission denied" })),
            );
            match buffer().updates().share("u1").await {
                Err(BufferError::Api {
                    status, message, ..
                }) => {
                    assert_eq!((status, message.as_str()), (403, "Permission denied"));
                }
                other => panic!("{other:?}"),
            }
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
