package io.github.imanolgo.endlesslofi

import android.app.Activity
import android.content.Intent
import android.webkit.JavascriptInterface

/**
 * What the page sees as `AndroidLofi` (apps/endless-lofi-web/src/android.rs).
 * Called on a WebView thread; [Native] is safe from any thread.
 */
class Bridge(private val activity: Activity) {
    /** The seed is a decimal string: a 64-bit seed doesn't fit a JavaScript number. */
    @JavascriptInterface
    fun start(seed: String, mood: Int): String? =
        startVersioned(seed, mood, 1)

    @JavascriptInterface
    fun startVersioned(seed: String, mood: Int, version: Int): String? =
        Native.startVersioned(seed.toULongOrNull()?.toLong() ?: 1L, mood, version)

    /** `a` and `b` are unsigned 32-bit words, which an Int can't take from JavaScript. */
    @JavascriptInterface
    fun apply(op: Int, a: Double, b: Double, x: Float, y: Float) =
        Native.apply(op, a.toLong().toInt(), b.toLong().toInt(), x, y)

    @JavascriptInterface
    fun suspend() = Native.suspend()

    @JavascriptInterface
    fun resume() = Native.resume()

    @JavascriptInterface
    fun status(): String = Native.status()

    @JavascriptInterface
    fun share(url: String) {
        activity.runOnUiThread {
            val send = Intent(Intent.ACTION_SEND)
                .setType("text/plain")
                .putExtra(Intent.EXTRA_TEXT, url)
            activity.startActivity(Intent.createChooser(send, null))
        }
    }

    /** What plays: for the media session and its notification. */
    @JavascriptInterface
    fun nowPlaying(title: String, detail: String, playing: Boolean) =
        Playback.show(title, detail, playing)
}
