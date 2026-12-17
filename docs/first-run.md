# Compare a preview with production

Measure a journey a visitor can actually follow. Choose an entry page, a visible link to a guide, and a way back home. Keep the client, viewport, motion preference and path order fixed.

## Check the target

With a local site listening on port 8000 and a visible link to `/guide/`, configure a named target.

```sh
webpnt config set preview --url http://127.0.0.1:8000/ --journey /guide/,/
webpnt check preview
webpnt benchmark plan preview --samples 10
webpnt benchmark run preview --samples 10 --yes
```

Inspect failed requests before comparing timing. A fast error page is still a failed check.

## Measure the browser

Install Chrome and Node.js first. The browser setup installs the locked dependencies.

```sh
webpnt browser install
webpnt journey plan preview --device mobile
webpnt journey run preview --device mobile --yes --json
```

Repeat with a separate alias for your public origin. Run each journey alone. The first page includes startup costs. Later pages can use the browser cache. Compare the same step across runs, especially the first visit and the return home.

## Read the result

Check the status of every transition. Separate server response time from first paint, largest contentful paint and interaction latency. Missing samples stay missing. A page that fits the viewport has no scrolling measurement. See [browser journeys](journeys.md) for the sampling method and [operations](operations.md) for the MCP interface.
