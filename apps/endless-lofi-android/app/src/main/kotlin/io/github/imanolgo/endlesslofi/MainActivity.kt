package io.github.imanolgo.endlesslofi

import android.annotation.SuppressLint
import android.app.Activity
import android.os.Build
import android.os.Bundle
import android.view.WindowInsets
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.widget.FrameLayout
import androidx.webkit.WebViewAssetLoader
import androidx.webkit.WebViewClientCompat

/**
 * The one screen: the shared Dioxus screen (the web build, from the APK's
 * assets/web), whose sound plays natively through [Bridge] and [Native].
 */
class MainActivity : Activity() {
    private lateinit var web: WebView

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
    }

    override fun onDestroy() {
        // Leaving the app stops the music, for now: playing in the
        // background comes with the media service.
        if (isFinishing) Native.stop()
        web.destroy()
        super.onDestroy()
    }
}
