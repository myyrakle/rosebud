# RouterOS 컨테이너용. 결과 이미지는 정적 바이너리 하나뿐이고, 실행 중 아무것도 내려받지 않는다.
FROM --platform=$BUILDPLATFORM node:24-alpine AS web
WORKDIR /src/web
RUN npm install -g pnpm@12
COPY web/package.json web/pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile
COPY web/ ./
RUN pnpm build

FROM rust:1-alpine AS server
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
COPY --from=web /src/web/dist ./web/dist
RUN cargo build --release --locked && mkdir -p /out/data && cp target/release/rosebud /out/rosebud

FROM scratch
COPY --from=server --chown=65534:65534 /out/ /
USER 65534:65534
ENV HOST=0.0.0.0 PORT=8090 DATA_DIR=/data
VOLUME /data
EXPOSE 8090
ENTRYPOINT ["/rosebud"]
