.PHONY: build check-offline test lint dev mock image image-arm64 image-amd64 clean

# 결과: target/release/rosebud (화면·폰트·아이콘 포함 단일 바이너리)
build: check-offline
	cargo build --release

check-offline:
	./scripts/check-offline.sh

test:
	cargo test

lint: check-offline
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings

# 개발: 가짜 라우터(18080, admin/admin)와 서버(8090)를 같이 띄운다.
# 서버가 끝나면(오류 포함) 가짜 라우터도 끈다.
dev:
	@python3 scripts/mock/mock_router.py 18080 & mock=$$!; \
	trap 'kill $$mock 2>/dev/null; wait $$mock 2>/dev/null' EXIT INT TERM; \
	ROUTER_URL=http://127.0.0.1:18080 DATA_DIR=/tmp/rosebud-dev cargo run

mock:
	python3 scripts/mock/mock_router.py 18080

# RouterOS 컨테이너용 이미지 tar. 라우터에 올려 /container add file=... 로 설치한다.
image: image-arm64

image-arm64:
	docker buildx build --platform linux/arm64 -o type=docker,dest=rosebud-arm64.tar -t rosebud:latest .

image-amd64:
	docker buildx build --platform linux/amd64 -o type=docker,dest=rosebud-amd64.tar -t rosebud:latest .

clean:
	cargo clean
	rm -f rosebud-*.tar
