# Webpnt operations

| CLI | MCP | Effect |
|---|---|---|
| `status [TARGET]` | `status` | List aliases available on this machine |
| `check [TARGET]` | `check` | Validate local configuration and curl |
| `benchmark plan TARGET` | `plan_benchmark` | Preview work without traffic |
| `benchmark run TARGET --yes` | `run_benchmark` | Send GETs to one configured page |
| `journey plan TARGET` | `plan_journey` | Check configured steps locally |
| `journey run TARGET --yes` | `run_journey` | Run a browser journey |

The two journey operations have a separate [Chrome setup and measurement guide](journeys.md).

## HTTP requests

Both benchmark commands take `--samples` (1–30, default 5), `--mode fresh|reuse` and `--ip-family auto|ipv4|ipv6`. The first value shown for each choice is the default. A fresh run starts a curl process for each request. DNS and OS caches may persist. Reuse adds one untimed priming request and requires zero new connections on each measured request. A reconnect counts as a failure.

The transport is direct HTTP/1.1 with compression negotiated by curl. Each transfer has an eight-second timeout and an 8 MiB body limit. A successful sample requires curl exit 0 and HTTP 200. Failures appear inline and are excluded from timings. CLI runs with failures exit 1. Inspect `summary.failures` and the separate `warmup` result when automating.

Use `--json` for all samples. Times in milliseconds are elapsed from transfer start through DNS lookup, TCP connect, TLS handshake, first response byte and transfer completion. A zero setup field can mean the phase was skipped. Body bytes count the transferred payload before decompression. The median averages the middle pair for even counts. The p95 is the nearest rank, so with fewer than 20 samples it is the maximum. A single GET excludes subresources, script execution, layout and paint.

## Compare environments

Configure one alias per full page. For a test server behind an existing local SSH forward use `webpnt config set preview --url http://127.0.0.1:8080/docs/ --host example.org`. Configure a second alias with `webpnt config set live --url https://example.org/docs/`. Alternate runs with the same mode, IP family and count. Compare transport and cache conditions before attributing any difference to application code.

`config list`, `config show NAME`, `config check [NAME]`, `config edit` and `config remove NAME --yes` manage the local profile. The viewer opens with `webpnt view NAME`. Press ? for keys.

## Agent examples

`webpnt tools --json` prints the tools/list result. Send these arguments to run_benchmark after reviewing the same arguments without confirm through plan_benchmark.

```json
{"target":"preview","samples":10,"mode":"reuse","ip_family":"auto","confirm":true}
```

Each response contains one compact JSON text block. The stdio server supports initialize for 2024-11-05, 2025-03-26, 2025-06-18 and 2025-11-25, plus server/discover for 2026-07-28.

## Supervise repeated tests

Open **webpnt NAME** and press **3gt** to follow a run. Press **X** to stop at the next sample or navigation boundary. A connection-reuse batch can finish before the stop takes effect. Only one run can hold the target at a time.

For a daily allowance, place **daily-limits.json** beside the targets.ini reported by **webpnt config path**. For example:

    {"preview":100,"production":20}

Each named target shares one allowance across CLI and MCP sessions in this profile. A confirmed run reserves all HTTP probes including the warmup, or all browser page visits, before sending them. Subresources are excluded. Cancelled and failed runs retain their reservation. It resets at UTC midnight. Zero blocks new runs, and omitted names have no cap. Use --deny-bench to disable MCP tests entirely.
