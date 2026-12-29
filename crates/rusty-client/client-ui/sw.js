// The service worker of the dashboard of the client.
//
// It keeps the shell of the page, so the page opens at once, even when the machine is busy
// with the print system of Windows.

// The number is changed when the shell of the page changes, so the old shell is thrown
// away and the new one is used. Without that, a person keeps looking at the old page and
// thinks the program does not do anything.
const CACHE = "rusty-client-shell-v3";
const SHELL = ['/', '/style.css', '/app.js', '/manifest.webmanifest'];

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches.open(CACHE).then((cache) => cache.addAll(SHELL)).catch(() => undefined)
  );
  self.skipWaiting();
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(keys.filter((key) => key !== CACHE).map((key) => caches.delete(key)))
    )
  );
  self.clients.claim();
});

self.addEventListener('fetch', (event) => {
  const url = new URL(event.request.url);
  if (event.request.method !== 'GET' || url.pathname.startsWith('/control/')) {
    return;
  }

  // The page itself comes from the network first. Before, the old page was given first
  // and the new one was put in the cache for later, so a person who refreshed the page
  // kept looking at the old one, and thought nothing happened.
  const isPage = event.request.mode === 'navigate' || url.pathname === '/';
  if (isPage) {
    event.respondWith(
      fetch(event.request)
        .then((response) => {
          if (response && response.ok) {
            const copy = response.clone();
            caches.open(CACHE).then((cache) => cache.put(event.request, copy));
          }
          return response;
        })
        .catch(() =>
          caches.match(event.request).then((hit) => hit || caches.match('/'))
        )
    );
    return;
  }

  // The rest of the shell comes from the cache first, so the page opens at once.
  event.respondWith(
    caches.match(event.request).then((hit) => {
      const net = fetch(event.request)
        .then((response) => {
          if (response && response.ok) {
            const copy = response.clone();
            caches.open(CACHE).then((cache) => cache.put(event.request, copy));
          }
          return response;
        })
        .catch(() => hit);
      return hit || net;
    })
  );
});
