# <img src="docs/icon.svg" width="36" height="36" alt=""> webpnt

A web testing adapter for people and MCP agents. Measure requests, rendering and interaction across a browser journey.

**Built for humans and agents.** Choose which pages an agent can visit and inspect the timings for each step. The goal is repeatable tests for any web stack from any agent. Browser journeys currently require Chrome and Node.js.

**Open by default.** Choose the target aliases. Press **3gt** in the viewer to monitor work and **X** to stop before the next step. Agents can run confirmed tests by default. Use --deny-bench to block requests or daily-limits.json to cap HTTP probes and browser page visits per target.

**One Rust stack.** [Open Webpnt in your browser](https://datapnt.com/playground/webpnt/) to inspect a local HAR or journey JSON in the Rust viewer compiled to WebAssembly. This viewer is read-only. Running tests, monitoring agents and stopping runs require the desktop app. See [desktop releases](https://github.com/ls-ads/webpnt/releases).

Part of [datapnt](https://datapnt.com/tools/), with [gridpnt](https://github.com/ls-ads/gridpnt), [specpnt](https://github.com/ls-ads/specpnt), [filepnt](https://github.com/ls-ads/filepnt), [storypnt](https://github.com/ls-ads/storypnt), [modelpnt](https://github.com/ls-ads/modelpnt).

![Terminal output from a benchmark against a local fixture](docs/terminal.svg)

## What it does

- Follow a sequence of links in Chrome and measure LCP, INP and CLS at each step.
- Compare desktop and mobile layouts with standard or reduced motion.
- Measure new HTTP connections or reuse one after a warm-up.
- Report median and p95 first-byte and transfer times, payload size and failures.
- Compare automatic address selection with IPv4 or IPv6.
- Measure a virtual host through a loopback port forward.

## Install

Download the [alpha build](https://github.com/ls-ads/webpnt/releases/tag/v0.1.0-alpha) or build from source with Rust. Install curl 8.4 or newer on PATH.

```sh
cargo install --locked --git https://github.com/ls-ads/webpnt
```

## Quick start

With a development server already listening on port 8000, run

```sh
webpnt config set preview --url http://127.0.0.1:8000/
webpnt status
webpnt check preview
webpnt benchmark plan preview --samples 10
webpnt benchmark run preview --samples 10 --yes
webpnt benchmark run preview --samples 10 --mode reuse --yes --json
webpnt view preview
```

For browser tests install Chrome and Node.js 22+, run `webpnt browser install` and configure a [journey](docs/journeys.md). The HTTP commands work without this setup.

See [operations](docs/operations.md) for measurement details and instructions for comparing two environments.

## Monitor a run

Open `webpnt NAME` in the same profile and press `3gt` for Activity. One run per target can execute at a time. The view follows the latest run, including the client label, network confirmation, current step and final failure count. The client supplies its label.

Press uppercase `X` to request a stop before the next fresh HTTP sample or browser navigation. A connection-reuse batch is a single step. The request in flight can finish. The local Status view describes local permissions, while an agent should call `status` on its own MCP server.

## For agents

`webpnt install mcp-claude-code --print` previews the user registration. Omit `--print` to register. For other hosts, use `webpnt mcp` over stdio.

The CLI and MCP server share the same measurement operations. Start with `status`, then `plan_benchmark` for HTTP or `plan_journey` for Chrome. Send `confirm: true` to run the planned requests. Launch with `--deny-bench` to permit only local checks and planning.

## Security and privacy

The person configures the exact pages an agent can request. The agent receives timing data and aliases. HTTP probes discard responses and stop at redirects. Browser journeys execute the configured site in a fresh Chrome session. Shell access gives an agent the same authority as the person, so use the MCP server for a restricted agent. See [security](SECURITY.md).

## Documentation

- [Installation and MCP setup](docs/install.md)
- [Operations and metrics](docs/operations.md)
- [Browser journeys and Web Vitals](docs/journeys.md)
- [Changes](CHANGELOG.md)

## Licence

[GNU GPL version 3 only](LICENSE). The theme, installer, build metadata and workflow scaffolding adapt [Specpnt](https://github.com/ls-ads/specpnt/tree/83aab40e569e10708e021f045db365aa79bfaf88) under the same licence.
