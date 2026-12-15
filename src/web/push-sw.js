// The service worker behind g3-native-plugins' Web Push. The page registers
// it (`PushNotifications::register`); a push wakes it even with no page open.
//
// A push's JSON may carry `title`, `body` and `data` (or Firebase's
// `notification: { title, body }`). Every open page of the app gets it as a
// message (PushEvent::Message). When none is in front it is also shown,
// because browsers require a visible notification for every push.

self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (event) => event.waitUntil(self.clients.claim()));

const windows = () => self.clients.matchAll({ type: 'window', includeUncontrolled: true });

self.addEventListener('push', (event) => {
  let payload = {};
  if (event.data) {
    try {
      payload = event.data.json();
    } catch (_) {
      payload = { body: event.data.text() };
    }
  }
  const title = payload.title ?? payload.notification?.title ?? null;
  const body = payload.body ?? payload.notification?.body ?? null;
  const data = payload.data ?? {};
  event.waitUntil((async () => {
    const pages = await windows();
    for (const page of pages) {
      page.postMessage({ g3push: 'message', title, body, data });
    }
    if (!pages.some((page) => page.focused)) {
      await self.registration.showNotification(title ?? '', { body: body ?? '', data });
    }
  })());
});

self.addEventListener('notificationclick', (event) => {
  event.notification.close();
  const data = event.notification.data ?? {};
  event.waitUntil((async () => {
    const pages = await windows();
    let page = pages[0];
    if (page) {
      await page.focus();
    } else {
      // A new page queues the message until it starts listening.
      page = await self.clients.openWindow('/');
    }
    page?.postMessage({ g3push: 'opened', actionId: event.action || 'tap', data });
  })());
});
