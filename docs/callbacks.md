# How results reach Rust

Kotlin and Swift tell Rust when something is ready; Rust never polls. This file
is the contract every plugin follows.

## Notify, then drain

The native side keeps the queues and result slots it already has: a push, a
notification tap or a deep link can start the process before Rust is loaded,
and what arrives then must wait somewhere. Whenever native code stores
something Rust should read, it calls

```text
notifyRust(plugin, kind)      e.g. ("geolocation", "position")
```

Rust wakes whatever waits on that pair, and the waiter reads with the plugin's
existing `take…`/`get…` method. The notification carries no data, so it
cannot get ahead of or out of step with the queue. A notification nobody waits
for is dropped; the data stays queued for the next read.

- **Every completion notifies,** failures included. A waiter that is never
  notified waits for good.
- **Notify after the value is stored** (outside the lock is fine), never
  before.
- `plugin` is the Rust module's name (`geolocation`, `in_app_purchases`);
  `kind` is the slot (`position`, `products`, `link`, `event`).

## Android

Each plugin class that notifies declares, in its companion object:

```kotlin
@JvmStatic external fun notifyRust(plugin: String, kind: String)
```

and calls it through a guard, since a receiver or service can run in a process
whose Rust library is not loaded yet:

```kotlin
internal fun notify(kind: String) {
    try { notifyRust(PLUGIN, kind) } catch (_: UnsatisfiedLinkError) {}
}
```

`android_bridge.rs` registers the native method on the class when it loads it
(`RegisterNatives`, so nothing depends on JNI symbol names or the class
loader). A class without the method is left alone.

## iOS

`RustNotify.swift` is in every build of the package. Rust passes it a C
function pointer once, through any plugin's `setNotifyFromRust(_ address:
UInt64)`, and Swift calls it with two C strings:

```swift
RustNotify.send("geolocation", "position")
```

Before Rust has passed the pointer, `send` does nothing.

## Rust

`crate::notify`:

- `wake(plugin, kind)`: called by the bridges (and by Rust code whose state
  changes, such as the updater, or by a hosted page's event stream).
- `listen(plugin, kind) -> Listener`: take one **before** starting a request
  or reading a queue, so a notification in between is not missed;
  `listener.changed().await` returns once a notification arrives after the
  listener was made (or after the previous `changed`).
- `request(plugin, kind, start, take)`: start, then wait for `take` to answer.
- `next(plugin, kind, take)`: wait for the next queued item.

Public API shape:

- One handle per plugin, `Copy`, methods on `&self`. The native object behind
  it is process-wide, made on first use, so every handle reads the same slots.
- A request is an `async fn` returning its result: `current_position`,
  `sign_in_with_google`, `products`, `purchase`.
- A stream is `async fn next_…()`: `next_link`, `next_event`.
- Setters and checks that answer at once stay synchronous.
- Where a plugin has nothing (the web, desktop): a request fails at once with
  an error saying so; a stream never yields, so a `loop` around it waits
  instead of spinning.
- An `Err` from a stream means it cannot go on (the plugin could not be
  reached): stop looping. A stream whose items can fail on their own says so
  in its docs.
- No `poll_…`/`take_…` in the public API.

Await outside any signal borrow: copy the handle out first
(`let geo = plugins.geolocation;`), then `spawn(async move { geo.current_position(..).await })`.
