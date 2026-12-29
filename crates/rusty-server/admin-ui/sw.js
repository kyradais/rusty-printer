// The service worker of the dashboard.
//
// The dashboard is only on this machine, so the cache is only of the shell of the page: the
// page opens even when the server is not answering, and it says so. The data is never
// cached, because a queue that is five minutes old is worse than no queue.

const CACHE = 'rusty-printer-admin-v2';
const SHELL = ['/', '/style.css', '/app.js', '/manifest.webmanifest'];

self.addEventListener('install', (event) => {
  event.waitUntil(caches.open(CACHE).then((cache) => cache.addAll(SHELL)).catch(() => {}));
  self.skipWaiting();
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys()
      .then((keys) => Promise.all(keys.filter((k) => k !== CACHE).map((k) => caches.delete(k))))
      .then(() => self.clients.claim()),
  );
});

self.addEventListener('fetch', (event) => {
  const url = new URL(event.request.url);
  // Only the shell is cached. The API is always asked, so the numbers on the page are the
  // numbers of right now.
  if (event.request.method !== 'GET' || url.pathname.startsWith('/admin/api/')) return;
  event.respondWith(
    fetch(event.request)
      .then((answer) => {
        const copy = answer.clone();
        caches.open(CACHE).then((cache) => cache.put(event.request, copy)).catch(() => {});
        return answer;
      })
      .catch(() => caches.match(event.request).then((hit) => hit || Response.error())),
  );
});
