# The server of the HTTP benchmark in Elixir, on Bandit, the server that
# Phoenix uses: a process for every connection. It listens on this
# machine only, on the port in the environment variable `PORT`, and
# answers `GET /hello?name=...` as `examples/http/server.nx` does.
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

  def call(conn, _), do: send_resp(conn, 404, "")
end

defmodule Bench.Application do
  use Application

  @impl true
  def start(_, _) do
    port = String.to_integer(System.get_env("PORT", "8080"))
    server = {Bandit, plug: Bench.Plug, ip: {127, 0, 0, 1}, port: port, startup_log: false}
    Supervisor.start_link([server], strategy: :one_for_one)
  end
end
