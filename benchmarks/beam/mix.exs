defmodule Bench.MixProject do
  use Mix.Project

  def project do
    [app: :bench, version: "0.1.0", elixir: "~> 1.18", deps: [{:bandit, "~> 1.0"}, {:websock_adapter, "~> 0.5"}]]
  end

  def application do
    [mod: {Bench.Application, []}, extra_applications: [:logger]]
  end
end
