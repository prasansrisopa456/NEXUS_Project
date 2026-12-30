# Everything that `benchmarks/http2.py` measures, built for Linux in one
# image, so that all of it runs on the same system and kernel.
FROM rust:trixie AS native
RUN apt-get update && apt-get install -y --no-install-recommends clang libssl-dev libnghttp2-dev pkg-config
WORKDIR /src
COPY . .
RUN cargo build --release --quiet
RUN mkdir /bench && export NEXUS_NO_CACHE=1 \
    && target/release/nexus build examples/http2/server.nx -o /bench/nexus-serve \
    && target/release/nexus build examples/http2/tls.nx -o /bench/nexus-serve-tls \
    && target/release/nexus build examples/http2/grpc.nx -o /bench/nexus-serve-grpc \
    && target/release/nexus build benchmarks/http2/client.nx -o /bench/nexus-client

FROM golang:trixie AS go
COPY benchmarks/http2/go /go/src/bench
RUN cd /go/src/bench && mkdir /bench && CGO_ENABLED=0 go build -o /bench/go-bench . && go version > /bench/go.version

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends nghttp2-client libnghttp2-14 libssl3t64 openssl python3 util-linux
COPY --from=native /bench /bench
COPY --from=go /bench /bench
COPY benchmarks/http2.py /bench/
CMD ["python3", "/bench/http2.py", "--inside"]
