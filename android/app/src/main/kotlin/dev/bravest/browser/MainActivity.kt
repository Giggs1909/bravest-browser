package dev.bravest.browser

import android.app.Dialog
import android.content.Context
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.net.Uri
import android.os.Bundle
import android.view.Gravity
import android.view.KeyEvent
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.ScrollView
import android.widget.TextView
import androidx.activity.OnBackPressedCallback
import androidx.appcompat.app.AppCompatActivity

class MainActivity : AppCompatActivity(), Tab.Listener {
    private lateinit var container: FrameLayout
    private lateinit var omnibox: EditText
    private lateinit var progressBar: ProgressBar
    private lateinit var backButton: TextView
    private lateinit var forwardButton: TextView
    private lateinit var reloadButton: TextView
    private lateinit var tabCountButton: TextView

    private val tabs = mutableListOf<Tab>()
    private var activeIndex = -1
    private val activeTab: Tab? get() = tabs.getOrNull(activeIndex)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)

        container = findViewById(R.id.content_container)
        omnibox = findViewById(R.id.omnibox)
        progressBar = findViewById(R.id.progress_bar)
        backButton = findViewById(R.id.back_button)
        forwardButton = findViewById(R.id.forward_button)
        reloadButton = findViewById(R.id.reload_button)
        tabCountButton = findViewById(R.id.tab_count_button)

        backButton.setOnClickListener { activeTab?.goBack() }
        forwardButton.setOnClickListener { activeTab?.goForward() }
        reloadButton.setOnClickListener {
            val tab = activeTab ?: return@setOnClickListener
            if (tab.webView.progress in 1..99) tab.stopLoading() else tab.reload()
        }
        tabCountButton.setOnClickListener { showTabs() }

        omnibox.setOnEditorActionListener { _, actionId, event ->
            val enter = event?.keyCode == KeyEvent.KEYCODE_ENTER && event.action == KeyEvent.ACTION_DOWN
            if (actionId == EditorInfo.IME_ACTION_GO ||
                actionId == EditorInfo.IME_ACTION_DONE ||
                actionId == EditorInfo.IME_ACTION_SEND ||
                enter
            ) {
                submitOmnibox()
                true
            } else {
                false
            }
        }

        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                navigateBack()
            }
        })

        val restoredUrls = savedInstanceState?.getStringArrayList(KEY_URLS)
        if (restoredUrls.isNullOrEmpty()) {
            newTab(HOME_URL)
        } else {
            restoredUrls.forEach { newTab(it, select = false) }
            val restoredIndex = savedInstanceState?.getInt(KEY_ACTIVE, 0) ?: 0
            selectTab(restoredIndex.coerceIn(0, tabs.lastIndex))
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        outState.putStringArrayList(KEY_URLS, ArrayList(tabs.map { it.url.ifBlank { HOME_URL } }))
        outState.putInt(KEY_ACTIVE, activeIndex.coerceAtLeast(0))
        super.onSaveInstanceState(outState)
    }

    override fun onDestroy() {
        tabs.forEach { it.destroy() }
        tabs.clear()
        activeIndex = -1
        super.onDestroy()
    }

    private fun newTab(url: String = HOME_URL, select: Boolean = true): Tab {
        val tab = Tab(this, container, this)
        tabs.add(tab)
        tab.loadUrl(url)
        if (select) {
            selectTab(tabs.lastIndex)
        } else {
            updateTabCount()
        }
        return tab
    }

    private fun selectTab(index: Int) {
        if (index !in tabs.indices) return
        activeIndex = index
        for (i in tabs.indices) {
            tabs[i].webView.visibility = if (i == index) View.VISIBLE else View.GONE
        }
        val tab = tabs[index]
        omnibox.clearFocus()
        hideKeyboard()
        val shown = displayUrl(tab.url)
        omnibox.setText(shown)
        omnibox.setSelection(shown.length)
        progressBar.progress = tab.progress
        progressBar.visibility = if (tab.progress in 1..99) View.VISIBLE else View.INVISIBLE
        updateNavigation()
        updateTabCount()
        tab.webView.requestFocus()
    }

    private fun closeTab(index: Int) {
        if (index !in tabs.indices) return
        val wasActive = index == activeIndex
        val removed = tabs.removeAt(index)
        removed.destroy()
        if (tabs.isEmpty()) {
            activeIndex = -1
            newTab(HOME_URL)
            return
        }
        val target = when {
            wasActive -> index.coerceAtMost(tabs.lastIndex)
            index < activeIndex -> activeIndex - 1
            else -> activeIndex
        }
        selectTab(target)
    }

    private fun navigateBack() {
        val tab = activeTab
        when {
            tab == null -> finish()
            tab.canGoBack -> tab.goBack()
            tabs.size > 1 -> closeTab(activeIndex)
            else -> finish()
        }
    }

    private fun submitOmnibox() {
        val raw = omnibox.text.toString()
        if (raw.isBlank()) return
        val target = resolveInput(raw)
        omnibox.clearFocus()
        hideKeyboard()
        val tab = activeTab
        if (tab == null) {
            newTab(target)
        } else {
            val shown = displayUrl(target)
            omnibox.setText(shown)
            omnibox.setSelection(shown.length)
            tab.loadUrl(target)
        }
    }

    private fun updateNavigation() {
        val tab = activeTab
        setButtonEnabled(backButton, tab?.canGoBack == true)
        setButtonEnabled(forwardButton, tab?.canGoForward == true)
        setButtonEnabled(reloadButton, tab != null)
    }

    private fun setButtonEnabled(view: TextView, enabled: Boolean) {
        view.isEnabled = enabled
        view.alpha = if (enabled) 1f else 0.3f
    }

    private fun updateTabCount() {
        tabCountButton.text = tabs.size.toString()
        tabCountButton.contentDescription = getString(R.string.tabs_count, tabs.size)
    }

    private fun hideKeyboard() {
        val imm = getSystemService(Context.INPUT_METHOD_SERVICE) as? InputMethodManager ?: return
        val token = (currentFocus ?: omnibox).windowToken
        imm.hideSoftInputFromWindow(token, 0)
    }

    private fun displayUrl(url: String): String {
        return if (url.isEmpty() || url == HOME_URL || url == "about:blank") "" else url
    }

    private fun resolveInput(raw: String): String {
        val input = raw.trim()
        if (input.isEmpty()) return HOME_URL
        if (URL_SCHEME.containsMatchIn(input) || SPECIAL_SCHEME.containsMatchIn(input)) return input
        if ('.' in input && input.none { it.isWhitespace() }) return "https://$input"
        return SEARCH_ENDPOINT + Uri.encode(input)
    }

    override fun onTabUrl(tab: Tab, url: String?) {
        if (tab !== activeTab) return
        if (!omnibox.hasFocus()) {
            val shown = displayUrl(url.orEmpty())
            omnibox.setText(shown)
            omnibox.setSelection(shown.length)
        }
        updateNavigation()
    }

    override fun onTabTitle(tab: Tab, title: String?) {
        // The switcher reads tab.title when it opens; no toolbar state changes here.
    }

    override fun onTabProgress(tab: Tab, progress: Int) {
        if (tab !== activeTab) return
        val clamped = progress.coerceIn(0, 100)
        progressBar.progress = clamped
        progressBar.visibility = if (clamped in 1..99) View.VISIBLE else View.INVISIBLE
        if (clamped >= 100) updateNavigation()
    }

    private fun showTabs() {
        val dialog = Dialog(this)
        val pad = 16.dp()
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Color.BLACK)
            setPadding(pad, pad, pad, pad)
        }

        val heading = TextView(this).apply {
            text = getString(R.string.tabs_title)
            setTextColor(Color.WHITE)
            textSize = 20f
            setPadding(8.dp(), 4.dp(), 8.dp(), 12.dp())
        }
        root.addView(heading)

        val list = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        val inflater = LayoutInflater.from(this)
        tabs.forEachIndexed { index, tab ->
            val row = inflater.inflate(R.layout.item_tab, list, false)
            row.findViewById<TextView>(R.id.tab_title).text =
                tab.title.ifBlank { getString(R.string.new_tab) }
            row.findViewById<TextView>(R.id.tab_url).text =
                tab.url.ifBlank { getString(R.string.home_url_label) }
            if (index == activeIndex) {
                row.setBackgroundColor(getColor(R.color.surface))
            }
            row.setOnClickListener {
                selectTab(index)
                dialog.dismiss()
            }
            row.findViewById<TextView>(R.id.tab_close).setOnClickListener {
                closeTab(index)
                dialog.dismiss()
                if (tabs.size > 1) showTabs()
            }
            list.addView(row)
        }

        val scroll = ScrollView(this).apply {
            isFillViewport = false
            addView(list)
        }
        root.addView(
            scroll,
            LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f),
        )

        val newTabButton = TextView(this).apply {
            text = getString(R.string.new_tab_action)
            setTextColor(getColor(R.color.accent))
            textSize = 17f
            gravity = Gravity.CENTER
            minHeight = 48.dp()
            setPadding(12.dp(), 12.dp(), 12.dp(), 12.dp())
            isClickable = true
            isFocusable = true
            setOnClickListener {
                newTab(HOME_URL)
                dialog.dismiss()
            }
        }
        root.addView(
            newTabButton,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ),
        )

        dialog.setContentView(root)
        dialog.window?.setBackgroundDrawable(ColorDrawable(Color.BLACK))
        dialog.show()
        dialog.window?.setLayout(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
    }

    private fun Int.dp(): Int = (this * resources.displayMetrics.density).toInt()

    private companion object {
        const val HOME_URL = "file:///android_asset/home.html"
        const val SEARCH_ENDPOINT = "https://search.brave.com/search?q="
        const val KEY_URLS = "bravest.tab.urls"
        const val KEY_ACTIVE = "bravest.tab.active"
        val URL_SCHEME = Regex("^[a-zA-Z][a-zA-Z0-9+.-]*://")
        val SPECIAL_SCHEME = Regex("^(about|data|file|mailto|tel):", RegexOption.IGNORE_CASE)
    }
}
