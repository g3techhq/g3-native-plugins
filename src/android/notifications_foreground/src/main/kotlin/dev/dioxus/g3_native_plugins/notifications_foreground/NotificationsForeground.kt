package dev.dioxus.g3_native_plugins.notifications_foreground

/**
 * What the Rust declaration names, so that `dx` builds this module and merges
 * its manifest: the declaration of `OngoingService` (in the notifications
 * module) with its type and permissions. A module of its own so that only an
 * app built with `foreground-service` declares a foreground service.
 */
class NotificationsForeground
