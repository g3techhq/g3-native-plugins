package net.g3tech.native_plugins.file_sharing

import androidx.core.content.FileProvider

/** The crate's own FileProvider class, so an app's own one is a separate entry. */
class SharedFilesProvider : FileProvider()
