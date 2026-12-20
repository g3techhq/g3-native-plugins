# JNI loads the plugin by its stable class and method names, and the manifest
# names the service and receiver: keep the whole package, so R8 neither strips
# nor renames any of it out of a consuming app's release build.
-keep class net.g3tech.native_plugins.location_recorder.** { *; }
