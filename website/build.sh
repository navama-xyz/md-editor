#!/bin/sh
# Cloudflare Pages runs this. main is built for the real address, and a pull
# request's preview for its own address, so its links stay in the preview.
set -eu
if [ -n "${CF_PAGES_URL:-}" ] && [ "${CF_PAGES_BRANCH:-}" != main ]; then
    zola build --base-url "$CF_PAGES_URL"
else
    zola build
fi
