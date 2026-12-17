# webpnt

A web testing adapter for people and MCP agents. Measure requests, rendering and interaction across a browser journey.

**Built for humans and agents.** Choose which pages an agent can visit and inspect the timings for each step. The goal is repeatable tests for any web stack from any agent. Browser journeys currently require Chrome and Node.js.

**Open by default.** Choose the target aliases. Press **3gt** in the viewer to monitor work and **X** to stop before the next step. Agents can run confirmed tests by default. Use --deny-bench to block requests or daily-limits.json to cap HTTP probes and browser page visits per target.

**One Rust stack.** We aim to reach every operating system and architecture, including the web through WebAssembly. See the [release assets](https://github.com/ls-ads/webpnt/releases) for current builds.

**First run** · [Compare a preview with production](first-run.md)

[Installation](install.md) · [Releases](https://github.com/ls-ads/webpnt/releases) · [Changes](../CHANGELOG.md)

## Guides

- [install](install.md)
- [journeys](journeys.md)
- [operations](operations.md)
