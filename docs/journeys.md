# Measuring linked pages

A journey starts a clean, headless Google Chrome process on the machine running Webpnt. One tab retains cookies and the browser cache as it follows links. For comparable measurements, run one journey at a time with other CPU-intensive work paused. A new run starts fresh.

## Set up

Install Chrome, Node.js 22+ and npm, then run the following from a shell as the person who owns the profile.

```sh
webpnt browser install
webpnt config set docs --url https://example.org/ --journey /guide/,/guide/start/,/
webpnt journey plan docs --device mobile
webpnt journey run docs --device mobile --yes --json
```

Replace the example paths with links that actually exist on your site. The installer runs npm ci with a pinned lockfile and lifecycle scripts disabled, in the browser subdirectory next to targets.ini. Chrome itself is installed separately. Repeat setup after the browser package versions change or when switching Webpnt profiles.

Each target opts in individually. Provide one to nine comma-separated absolute paths after the entry URL. Only plain same-origin paths are supported. Set `--journey ""` to turn off browser access for a target. Use public, read-only pages you trust. Do not configure purchases, sign-out links, unsaved edits, or any flow with side effects. See [Security](../SECURITY.md).

## MCP

Call `status` to check browser_installed and available journeys. Call `plan_journey` with the alias, device and motion, then `run_journey` with the same arguments and confirmation.

```json
{"target":"docs","device":"mobile","motion":"no-preference","confirm":true}
```

A pinned server serves only its target. The launch option `--deny-bench` prevents both HTTP and browser runs. No MCP method installs packages, sets a path, accepts a selector or takes JavaScript.

- **desktop** uses a 1440 × 900 viewport, DPR 1 and clicks. This is the default.
- **mobile** uses a 390 × 844 viewport, DPR 2 and touch navigation. The desktop machine still supplies Chrome, the CPU and the network. No bandwidth or CPU throttling is applied.
- **no-preference** uses the site's ordinary motion. **reduce** requests reduced motion. Compare the two as separate conditions.

Each step waits for load, first contentful paint and fonts, then allows 800 ms for late content. Webpnt sends Tab and Shift+Tab, samples animation frames during a wheel scroll down and back on scrollable pages and activates the first matching visible link. The next page must be reached by that link. There is no fallback to a direct GET. The worker stops after 120 seconds or more than 200 observed requests.

## Reading the result

The ordered steps use one-based numbers. A missing metric stays absent. The CLI shows a dash for it. Check the observed counts before summarizing. Successful navigation does not guarantee that Chrome emitted all three vitals.

| Field | Observation |
|---|---|
| lcp_ms | Largest contentful paint candidate reported before input |
| inp_ms | Interaction to next paint observed during scripted inputs |
| cls | Cumulative layout shift, unitless |
| ttfb_ms, fcp_ms | Time to first byte and first contentful paint |
| click_to_fcp_ms | Previous trusted click timestamp through next document's first paint of content, including navigation |
| dom_ms, load_ms | DOMContentLoaded and load event completion |
| long_tasks, blocking_ms | Long tasks and sum of time above 50 ms per task during the sample window |
| frame_gap_ms | Longest animation frame interval sampled while scrolling, including any main-thread delays |
| overflow_px | Document width beyond the viewport |
| bytes, cached | Resource Timing transfer sizes including navigation, and resource entries with zero transfer and a decoded body |
| failed_assets, blocked_external, script_errors | Failed responses or requests, intentionally blocked third-party requests, and uncaught page errors |

Google's [web-vitals](https://github.com/GoogleChrome/web-vitals) library collects the vitals with live updates and an Event Timing threshold of 16 ms. Navigations can end before an interaction paints. INP covers the measured interactions, while click-to-FCP captures the wait for a different document. A page with no eligible LCP candidate can have an FCP. Never substitute one metric for the other.

These are lab observations from scripted visits. [Core Web Vitals](https://web.dev/articles/vitals) field assessments use the 75th percentile of real visits, separately by device. Repeated samples of one script do not establish a field rating.

## Testing a virtual host

For an existing SSH forward to a test HTTP listener, configure a second target with the same journey, a loopback URL and `--host example.org`. Webpnt starts a temporary loopback HTTP bridge that forwards to that one socket, issues the virtual host header and replaces canonical absolute site origins in HTML and CSS. It keeps cache validators and returns identity-encoded bodies. Script-generated absolute links, redirects, signed assets and cross-origin dependencies may not work. The bridge adds client overhead. Browser timings across different routes include differences in transport, caching, headers, compression and rendering.

The integration check `node tests/journey.mjs` uses a disposable local profile and a local HTTP fixture. It installs only the locked npm dependencies, verifies cache reuse, blocked third-party requests, vitals, navigation errors and content isolation, then removes the temporary profile.
