package io.github.imanolgo.endlesslofi

import android.annotation.SuppressLint
import android.app.Activity
import android.content.ComponentName
import android.os.Build
import android.os.Bundle
import android.view.WindowInsets
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.widget.FrameLayout
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import androidx.webkit.WebViewAssetLoader
import androidx.webkit.WebViewClientCompat

/**
 * The one screen: the shared Dioxus screen (the web build, from the APK's
 * assets/web), whose sound plays natively through [Bridge] and [Native].
 */
class MainActivity : Activity() {
    private lateinit var web: WebView
    /** Keeps the media service bound while the screen is up. */
    private var controller: com.google.common.util.concurrent.ListenableFuture<MediaController>? = null

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Native.init(applicationContext)
        val assets = WebViewAssetLoader.Builder()
            .addPathHandler("/assets/", WebViewAssetLoader.AssetsPathHandler(this))
            .build()
        web = WebView(this).apply {
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            settings.allowFileAccess = false
            setBackgroundColor(getColor(R.color.background))
            webViewClient = object : WebViewClientCompat() {
                override fun shouldInterceptRequest(
                    view: WebView,
                    request: WebResourceRequest,
                ): WebResourceResponse? = assets.shouldInterceptRequest(request.url)
            }
            addJavascriptInterface(Bridge(this@MainActivity), "AndroidLofi")
            loadUrl("https://appassets.androidplatform.net/assets/web/index.html")
        }
        // Keep clear of the status and navigation bars (apps are edge to
        // edge from Android 15). A frame takes the padding: a WebView's
        // own is ignored by the page.
        val frame = FrameLayout(this).apply {
            setBackgroundColor(getColor(R.color.background))
            addView(web)
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            frame.setOnApplyWindowInsetsListener { v, insets ->
                val bars = insets.getInsets(WindowInsets.Type.systemBars())
                v.setPadding(bars.left, bars.top, bars.right, bars.bottom)
                insets
            }
        }
        setContentView(frame)
        // Media commands reach the page as calls to its `lofiMedia`.
        Playback.toPage = { command ->
            web.evaluateJavascript("window.lofiMedia && lofiMedia('$command')", null)
        }
        // Start the media service, which keeps the music playing in the
        // background.
        val token = SessionToken(this, ComponentName(this, PlaybackService::class.java))
        controller = MediaController.Builder(this, token).buildAsync()
    }

    /** Back leaves the music playing: the page stays, behind it. */
    @Deprecated("Called on Android versions without predictive back, and with it off")
    override fun onBackPressed() {
        moveTaskToBack(true)
    }

    override fun onDestroy() {
        controller?.let { MediaController.releaseFuture(it) }
        Playback.toPage = null
        // The page that plays the music is going: stop it.
        Native.stop()
        web.destroy()
        super.onDestroy()
    }
}
