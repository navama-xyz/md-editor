// Runs before the site's pages and videos (see wrangler.jsonc): sends http://
// to https://, and answers requests for a part of a video.
const HOST = 'mde.navama.xyz';

export default {
  fetch(request, env) {
    const url = new URL(request.url);
    if (url.protocol === 'http:' && url.hostname === HOST) {
      url.protocol = 'https:';
      return Response.redirect(url.href, 301);
    }
    if (url.pathname.startsWith('/videos/')) return video(request, env);
    return env.ASSETS.fetch(request);
  },
};

// Safari only plays a video when the server can send parts of it. Cloudflare's
// static files always come whole, so the part is cut out here:
// https://developers.cloudflare.com/workers/static-assets/billing-and-limitations/
async function video(request, env) {
  const whole = await env.ASSETS.fetch(request);
  if (whole.status !== 200) return whole;
  const headers = new Headers(whole.headers);
  headers.set('Accept-Ranges', 'bytes');

  const range = request.method === 'GET' && request.headers.get('Range');
  if (!range || !stillSame(request.headers.get('If-Range'), headers)) {
    return new Response(whole.body, { status: 200, headers });
  }
  const bytes = await whole.arrayBuffer();
  const size = bytes.byteLength;
  const part = parseRange(range, size);
  if (part === null) return new Response(bytes, { status: 200, headers });
  headers.delete('Content-Length');
  if (part === 'outside') {
    headers.set('Content-Range', `bytes */${size}`);
    return new Response(null, { status: 416, headers });
  }
  headers.set('Content-Range', `bytes ${part.start}-${part.end}/${size}`);
  return new Response(bytes.slice(part.start, part.end + 1), { status: 206, headers });
}

// If-Range asks for the part only if the file is still the one it knows.
function stillSame(known, headers) {
  if (!known) return true;
  const tag = (etag) => etag.replace(/^W\//, '');
  return tag(known) === tag(headers.get('ETag') ?? '');
}

// "bytes=0-1", "bytes=500-" or "bytes=-500" (the last 500) as the first and
// last byte. null for anything else, such as several parts: those get it all.
function parseRange(range, size) {
  const match = /^bytes=(\d*)-(\d*)$/.exec(range.trim());
  if (!match || (match[1] === '' && match[2] === '')) return null;
  const [from, to] = [match[1], match[2]];
  if (from !== '' && to !== '' && Number(to) < Number(from)) return null;
  const start = from === '' ? Math.max(0, size - Number(to)) : Number(from);
  const end = from === '' || to === '' ? size - 1 : Math.min(Number(to), size - 1);
  return start > end ? 'outside' : { start, end };
}
