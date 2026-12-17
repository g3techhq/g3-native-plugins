# The service is named only in this module's manifest, which R8 reads, so it
# keeps the class without a rule. The marker class below is what the Rust
# declaration names; nothing loads it, and keeping it costs nothing.
-keep class net.g3tech.native_plugins.notifications_foreground.NotificationsForeground { *; }
