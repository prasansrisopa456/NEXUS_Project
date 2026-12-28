# Everything that `benchmarks/beam.py` and `benchmarks/broadcast.py`
# measure, built for Linux in one image, so that the servers run on the
# same system and kernel.
FROM rust:trixie AS native
RUN apt-get update && apt-get install -y --no-install-recommends clang
WORKDIR /src
COPY . .
RUN cargo build --release --quiet
RUN mkdir /bench \
    && (cd examples/http && NEXUS_NO_CACHE=1 ../../target/release/nexus build server.nx -o /bench/server_nexus) \
    && rustc -C opt-level=3 -o /bench/server_rust benchmarks/http/rust/server.rs \
    && NEXUS_NO_CACHE=1 target/release/nexus build benchmarks/broadcast/server.nx -o /bench/server_broadcast \
    && NEXUS_NO_CACHE=1 target/release/nexus build benchmarks/rooms/server.nx -o /bench/server_rooms

FROM golang:trixie AS go
COPY benchmarks/http /http
COPY benchmarks/broadcast/load.go /broadcast/load.go
RUN cd /broadcast && CGO_ENABLED=0 go build -o /bench/broadcast_load load.go
RUN cd /http/load && CGO_ENABLED=0 go build -o /bench/load load.go \
    && cd /http/go && CGO_ENABLED=0 go build -o /bench/server_go server.go \
    && go version > /bench/go.version

FROM elixir:slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates python3 procps
ENV MIX_ENV=prod
WORKDIR /beam
COPY benchmarks/beam/mix.exs benchmarks/beam/mix.lock* ./
RUN mix local.hex --force && mix local.rebar --force && mix deps.get
COPY benchmarks/beam/lib lib
RUN mix release --quiet
COPY --from=native /bench /bench
COPY --from=go /bench /bench
COPY benchmarks/idle.py benchmarks/beam.py benchmarks/broadcast.py /bench/
CMD ["python3", "/bench/beam.py", "--inside", "/results"]
