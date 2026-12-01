.PHONY: build web check-offline test lint dev image image-arm64 image-amd64 clean

# 화면을 빌드한 뒤 바이너리에 넣는다. 결과: target/release/rosebud
build: web
	cargo build --release

web:
	cd web && pnpm install --frozen-lockfile && pnpm build
	./scripts/check-offline.sh

check-offline:
	./scripts/check-offline.sh

test:
	cargo test

lint:
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	cd web && pnpm lint

# 개발: 서버(8090)와 Vite(5173)를 같이 띄운다. 화면은 http://localhost:5173
dev:
	cargo run & (cd web && pnpm dev)

# RouterOS 컨테이너용 이미지 tar. 라우터에 올려 /container add file=... 로 설치한다.
image: image-arm64

image-arm64:
	docker buildx build --platform linux/arm64 -o type=docker,dest=rosebud-arm64.tar -t rosebud:latest .

image-amd64:
	docker buildx build --platform linux/amd64 -o type=docker,dest=rosebud-amd64.tar -t rosebud:latest .

clean:
	cargo clean
	rm -rf web/dist rosebud-*.tar
