#![allow(dead_code)]
//! Shared harness for the integration suites: a real SQLite database in the temp
//! directory, a small but complete org, and an in-process axum client.

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use shiftgrid::api::{router, AppState};
use shiftgrid::store;
use serde_json::Value;
use sqlx::SqlitePool;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use tower::ServiceExt;

static NEXT_DB: AtomicU64 = AtomicU64::new(0);

pub const MANAGER_ID: i64 = 1;
pub const ASHA: i64 = 10;
pub const BILAL: i64 = 11;
pub const CHEN: i64 = 12;
pub const DEV: i64 = 13;
pub const MONTH: &str = "2026-12";

pub struct TestApp {
    pub pool: SqlitePool,
    pub router: Router,
    db_path: PathBuf,
}

impl TestApp {
    pub async fn new() -> Self {
        let mut db_path = std::env::temp_dir();
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        let seq = NEXT_DB.fetch_add(1, Ordering::Relaxed);
        db_path.push(format!(
            "shiftgrid-test-{}-{stamp}-{seq}.db",
            std::process::id()
        ));
        let pool = store::init_db(db_path.to_str().expect("temp path is utf-8"))
            .await
            .expect("database initialises");
        let app = Self::seed(pool).await;
        Self { db_path, ..app }
    }

    async fn seed(pool: SqlitePool) -> Self {
        let mut test = Self {
            pool,
            router: Router::new(),
            db_path: PathBuf::new(),
        };
        test.exec("INSERT INTO pods (id, name, color) VALUES (1, 'Delta', '#8a8175')")
            .await;
        for (id, name, role, off) in [
            (MANAGER_ID, "Aisha Verma", "manager", ""),
            (ASHA, "Asha", "agent", "5"),
            (BILAL, "Bilal", "agent", "6"),
            (CHEN, "Chen", "agent", "6"),
            (DEV, "Dev", "agent", "5"),
        ] {
            test.exec(&format!(
                "INSERT INTO employees (id, name, email, pod_id, role, weekly_off_days, shift, joined_on)
                 VALUES ({id}, '{name}', 'e{id}@example.test', 1, '{role}', '{off}', 'general', '2025-01-06')"
            ))
            .await;
        }
        test.exec(
            "INSERT INTO brands (id, name, code, pod_id, color, calendar)
             VALUES (1, 'Acme', 'ACM', 1, '#e4572e', 'all_days'),
                    (2, 'Beta', 'BET', 1, '#3f88c5', 'all_days')",
        )
        .await;
        test.exec(
            "INSERT INTO processes (id, brand_id, name, code, min_weekday, min_weekend, min_holiday)
             VALUES (1, 1, 'Support', 'SUP', 1, 1, 0),
                    (2, 2, 'Sales', 'SAL', 1, 1, 0)",
        )
        .await;
        test.exec(
            "INSERT INTO assignments (employee_id, brand_id, process_id, is_primary)
             VALUES (10, 1, 1, 1), (11, 1, 1, 0), (12, 2, 2, 1), (13, 2, 2, 0)",
        )
        .await;
        let router = router(AppState {
            pool: test.pool.clone(),
            web_dir: "web/dist".into(),
            demo_reset: false,
        });
        test.router = router;
        test
    }

    pub async fn with_demo_reset(mut self) -> Self {
        self.router = router(AppState {
            pool: self.pool.clone(),
            web_dir: "web/dist".into(),
            demo_reset: true,
        });
        self
    }

    pub async fn exec(&self, sql: &str) {
        sqlx::query(sqlx::AssertSqlSafe(sql.to_string()))
            .execute(&self.pool)
            .await
            .expect(sql);
    }

    pub async fn scalar_i64(&self, sql: &str) -> i64 {
        sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(sql.to_string()))
            .fetch_one(&self.pool)
            .await
            .expect(sql)
    }

    pub async fn request(
        &self,
        method: Method,
        uri: &str,
        actor: Option<i64>,
        body: Option<Value>,
    ) -> Res {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(actor) = actor {
            builder = builder.header("x-actor-id", actor.to_string());
        }
        let request = match body {
            Some(value) => builder
                .header("content-type", "application/json")
                .body(Body::from(value.to_string()))
                .unwrap(),
            None => builder.body(Body::empty()).unwrap(),
        };
        let response = self
            .router
            .clone()
            .oneshot(request)
            .await
            .expect("router responds");
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("body collects")
            .to_bytes();
        Res {
            status,
            content_type: headers
                .get("content-type")
                .map(|v| v.to_str().unwrap_or_default().to_string())
                .unwrap_or_default(),
            body: bytes.to_vec(),
        }
    }

    pub async fn get(&self, uri: &str) -> Res {
        self.request(Method::GET, uri, None, None).await
    }

    pub async fn post(&self, uri: &str, body: Value) -> Res {
        self.request(Method::POST, uri, None, Some(body)).await
    }

    pub async fn post_as(&self, uri: &str, actor: i64, body: Value) -> Res {
        self.request(Method::POST, uri, Some(actor), Some(body)).await
    }

    pub async fn patch(&self, uri: &str, body: Value) -> Res {
        self.request(Method::PATCH, uri, None, Some(body)).await
    }

    pub async fn cleanup(self) {
        self.pool.close().await;
        for suffix in ["", "-wal", "-shm"] {
            let mut path = self.db_path.clone().into_os_string();
            path.push(suffix);
            let _ = std::fs::remove_file(PathBuf::from(path));
        }
    }
}

pub struct Res {
    pub status: StatusCode,
    pub content_type: String,
    pub body: Vec<u8>,
}

impl Res {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).to_string()
    }

    pub fn error(&self) -> String {
        self.json()["error"].as_str().unwrap_or_default().to_string()
    }
}

/// Generate a roster through the API and return its id.
pub async fn generate(app: &TestApp) -> i64 {
    let res = app
        .post(
            "/api/rosters/generate",
            serde_json::json!({ "month": MONTH, "strategy": "balanced" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "generate failed: {}", res.text());
    res.json()["rosterId"].as_i64().expect("rosterId in response")
}
