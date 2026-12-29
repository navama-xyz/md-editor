// Runs before the site's pages (see wrangler.jsonc): sends http:// to https://.
const HOST = 'md-editor.navama.xyz';

export default {
  fetch(request, env) {
    const url = new URL(request.url);
    if (url.protocol === 'http:' && url.hostname === HOST) {
      url.protocol = 'https:';
      return Response.redirect(url.href, 301);
    }
    return env.ASSETS.fetch(request);
  },
};
