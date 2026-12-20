check:
    cargo fmt
    cargo clippy -- --D warnings

build:
    docker buildx build --platform=linux/amd64 --progress=plain -t sentiment .

push:
    just build
    docker tag sentiment:latest ghcr.io/jflessau/sentiment:latest
    docker push ghcr.io/jflessau/sentiment:latest

rollout:
    just push
    kubectl -n sentiment rollout restart statefulset/sentiment
