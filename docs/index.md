# webpnt

A web testing adapter for people and MCP agents. Measure requests, rendering and interaction across a browser journey.

**Built for humans and agents.** Choose which pages an agent can visit and inspect the timings for each step. The goal is repeatable tests for any web stack from any agent. Browser journeys currently require Chrome and Node.js.

**Open by default.** Choose the target aliases. Press **3gt** in the viewer to monitor work and **X** to stop before the next step. Agents can run confirmed tests by default. Use --deny-bench to block requests or daily-limits.json to cap HTTP probes and browser page visits per target.

**One Rust stack.** [Open Webpnt in your browser](https://datapnt.com/playground/webpnt/) to inspect a local HAR or journey JSON in the Rust viewer compiled to WebAssembly. This viewer is read-only. Running tests, monitoring agents and stopping runs require the desktop app. See [desktop releases](https://github.com/ls-ads/webpnt/releases).

## Inspect a browser report

Open a Webpnt journey JSON file or a browser HTTP archive (HAR). The
viewer reads the first 500 entries of a HAR. Keep archives private since
they can contain cookies, request headers and response bodies.

- Press `1gt` for Status to compare recorded timings by route. A dash means
  a missing measurement. HAR imports show the recorded wait time under
  TTFB. A network archive alone cannot measure LCP, INP or CLS.
- Press `2gt` for Plan to follow the steps in order. Use `/` to search for a
  route, press `Enter`, then use `n` and `N` to visit matches.
- Press `3gt` for Activity to inspect recorded response sizes and status
  codes. Press `?` for shortcuts.

Opening the report does not replay any requests. Pressing `X` in Activity
cannot interrupt a desktop benchmark. Use the native viewer to monitor or
stop a live run.

**First run** · [Compare a preview with production](first-run.md)

[Installation](install.md) · [Releases](https://github.com/ls-ads/webpnt/releases) · [Changes](../CHANGELOG.md)

## Guides

- [install](install.md)
- [journeys](journeys.md)
- [operations](operations.md)
