# The website

<https://mde.navama.xyz>: the home page and the manual, built with
[Hugo](https://gohugo.io), which Cloudflare's build has by default.

- `content/manual/`: the manual, one Markdown file a page. `weight` sets the
  order and `group` the heading in the page list.
  Link to another page by its file: `[Install](install.md)`.
- `layouts/`: the HTML. `static/`: styles and scripts.
- The Benchmarks page and the four numbers on the home page come from
  `docs/benchmarks/`. After measuring a new version, set it under
  `[params.benchmarks]` in `hugo.toml`.
- The GIFs, video, fonts and logos come from `docs/`, `assets/` and `design/`
  (see the end of `hugo.toml`), so nothing is stored twice.

See it while you edit:

```sh
cd website && hugo server    # then open http://localhost:1313
```

**After** a release of md-editor or a plugin is published, set its version in
`hugo.toml`: the download buttons use it. The files themselves stay on
GitHub Releases.

## Hosting: Cloudflare Workers

Cloudflare builds the site from this repository, and a merge to `main`
publishes it. Changes go to the `pre-production` branch first, and from there to
`main`. `wrangler.jsonc` says what to publish. `worker.js` sends
`http://` visitors to `https://`, and sends videos in parts, which Safari needs.
The build settings:

| Setting | Value |
|---|---|
| Project name | `md-editor` (the same as in `wrangler.jsonc`) |
| Production branch | `main` |
| Build command | `hugo` |
| Deploy command | `npx wrangler deploy` |
| Root directory | `website` |
| Custom domain | `mde.navama.xyz` |

The site is built with Hugo 0.147.7, Cloudflare's default version.
