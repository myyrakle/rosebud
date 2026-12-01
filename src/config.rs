use std::{env, fs, path::PathBuf, time::Duration};

/// 환경변수(또는 작업 디렉터리의 `.env`)에서 읽는 설정.
pub struct Config {
    pub router: String,
    pub host: String,
    pub port: u16,
    pub data_dir: PathBuf,
    pub session_idle: Duration,
    pub session_max: Duration,
    pub cookie_secure: bool,
    /// 라우터 www-ssl 이 자체 서명 인증서일 때 검증을 끈다.
    pub router_insecure_tls: bool,
    /// 라우터 인증서(또는 그 CA) PEM 경로. 자체 서명 인증서를 검증을 끄지 않고 믿을 때 쓴다.
    pub router_ca_file: Option<PathBuf>,
}

impl Config {
    pub fn load() -> Self {
        load_dotenv();
        let num = |key: &str, default: u64| env::var(key).ok().and_then(|v| v.parse().ok()).unwrap_or(default);
        Self {
            router: env::var("ROUTER_URL")
                .unwrap_or_else(|_| "http://192.168.88.1".into())
                .trim_end_matches('/')
                .to_string(),
            host: env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into()),
            port: num("PORT", 8090) as u16,
            data_dir: env::var("DATA_DIR").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("data")),
            session_idle: Duration::from_secs(num("SESSION_IDLE_MIN", 30) * 60),
            session_max: Duration::from_secs(num("SESSION_MAX_HOURS", 12) * 3600),
            cookie_secure: env::var("COOKIE_SECURE").as_deref() == Ok("1"),
            router_insecure_tls: env::var("ROUTER_INSECURE_TLS").as_deref() == Ok("1"),
            router_ca_file: env::var("ROUTER_CA_FILE").ok().filter(|v| !v.is_empty()).map(PathBuf::from),
        }
    }
}

/// `.env` 의 `KEY=value` 줄을 이미 설정되지 않은 환경변수로 넣는다.
fn load_dotenv() {
    let Ok(text) = fs::read_to_string(".env") else { return };
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let key = key.trim();
        if key.is_empty() || !key.chars().all(|c| c.is_ascii_uppercase() || c == '_') || env::var_os(key).is_some() {
            continue;
        }
        // SAFETY: 서버 스레드를 띄우기 전, main 시작 직후 한 번만 호출한다.
        unsafe { env::set_var(key, value.trim()) };
    }
}
