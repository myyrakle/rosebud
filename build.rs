// 화면(web/dist)은 rust-embed 가 컴파일할 때 바이너리에 넣는다.
// 화면을 아직 빌드하지 않았으면 안내 페이지 하나만 넣어 cargo build·test 가 깨지지 않게 한다.
use std::{fs, path::Path};

fn main() {
    let dist = Path::new("web/dist");
    println!("cargo:rerun-if-changed=web/dist");
    if !dist.join("index.html").exists() {
        fs::create_dir_all(dist).expect("web/dist 를 만들 수 없음");
        fs::write(
            dist.join("index.html"),
            "<!doctype html><meta charset=utf-8><title>rosebud</title>\
             <p>화면이 빌드되지 않았습니다. <code>make build</code> 로 다시 빌드하세요.</p>",
        )
        .expect("안내 페이지를 쓸 수 없음");
    }
}
