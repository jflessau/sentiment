FROM clux/muslrust:stable AS builder

RUN apt-get -yq update && apt-get -yqq install openssh-client

# cache dependencies

COPY Cargo.toml .
COPY Cargo.lock .
RUN mkdir src
RUN echo 'fn main() {println!("hi");}' >> src/main.rs \
    && cargo build --target x86_64-unknown-linux-musl --release

# build

RUN rm src/main.rs
COPY src src
RUN touch src/main.rs \
    && cargo build --target x86_64-unknown-linux-musl --release

# smaller base image

FROM alpine
COPY --from=builder /volume/target/x86_64-unknown-linux-musl/release/sentiment /
RUN mkdir data

USER 10001:10001

ENTRYPOINT ["./sentiment"]
