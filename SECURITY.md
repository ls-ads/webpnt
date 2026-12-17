# Security and privacy

Only configure pages you control or have permission to measure. GET must be safe on these routes. Every agent with access to this server can trigger repeated bounded runs. The confirmation parameter records intent and the caller can supply it. Use `webpnt mcp --deny-bench` to prevent requests, or pin the server to a single alias.

Only the local CLI changes targets. Use public paths without secrets. URLs with credentials, query strings or fragments are rejected. The Host override accepts DNS names only on literal loopback HTTP forwards. For HTTP probes, redirects, curl configuration files, URL expansion and proxies are disabled. Curl uses normal certificate verification. A configured hostname can change its DNS answers. This is an operator allowlist, not network isolation. Use a restricted account and network policy if necessary.

The executable, curl on PATH, local configuration, DNS and operating system are trusted. Do not grant a shell to an agent that should be confined to MCP. Aliases are visible to agents. The local audit file records UTC, operation, success and actor including the client-supplied name. Keep these names free of secrets.

## Browser sessions

Browser navigation is available only for aliases configured with a journey by the person. An agent can choose an alias, motion preference and viewport preset. It cannot add destinations, scripts or selectors. Keep the paths and aliases free of secrets. Each run opens a disposable Chrome context with the sandbox enabled, no saved logins, service workers blocked and persistent downloads disabled. The tool follows configured links, sends keyboard and scroll input, and returns step numbers and numeric measurements without page text.

Use trusted read-only sites. Chrome runs the site's JavaScript. The main page's network filter blocks third-party resources and can affect pages with external dependencies. Browser subrequests and redirects may access other paths on the origin. Page scripts can react to input or initiate side effects. The filter does not sandbox hostile pages or guarantee network isolation across all browser processes. To prohibit all browser runs, launch the server with `--deny-bench` or clear the journey settings.

Only a local command installs pinned browser dependencies, with npm lifecycle scripts disabled. Webpnt trusts the profile directory, browser installation and local Node runtime. The test forward uses a short-lived loopback bridge. Close your SSH forward when you finish.

Report vulnerabilities privately to the maintainer through GitHub.
