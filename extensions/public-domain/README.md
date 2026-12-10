# Public Domain

The built-in `.mqx` sample for Marquee's QuickJS extension host. It is pure
data and makes no network request.

It exposes four capabilities:

- `catalog`: `catalog.list` and `catalog.search`
- `metadata`: `metadata.get`
- `availability`: `availability.list`
- `stream`: `stream.resolve`

The three items are:

| Item | Year | Source | License |
|---|---|---|---|
| Night of the Living Dead | 1968 | Internet Archive | Public Domain Mark 1.0 |
| Sintel trailer | 2010 | W3C media examples | CC BY 3.0 |
| Flower | 0 | MDN Web Docs | CC0 1.0 |

Ids are strings. Every stream URL is HTTPS and is covered by
`permissions.mediaOrigins` in `manifest.json`. The manifest sets
`permissions.network` to false because the sample never fetches a page or an
API; the origins still document the media hosts the host may accept.

The host stays authoritative. It validates the manifest before every run,
checks the declared capability, validates every catalog row and the resolved
stream URL at the boundary, and rejects a stream outside the media origin
allowlist. A bad row is dropped with a log line instead of crashing the host.

To inspect it in the app, open Sources > Extensions, choose Health check, then
Test catalog, and expand Logs.
