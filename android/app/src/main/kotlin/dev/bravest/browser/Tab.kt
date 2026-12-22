package dev.bravest.browser

import android.annotation.SuppressLint
import android.app.DownloadManager
import android.content.Context
import android.graphics.Bitmap
import android.net.Uri
import android.os.Environment
import android.util.Log
import android.view.View
import android.webkit.CookieManager
import android.webkit.URLUtil
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.Toast
import java.util.Locale

@SuppressLint("SetJavaScriptEnabled")
class Tab(
    context: Context,
    private val container: FrameLayout,
    private val listener: Listener,
) {
    interface Listener {
        fun onTabUrl(tab: Tab, url: String?)
        fun onTabTitle(tab: Tab, title: String?)
        fun onTabProgress(tab: Tab, progress: Int)
    }

    val webView: WebView = WebView(context)
    var title: String = context.getString(R.string.new_tab)
        private set
    var url: String = ""
        private set

    val progress: Int get() = webView.progress
    val canGoBack: Boolean get() = webView.canGoBack()
    val canGoForward: Boolean get() = webView.canGoForward()

    init {
        webView.layoutParams = FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.MATCH_PARENT,
            FrameLayout.LayoutParams.MATCH_PARENT,
        )
        webView.visibility = View.GONE

        webView.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            databaseEnabled = true
            loadWithOverviewMode = true
            useWideViewPort = true
            setSupportZoom(true)
            builtInZoomControls = true
            displayZoomControls = false
        }

        CookieManager.getInstance().apply {
            setAcceptCookie(true)
            setAcceptThirdPartyCookies(webView, true)
        }

        webView.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean {
                val scheme = request?.url?.scheme?.lowercase(Locale.ROOT)
                return scheme != "http" && scheme != "https"
            }

            override fun onPageStarted(view: WebView?, url: String?, favicon: Bitmap?) {
                this@Tab.url = url.orEmpty()
                listener.onTabUrl(this@Tab, url)
                listener.onTabProgress(this@Tab, 0)
            }

            override fun onPageFinished(view: WebView?, url: String?) {
                this@Tab.url = url.orEmpty()
                view?.title?.takeIf { it.isNotBlank() }?.let { this@Tab.title = it }
                listener.onTabUrl(this@Tab, url)
                listener.onTabTitle(this@Tab, this@Tab.title)
                listener.onTabProgress(this@Tab, 100)
            }

            override fun onReceivedError(
                view: WebView?,
                request: WebResourceRequest?,
                error: WebResourceError?,
            ) {
                if (request?.isForMainFrame == true) {
                    val message = error?.description?.toString().orEmpty()
                    this@Tab.title = context.getString(R.string.load_error, message)
                    listener.onTabTitle(this@Tab, this@Tab.title)
                    listener.onTabProgress(this@Tab, 100)
                }
            }
        }

        webView.webChromeClient = object : WebChromeClient() {
            override fun onProgressChanged(view: WebView?, newProgress: Int) {
                listener.onTabProgress(this@Tab, newProgress)
            }

            override fun onReceivedTitle(view: WebView?, title: String?) {
                val next = title?.takeIf { it.isNotBlank() } ?: return
                this@Tab.title = next
                listener.onTabTitle(this@Tab, next)
            }
        }

        webView.setDownloadListener { downloadUrl, userAgent, contentDisposition, mimetype, _ ->
            startDownload(context, downloadUrl, userAgent, contentDisposition, mimetype)
        }

        container.addView(webView)
    }

    fun loadUrl(url: String) {
        webView.loadUrl(url)
    }

    fun goBack() {
        if (webView.canGoBack()) webView.goBack()
    }

    fun goForward() {
        if (webView.canGoForward()) webView.goForward()
    }

    fun reload() {
        webView.reload()
    }

    fun stopLoading() {
        webView.stopLoading()
    }

    fun destroy() {
        webView.stopLoading()
        webView.setDownloadListener(null)
        container.removeView(webView)
        webView.removeAllViews()
        webView.destroy()
    }

    private fun startDownload(
        context: Context,
        url: String?,
        userAgent: String?,
        contentDisposition: String?,
        mimetype: String?,
    ) {
        if (url.isNullOrBlank()) return
        val fileName = URLUtil.guessFileName(url, contentDisposition, mimetype)
        try {
            val request = DownloadManager.Request(Uri.parse(url)).apply {
                setMimeType(mimetype)
                addRequestHeader("User-Agent", userAgent ?: webView.settings.userAgentString)
                CookieManager.getInstance().getCookie(url)
                    ?.takeIf { it.isNotEmpty() }
                    ?.let { addRequestHeader("Cookie", it) }
                setTitle(fileName)
                setDescription(context.getString(R.string.download_description))
                setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
                setDestinationInExternalFilesDir(context, Environment.DIRECTORY_DOWNLOADS, fileName)
            }
            val manager = context.getSystemService(Context.DOWNLOAD_SERVICE) as? DownloadManager
            if (manager == null) {
                Toast.makeText(context, R.string.download_failed, Toast.LENGTH_SHORT).show()
                return
            }
            manager.enqueue(request)
            Toast.makeText(context, R.string.download_started, Toast.LENGTH_SHORT).show()
        } catch (e: RuntimeException) {
            Log.w(TAG, "Download could not be enqueued", e)
            Toast.makeText(context, R.string.download_failed, Toast.LENGTH_SHORT).show()
        }
    }

    private companion object {
        const val TAG = "BravestTab"
    }
}
