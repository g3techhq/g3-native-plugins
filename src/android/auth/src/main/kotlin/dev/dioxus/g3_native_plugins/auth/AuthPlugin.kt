package dev.dioxus.g3_native_plugins.auth

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.util.Log
import androidx.activity.ComponentActivity
import androidx.browser.customtabs.CustomTabsIntent
import androidx.core.util.Consumer
import androidx.credentials.CredentialManager
import androidx.credentials.GetCredentialRequest
import androidx.credentials.exceptions.GetCredentialCancellationException
import androidx.credentials.exceptions.GetCredentialException
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.lifecycleScope
import com.google.android.libraries.identity.googleid.GetGoogleIdOption
import com.google.android.libraries.identity.googleid.GoogleIdTokenCredential
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

/**
 * Google sign-in through Credential Manager, and Sign in with Apple in a
 * Custom Tab.
 *
 * The server client id comes from the caller rather than being baked in here.
 * It identifies one project in the Google Cloud console, so a library that
 * carried its own would only ever work for the app it was written for.
 *
 * Credential Manager suspends while its UI is open. The Rust caller therefore
 * starts the flow and awaits it rather than blocking a Dioxus worker thread
 * while the user decides: whenever an attempt settles (a credential, a cancel,
 * a failure) this stores the outcome and tells Rust (`notify`, see the crate's
 * `docs/callbacks.md`), which then reads [getAuthState], [getPendingError] and
 * [getPendingResult].
 *
 * Android has no Apple account to sign in with natively, so Apple's own web
 * page does it, in a Custom Tab (the browser, not the app's WebView). The
 * server hands the app back with an App Link: [startAppleAuthFromRust] waits
 * for an Intent whose URL starts with the return link it was given and holds
 * that URL as the pending result. Coming back to the app any other way (the
 * tab closed, Back) ends the attempt with no result.
 *
 * A failure is not a cancellation: it leaves a message in [getPendingError],
 * which the Rust side reads before the result, so the app can tell "the user
 * changed their mind" from "sign-in is broken".
 */
class AuthPlugin(private val activity: Activity) {
    companion object {
        private const val PLUGIN = "auth"
        private const val STATE_IDLE = "idle"
        private const val STATE_AWAITING = "awaiting"

        /** Bound to Rust by the crate's Android bridge when it loads this class. */
        @JvmStatic external fun notifyRust(plugin: String, kind: String)

        /** Wake whatever in Rust waits on `kind`; nothing before Rust is loaded. */
        private fun notify(kind: String) {
            try {
                notifyRust(PLUGIN, kind)
            } catch (_: UnsatisfiedLinkError) {
            }
        }
    }

    private val lock = Object()
    private var pendingResult: String? = null
    private var pendingError: String? = null
    private var awaiting = false
    private var requestGeneration = 0L

    fun startGoogleAuthFromRust(serverClientId: String) {
        startGoogleAuth(serverClientId, nonce = null)
    }

    /**
     * Like [startGoogleAuthFromRust], with the server's nonce set on the request
     * so Credential Manager writes it into the ID token's `nonce` claim.
     */
    fun startGoogleAuthWithNonceFromRust(serverClientId: String, nonce: String) {
        if (nonce.isEmpty()) {
            fail("An empty nonce was supplied for Google sign-in")
            return
        }
        startGoogleAuth(serverClientId, nonce)
    }

    private fun startGoogleAuth(serverClientId: String, nonce: String?) {
        if (serverClientId.isEmpty()) {
            fail("No server client id was supplied for Google sign-in")
            return
        }
        val componentActivity = activity as? ComponentActivity
        if (componentActivity == null) {
            fail("Google sign-in requires a ComponentActivity")
            return
        }
        val generation = begin()

        componentActivity.runOnUiThread {
            componentActivity.lifecycleScope.launch {
                val outcome = startGoogleAuthAsync(componentActivity, serverClientId, nonce)
                settle(generation, outcome.token, outcome.error)
            }
        }
    }

    /**
     * Opens [startUrl] in a Custom Tab and waits for the app to come back.
     *
     * The attempt ends when the Activity resumes after the tab: with the
     * returning Intent's URL as the pending result when it starts with
     * [returnUrl] (an App Link the app claims, such as
     * `https://example.com/open`), or with none when the user came back
     * another way. The host Activity must reuse its instance for links
     * (`singleTask` or `singleTop`, as `dx` sets it), or the link starts a
     * second Activity instead of reaching this one.
     */
    fun startAppleAuthFromRust(startUrl: String, returnUrl: String) {
        val start = Uri.parse(startUrl)
        val expected = Uri.parse(returnUrl)
        if (start.scheme != "https" && start.scheme != "http") {
            fail("Sign in with Apple needs an http(s) start URL")
            return
        }
        if (expected.scheme.isNullOrEmpty() || expected.host.isNullOrEmpty()) {
            fail("Sign in with Apple needs an absolute return URL")
            return
        }
        val componentActivity = activity as? ComponentActivity
        if (componentActivity == null) {
            fail("Sign in with Apple requires a ComponentActivity")
            return
        }
        val generation = begin()

        componentActivity.runOnUiThread {
            BrowserReturn(componentActivity, expected, generation).launch(start)
        }
    }

    /**
     * One Custom Tab attempt: listens for the return link and for the
     * Activity resuming, and settles the attempt on the first resume after
     * the tab hid the app. Android delivers a link to a running `singleTask`
     * Activity through `onNewIntent` before it resumes, so the link is in hand
     * by then.
     */
    private inner class BrowserReturn(
        private val owner: ComponentActivity,
        private val expected: Uri,
        private val generation: Long,
    ) : DefaultLifecycleObserver, Consumer<Intent> {
        private var left = false
        private var returned: String? = null
        private var error: String? = null

        fun launch(start: Uri) {
            owner.addOnNewIntentListener(this)
            owner.lifecycle.addObserver(this)
            try {
                CustomTabsIntent.Builder().setShowTitle(true).build().launchUrl(owner, start)
            } catch (e: ActivityNotFoundException) {
                error = "No browser can open Sign in with Apple"
                finish()
            }
        }

        override fun accept(value: Intent) {
            val data = value.data ?: return
            if (value.action == Intent.ACTION_VIEW && isReturn(data, expected)) {
                returned = data.toString()
            }
        }

        override fun onStop(owner: LifecycleOwner) {
            left = true
        }

        override fun onPause(owner: LifecycleOwner) {
            left = true
        }

        override fun onResume(owner: LifecycleOwner) {
            if (left) finish()
        }

        override fun onDestroy(owner: LifecycleOwner) {
            // Android is recreating the Activity: this attempt cannot hear
            // its link any more, so it ends rather than waiting forever.
            finish()
        }

        private fun finish() {
            owner.removeOnNewIntentListener(this)
            owner.lifecycle.removeObserver(this)
            settle(generation, returned, error)
        }
    }

    /** Claim the result slot for a new attempt, superseding any open one. */
    private fun begin(): Long = synchronized(lock) {
        requestGeneration += 1
        pendingResult = null
        pendingError = null
        awaiting = true
        requestGeneration
    }

    /**
     * End an attempt, and tell Rust once its outcome is stored. If another
     * one started while this was open, that one owns the result slot and
     * this outcome is stale: nothing is stored, and the newer attempt will
     * notify when it settles.
     */
    private fun settle(generation: Long, result: String?, error: String?) {
        if (error != null) Log.e("Auth", error)
        val current = synchronized(lock) {
            if (generation == requestGeneration) {
                pendingResult = result
                pendingError = error
                awaiting = false
                true
            } else {
                false
            }
        }
        if (current) notify("result")
    }

    /** An attempt that could not start: it still answers, as a failure. */
    private fun fail(message: String) {
        settle(begin(), null, message)
    }

    fun getPendingResult(): String? = synchronized(lock) {
        val taken = pendingResult
        pendingResult = null
        taken
    }

    fun getPendingError(): String? = synchronized(lock) {
        val e = pendingError
        pendingError = null
        e
    }

    fun getAuthState(): String =
        synchronized(lock) { if (awaiting) STATE_AWAITING else STATE_IDLE }

    private class GoogleOutcome(val token: String?, val error: String?)

    private suspend fun startGoogleAuthAsync(
        activity: ComponentActivity,
        serverClientId: String,
        nonce: String?,
    ): GoogleOutcome {
        try {
            val credentialManager = CredentialManager.create(activity)
            val builder = GetGoogleIdOption.Builder()
                .setFilterByAuthorizedAccounts(false)
                .setServerClientId(serverClientId)
            if (nonce != null) {
                builder.setNonce(nonce)
            }
            val googleIdOption = builder.build()
            val request = GetCredentialRequest.Builder()
                .addCredentialOption(googleIdOption)
                .build()
            val result = credentialManager.getCredential(
                request = request,
                context = activity,
            )
            val googleIdTokenCredential = GoogleIdTokenCredential.createFrom(result.credential.data)
            return GoogleOutcome(googleIdTokenCredential.idToken, null)
        } catch (e: GetCredentialCancellationException) {
            // The user dismissed the sheet: a choice, not a failure.
            return GoogleOutcome(null, null)
        } catch (e: CancellationException) {
            // The Activity went away under the sheet; nobody is waiting on it.
            return GoogleOutcome(null, null)
        } catch (e: GetCredentialException) {
            return GoogleOutcome(null, "Google sign-in failed: ${describe(e)} (${e.type})")
        } catch (e: Exception) {
            return GoogleOutcome(null, "Google sign-in failed: ${describe(e)}")
        }
    }

    private fun describe(e: Exception): String =
        e.message?.let { "${e.javaClass.simpleName}: $it" } ?: e.javaClass.simpleName
}

/**
 * Whether [link] is the return link: the same scheme, host and path as
 * [expected], with a query. Only the server's return carries one; the plain
 * link (`/open`) is the app's own "open the app" link.
 */
internal fun isReturn(link: Uri, expected: Uri): Boolean =
    link.scheme.equals(expected.scheme, ignoreCase = true) &&
        link.host.equals(expected.host, ignoreCase = true) &&
        link.port == expected.port &&
        (link.path ?: "") == (expected.path ?: "") &&
        !link.query.isNullOrEmpty()
