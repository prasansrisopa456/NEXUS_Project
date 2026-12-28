# The server of the HTTP benchmark in Elixir, on Bandit, the server that
# Phoenix uses: a process for every connection. It listens on this
# machine only, on the port in the environment variable `PORT`, and
# answers `GET /hello?name=...` as `examples/http/server.nx` does.
# For `benchmarks/broadcast.py` it also answers `GET /events` and
# `GET /publish?n=...` as `benchmarks/broadcast/server.nx` does: the
# process of each stream is in a `Registry`, and a publish sends the
# event to all of them.
# For `benchmarks/broadcast.py --websocket` it answers `GET /ws?room=...`
# and `GET /publish?room=...&n=...` as `benchmarks/rooms/server.nx` does:
# the process of each socket is in the same `Registry`, under its room.
defmodule Bench.Socket do
  @behaviour WebSock

  @impl true
  def init(room) do
    {:ok, _} = Registry.register(Bench.Feed, {:room, room}, nil)
    {:ok, room}
  end

  @impl true
  def handle_in(_, state), do: {:ok, state}

  @impl true
  def handle_info({:message, message}, state), do: {:push, {:text, message}, state}
end

defmodule Bench.Plug do
  @behaviour Plug
  import Plug.Conn

  @impl true
  def init(options), do: options

  @impl true
  def call(%Plug.Conn{method: "GET", path_info: ["hello"]} = conn, _) do
    conn = fetch_query_params(conn)
    name = Map.get(conn.query_params, "name", "world")

    conn
    |> put_resp_content_type("text/plain")
    |> send_resp(200, ["Hello, ", name, "!\n"])
  end

  def call(%Plug.Conn{method: "GET", path_info: ["events"]} = conn, _) do
    {:ok, _} = Registry.register(Bench.Feed, :events, nil)

    conn
    |> put_resp_content_type("text/event-stream")
    |> put_resp_header("cache-control", "no-cache")
    |> send_chunked(200)
    |> stream()
  end

  def call(%Plug.Conn{method: "GET", path_info: ["ws"]} = conn, _) do
    %{query_params: %{"room" => room}} = fetch_query_params(conn)
    WebSockAdapter.upgrade(conn, Bench.Socket, room, timeout: 600_000)
  end

  def call(%Plug.Conn{method: "GET", path_info: ["publish"], query_string: "room=" <> _} = conn, _) do
    %{query_params: %{"room" => room, "n" => n}} = fetch_query_params(conn)
    padding = " ................................................................"
    message = IO.iodata_to_binary(["data: ", n, padding])

    Registry.dispatch(
      Bench.Feed,
      {:room, room},
      fn sockets -> for {pid, _} <- sockets, do: send(pid, {:message, message}) end,
      parallel: true
    )

    taken = Registry.count_match(Bench.Feed, {:room, room}, :_)
    send_resp(conn, 200, Integer.to_string(taken))
  end

  def call(%Plug.Conn{method: "GET", path_info: ["publish"]} = conn, _) do
    %{query_params: %{"n" => n}} = fetch_query_params(conn)
    padding = " ................................................................"
    message = IO.iodata_to_binary(["event: price\ndata: ", n, padding, "\n\n"])

    Registry.dispatch(
      Bench.Feed,
      :events,
      fn streams -> for {pid, _} <- streams, do: send(pid, {:event, message}) end,
      parallel: true
    )

    taken = Registry.count_match(Bench.Feed, :events, :_)
    send_resp(conn, 200, Integer.to_string(taken))
  end

  def call(conn, _), do: send_resp(conn, 404, "")

  # Until the client goes, which a write finds out.
  defp stream(conn) do
    receive do
      {:event, message} ->
        case chunk(conn, message) do
          {:ok, conn} -> stream(conn)
          {:error, _} -> conn
        end
    end
  end
end

defmodule Bench.Application do
  use Application

  @impl true
  def start(_, _) do
    port = String.to_integer(System.get_env("PORT", "8080"))
    server = {Bandit, plug: Bench.Plug, ip: {127, 0, 0, 1}, port: port, startup_log: false}
    feed = {Registry, keys: :duplicate, name: Bench.Feed, partitions: System.schedulers_online()}
    Supervisor.start_link([feed, server], strategy: :one_for_one)
  end
end
