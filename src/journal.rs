use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Mutex;

/// 라우터에 보낸 쓰기 요청 하나. 되돌리기에 쓰려고 바꾸기 전 값(`before`)을 같이 남긴다.
#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub ts: String,
    pub user: String,
    pub method: String,
    pub path: String,
    pub body: Value,
    pub before: Value,
    pub after: Value,
    pub ok: bool,
    pub error: Value,
    pub label: Option<String>,
    pub undone: bool,
}

/// `$DATA_DIR/changes.jsonl` 변경 기록. 한 줄에 하나씩 덧붙인다.
pub struct Journal {
    file: PathBuf,
    lock: Mutex<()>,
    /// 되돌리는 중인 기록 id. 같은 기록을 두 요청이 동시에 되돌리지 않게 먼저 차지한다.
    undoing: std::sync::Mutex<std::collections::HashSet<String>>,
}

impl Journal {
    pub fn open(dir: &Path) -> std::io::Result<Self> {
        fs::create_dir_all(dir)?;
        Ok(Self {
            file: dir.join("changes.jsonl"),
            lock: Mutex::new(()),
            undoing: Default::default(),
        })
    }

    /// 되돌리기를 시작할 때 기록을 차지한다. 이미 누가 되돌리는 중이면 false.
    pub fn claim(&self, id: &str) -> bool {
        self.undoing.lock().unwrap().insert(id.to_string())
    }

    pub fn release(&self, id: &str) {
        self.undoing.lock().unwrap().remove(id);
    }

    pub async fn read(&self) -> std::io::Result<Vec<Entry>> {
        let _guard = self.lock.lock().await;
        self.read_unlocked()
    }

    fn read_unlocked(&self) -> std::io::Result<Vec<Entry>> {
        let text = match fs::read_to_string(&self.file) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        Ok(text
            .lines()
            .filter(|l| !l.is_empty())
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect())
    }

    pub async fn append(&self, entry: &Entry) -> std::io::Result<()> {
        let _guard = self.lock.lock().await;
        let mut f = fs::OpenOptions::new().create(true).append(true).open(&self.file)?;
        writeln!(f, "{}", serde_json::to_string(entry)?)
    }

    pub async fn mark_undone(&self, id: &str) -> std::io::Result<()> {
        let _guard = self.lock.lock().await;
        let mut entries = self.read_unlocked()?;
        if let Some(e) = entries.iter_mut().find(|e| e.id == id) {
            e.undone = true;
        }
        let mut out = String::new();
        for e in &entries {
            out.push_str(&serde_json::to_string(e)?);
            out.push('\n');
        }
        let tmp = self.file.with_extension("jsonl.tmp");
        fs::write(&tmp, out)?;
        fs::rename(tmp, &self.file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str) -> Entry {
        Entry {
            id: id.into(),
            ts: "2026-01-01T00:00:00Z".into(),
            user: "admin".into(),
            method: "PATCH".into(),
            path: "ip/dhcp-server/lease/*1".into(),
            body: Value::Null,
            before: Value::Null,
            after: Value::Null,
            ok: true,
            error: Value::Null,
            label: None,
            undone: false,
        }
    }

    #[tokio::test]
    async fn append_read_and_mark_undone() {
        let dir = std::env::temp_dir().join(format!("rosebud-journal-{}", uuid::Uuid::new_v4()));
        let j = Journal::open(&dir).unwrap();
        assert!(j.read().await.unwrap().is_empty());
        j.append(&entry("a")).await.unwrap();
        j.append(&entry("b")).await.unwrap();
        j.mark_undone("a").await.unwrap();
        let all = j.read().await.unwrap();
        assert_eq!(all.len(), 2);
        assert!(all[0].undone && !all[1].undone);
        fs::remove_dir_all(dir).unwrap();
    }
}
