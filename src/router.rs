use std::time::Duration;

use reqwest::{Certificate, Client, Method};
use serde_json::{Value, json};

/// 라우터 REST(`/rest/*`) 클라이언트. 서버가 접속하는 곳은 이 라우터 하나뿐이다.
pub struct Router {
    base: String,
    http: Client,
}

pub struct Reply {
    pub status: u16,
    pub json: Value,
}

impl Router {
    /// 인증서 루트는 OS 저장소를 쓰지 않고 바이너리에 든 Mozilla 루트 + `ROUTER_CA_FILE` 로만 검증한다.
    /// 컨테이너(scratch)에도 CA 파일이 없고, 실행 중 인증서를 내려받지도 않는다.
    pub fn new(base: String, insecure_tls: bool, extra_ca: Option<Certificate>) -> Self {
        let roots = webpki_root_certs::TLS_SERVER_ROOT_CERTS
            .iter()
            .filter_map(|der| Certificate::from_der(der).ok())
            .chain(extra_ca);
        let http = Client::builder()
            .timeout(Duration::from_secs(20))
            .tls_certs_only(roots)
            .tls_danger_accept_invalid_certs(insecure_tls)
            .build()
            .expect("HTTP 클라이언트를 만들 수 없음");
        Self { base, http }
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    pub async fn call(&self, auth: &str, method: Method, path: &str, body: Option<&Value>) -> Result<Reply, reqwest::Error> {
        let mut req = self
            .http
            .request(method, format!("{}/rest/{}", self.base, path))
            .header("authorization", auth)
            .header("content-type", "application/json");
        if let Some(body) = body {
            req = req.body(body.to_string());
        }
        let res = req.send().await?;
        let status = res.status().as_u16();
        let text = res.text().await?;
        let json = if text.is_empty() {
            Value::Null
        } else {
            serde_json::from_str(&text).unwrap_or_else(|_| json!({ "message": text }))
        };
        Ok(Reply { status, json })
    }
}
