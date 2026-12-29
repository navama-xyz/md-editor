# The website

<https://md-editor.navama.xyz>: the home page and the manual, built with
[Zola](https://www.getzola.org) (one program, no other tools).

- `content/manual/`: the manual, one Markdown file a page. `weight` sets the
  order and `group` the heading in the page list.
- `templates/`: the HTML. `static/`: styles and scripts.
- `static/gifs`, `videos`, `fonts` and the logos are links to the files in
  `docs/`, `assets/` and `design/`, so nothing is stored twice.

See it while you edit:

```sh
cd website && zola serve    # then open http://127.0.0.1:1111
```

**After** a release of md-editor or a plugin is published, set its version in
`config.toml`: the download buttons use it. The files themselves stay on
GitHub Releases.

## Hosting: Cloudflare Pages

Cloudflare builds the site from this repository: a merge to `main` publishes
it, and each pull request gets a preview of its own. The project's settings:

| Setting | Value |
|---|---|
| Production branch | `main` |
| Framework preset | None |
| Build command | `sh build.sh` |
| Build output directory | `public` |
| Root directory | `website` |
| Environment variable | `ZOLA_VERSION` = `0.23.6` |
| Build watch paths | `website/*`, `docs/images/*`, `docs/videos/*`, `design/icon/*`, `assets/fonts/*` |
| Custom domain | `md-editor.navama.xyz` |
