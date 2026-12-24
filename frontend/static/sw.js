// Minimal offline shell: cache-first for static assets, network for API.
const CACHE = 'slimfeed-v1';
self.addEventListener('install', (event) => {
	event.waitUntil(caches.open(CACHE).then((c) => c.addAll(['/manifest.webmanifest', '/icon.svg'])));
	self.skipWaiting();
});
self.addEventListener('activate', (event) => event.waitUntil(self.clients.claim()));
self.addEventListener('fetch', (event) => {
	const url = new URL(event.request.url);
	if (url.pathname.startsWith('/api/')) return;
	event.respondWith(
		caches.match(event.request).then(
			(cached) =>
				cached ??
				fetch(event.request).then((response) => {
					const copy = response.clone();
					caches.open(CACHE).then((c) => c.put(event.request, copy));
					return response;
				})
		)
	);
});
