check:
    cargo fmt
    cargo clippy -- --D warnings

build:
    docker buildx build --platform=linux/amd64 -t sentiment .

push:
    just build
    docker tag sentiment:latest ghcr.io/jflessau/sentiment:latest
    docker push ghcr.io/jflessau/sentiment:latest
