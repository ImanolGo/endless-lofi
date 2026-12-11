package io.github.imanolgo.endlesslofi

import android.os.Handler
import android.os.Looper

/**
 * Between the page and the media service, which live and die separately.
 * Everything here runs on the main thread.
 */
object Playback {
    private val main = Handler(Looper.getMainLooper())

    /** The running service, if any. */
    var service: PlaybackService? = null

    /** Sends a media command ("play", "pause", "next") to the page. */
    var toPage: ((String) -> Unit)? = null

    fun command(command: String) {
        main.post { toPage?.invoke(command) }
    }

    /** From the page, on a WebView thread. */
    fun show(title: String, detail: String, playing: Boolean) {
        main.post { service?.show(title, detail, playing) }
    }
}
