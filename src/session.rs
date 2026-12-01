use std::{
    collections::{HashMap, VecDeque},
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
    /// 세션별 시계열 표본(트래픽·CPU 그래프). (세션, 이름) 마다 화면이 열려 있는 동안 쌓인다.
    traffic: Mutex<HashMap<(String, &'static str), VecDeque<Sample>>>,
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    /// 유닉스 시각(초).
    pub t: i64,
    /// 첫째 값(트래픽이면 다운로드, 시스템이면 CPU).
    pub a: f64,
    /// 둘째 값(업로드, 메모리).
    pub b: f64,
}

/// 그래프에 남기는 표본 수(2초 간격이면 3분).
pub const SAMPLES: usize = 90;

impl Sessions {
    pub fn new(idle: Duration, max: Duration) -> Self {
        Self {
            idle,
            max,
            sessions: Mutex::default(),
            attempts: Mutex::default(),
            traffic: Mutex::default(),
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
        self.traffic.lock().unwrap().retain(|(s, _), _| s != sid);
        self.sessions.lock().unwrap().remove(sid)
    }

    /// 표본을 쌓고 지금까지의 표본을 돌려준다. min_gap 초보다 촘촘한 요청(여러 탭)은 마지막 표본을 바꾼다.
    pub fn push_sample(&self, sid: &str, key: &'static str, s: Sample, min_gap: i64) -> Vec<Sample> {
        let mut traffic = self.traffic.lock().unwrap();
        let q = traffic.entry((sid.to_string(), key)).or_default();
        // 같은 구간 안의 요청은 값만 바꾸고 구간 시작 시각은 그대로 둔다(시각이 계속 밀리지 않게).
        match q.back_mut() {
            Some(last) if s.t - last.t < min_gap => {
                last.a = s.a;
                last.b = s.b;
            }
            _ => q.push_back(s),
        }
        while q.len() > SAMPLES {
            q.pop_front();
        }
        q.iter().copied().collect()
    }

    pub fn samples(&self, sid: &str, key: &'static str) -> Vec<Sample> {
        self.traffic
            .lock()
            .unwrap()
            .get(&(sid.to_string(), key))
            .map(|q| q.iter().copied().collect())
            .unwrap_or_default()
    }

    pub fn sweep(&self) {
        let now = Instant::now();
        let mut sessions = self.sessions.lock().unwrap();
        sessions.retain(|_, s| !self.expired(s, now));
        self.traffic.lock().unwrap().retain(|(sid, _), _| sessions.contains_key(sid));
        drop(sessions);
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
