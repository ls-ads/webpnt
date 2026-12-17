# Install Webpnt

Use the [rolling alpha](https://github.com/ls-ads/webpnt/releases/tag/v0.1.0-alpha) and verify the downloaded archive against SHA256SUMS.txt. Extract the executable onto PATH. Alternatively use a current stable Rust toolchain and run `cargo install --locked --git https://github.com/ls-ads/webpnt`. All platforms need curl 8.4+ with HTTP, HTTPS and compression support.

For Claude Code use `webpnt install mcp-claude-code`. The default registration is per user. Use `--scope project` to register in the current project, `--print` to preview or `--replace` to replace a conflicting registration. For OpenCode use `webpnt install mcp-opencode --print` and paste the generated block.

Other stdio clients can start this command and argument list.

```json
{"mcpServers":{"webpnt":{"command":"webpnt","args":["mcp"]}}}
```

Add a configured alias after `mcp` to restrict the session to one page. Append `--deny-bench` to prohibit network calls. Restart the agent host after changing registration. Target configuration is read on every operation.

Run `webpnt config path` for the local INI file. `WEBPNT_HOME` selects a separate local profile directory. Keep profiles outside version control. The same directory contains colors.ini if customized and audit.jsonl.

For development run `cargo test --locked`, `cargo build --locked` and `node tests/agent.mjs` with Node 22+. The agent test uses a temporary profile and local HTTP fixture.

For browser benchmarks also install Google Chrome, Node.js 22+ and npm, then run `webpnt browser install`. See [journeys](journeys.md) for link configuration, lab metrics and network boundaries.
