use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

const ATTEMPT_WINDOW: Duration = Duration::from_secs(10 * 60);
const ATTEMPT_LIMIT: usize = 10;

#[derive(Clone)]
pub struct Session {
    pub user: String,
    /// 라우터에 그대로 보내는 `Basic ...` 값. 서버 메모리에만 있다.
    pub auth: String,
    created: Instant,
    last_seen: Instant,
}

/// 로그인 세션과 IP별 로그인 실패 기록. 서버를 다시 띄우면 모두 사라진다.
pub struct Sessions {
    idle: Duration,
    max: Duration,
    sessions: Mutex<HashMap<String, Session>>,
    attempts: Mutex<HashMap<String, Vec<Instant>>>,
}

impl Sessions {
    pub fn new(idle: Duration, max: Duration) -> Self {
        Self {
            idle,
            max,
            sessions: Mutex::default(),
            attempts: Mutex::default(),
        }
    }

    pub fn max_age(&self) -> Duration {
        self.max
    }

    pub fn idle(&self) -> Duration {
        self.idle
    }

    fn expired(&self, s: &Session, now: Instant) -> bool {
        now - s.last_seen > self.idle || now - s.created > self.max
    }

    pub fn create(&self, user: String, auth: String) -> String {
        let mut raw = [0u8; 32];
        getrandom::fill(&mut raw).expect("난수를 만들 수 없음");
        let sid = URL_SAFE_NO_PAD.encode(raw);
        let now = Instant::now();
        self.sessions.lock().unwrap().insert(
            sid.clone(),
            Session {
                user,
                auth,
                created: now,
                last_seen: now,
            },
        );
        sid
    }

    pub fn get(&self, sid: &str) -> Option<Session> {
        let mut sessions = self.sessions.lock().unwrap();
        let now = Instant::now();
        let s = sessions.get_mut(sid)?;
        if self.expired(s, now) {
            sessions.remove(sid);
            return None;
        }
        s.last_seen = now;
        Some(s.clone())
    }

    pub fn remove(&self, sid: &str) -> Option<Session> {
        self.sessions.lock().unwrap().remove(sid)
    }

    pub fn sweep(&self) {
        let now = Instant::now();
        self.sessions.lock().unwrap().retain(|_, s| !self.expired(s, now));
        self.attempts
            .lock()
            .unwrap()
            .retain(|_, list| list.iter().any(|t| now - *t < ATTEMPT_WINDOW));
    }

    pub fn too_many_attempts(&self, ip: &str) -> bool {
        let now = Instant::now();
        let mut attempts = self.attempts.lock().unwrap();
        let list = attempts.entry(ip.to_string()).or_default();
        list.retain(|t| now - *t < ATTEMPT_WINDOW);
        list.len() >= ATTEMPT_LIMIT
    }

    pub fn record_failure(&self, ip: &str) {
        self.attempts
            .lock()
            .unwrap()
            .entry(ip.to_string())
            .or_default()
            .push(Instant::now());
    }

    pub fn clear_failures(&self, ip: &str) {
        self.attempts.lock().unwrap().remove(ip);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locks_out_after_limit() {
        let s = Sessions::new(Duration::from_secs(60), Duration::from_secs(600));
        for _ in 0..ATTEMPT_LIMIT {
            assert!(!s.too_many_attempts("1.2.3.4"));
            s.record_failure("1.2.3.4");
        }
        assert!(s.too_many_attempts("1.2.3.4"));
        assert!(!s.too_many_attempts("5.6.7.8"));
        s.clear_failures("1.2.3.4");
        assert!(!s.too_many_attempts("1.2.3.4"));
    }

    #[test]
    fn idle_session_expires() {
        let s = Sessions::new(Duration::ZERO, Duration::from_secs(600));
        let sid = s.create("admin".into(), "Basic x".into());
        std::thread::sleep(Duration::from_millis(5));
        assert!(s.get(&sid).is_none());
    }
}
