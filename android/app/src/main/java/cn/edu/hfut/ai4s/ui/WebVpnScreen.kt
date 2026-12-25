package cn.edu.hfut.ai4s.ui

import android.annotation.SuppressLint
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.net.http.SslError
import android.webkit.ConsoleMessage
import android.webkit.CookieManager
import android.webkit.SslErrorHandler
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import cn.edu.hfut.ai4s.data.AppConstants
import cn.edu.hfut.ai4s.network.Ai4sClient
import kotlinx.coroutines.delay
import org.json.JSONObject

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun WebVpnScreen(
    mode: String, // "login" or "platform"
    upstreamUrl: String,
    savedUsername: String,
    savedPassword: String,
    onLoginSuccess: (cookieHeader: String) -> Unit,
    onClose: () -> Unit
) {
    val context = LocalContext.current
    val isLoginMode = mode == "login"
    val targetUrl = remember(mode, upstreamUrl) {
        if (isLoginMode) "${upstreamUrl.trimEnd('/')}/"
        else "${upstreamUrl.trimEnd('/')}/#/research/models"
    }
    val currentOnLoginSuccess by rememberUpdatedState(onLoginSuccess)

    var loadProgress by remember { mutableIntStateOf(0) }
    var isLoading by remember { mutableStateOf(true) }
    var currentPageUrl by remember { mutableStateOf(targetUrl) }
    var manualVerifySeq by remember { mutableIntStateOf(0) }
    var hasTicketDetected by remember { mutableStateOf(false) }
    var lastProbeDiagnostic by remember { mutableStateOf<String?>(null) }
    var domDiagText by remember { mutableStateOf("") }
    var diagDismissed by remember { mutableStateOf(false) }
    var blankDetected by remember { mutableStateOf(false) }
    val httpErrors = remember { mutableStateListOf<String>() }
    val consoleErrors = remember { mutableStateListOf<String>() }
    var statusTip by remember {
        mutableStateOf(
            if (isLoginMode) "请完成合工大统一身份认证，成功后将自动返回"
            else "查看额度与复制你的 sk- 密钥"
        )
    }
    var webViewRef by remember { mutableStateOf<WebView?>(null) }

    val looksLoggedInOnWebVpn = remember(currentPageUrl) {
        isWebVpnLoggedInUrl(currentPageUrl)
    }

    // Automatically run DOM diagnostic 2.5s after page changes so blank SPA screens explain themselves
    LaunchedEffect(currentPageUrl, isLoading) {
        if (isLoading) return@LaunchedEffect
        delay(2200)
        val wv = webViewRef ?: return@LaunchedEffect
        wv.evaluateJavascript(buildDomDiagnosticJs()) { raw ->
            val summary = formatDomDiagnostic(raw)
            domDiagText = summary.text
            if (summary.isBlank && !isLoginMode) {
                blankDetected = true
                diagDismissed = false
            } else if (!summary.isBlank) {
                blankDetected = false
            }
        }
    }

    // Poll CookieManager in login mode to capture HttpOnly wengine_vpn_ticketwebvpn_hfut_edu_cn
    LaunchedEffect(isLoginMode, upstreamUrl, manualVerifySeq) {
        if (!isLoginMode) return@LaunchedEffect
        var lastProbedCookie = ""
        var lastProbeAtMs = 0L
        val forceFirstCheck = manualVerifySeq > 0

        while (true) {
            if (!forceFirstCheck || lastProbeAtMs > 0L) {
                delay(900)
            }
            val pageUrlNow = currentPageUrl
            val onLoggedInPage = isWebVpnLoggedInUrl(pageUrlNow)
            val merged = collectWebVpnCookie(upstreamUrl, pageUrlNow)
            val hasTicket = merged.contains(AppConstants.TICKET_COOKIE_NAME)
            hasTicketDetected = hasTicket

            if (!hasTicket) {
                if (onLoggedInPage) {
                    statusTip = "页面已跳转，正在等待 WebVPN 写入票据…"
                }
                if (forceFirstCheck && lastProbeAtMs == 0L) {
                    lastProbeAtMs = System.currentTimeMillis()
                    lastProbeDiagnostic = "暂未检测到登录票据，请先完成 CAS 认证"
                }
                continue
            }

            val now = System.currentTimeMillis()
            val cookieChanged = merged != lastProbedCookie
            val dueForRecheck = (onLoggedInPage || forceFirstCheck) && (now - lastProbeAtMs >= 1800L)

            if (cookieChanged || dueForRecheck || (forceFirstCheck && lastProbeAtMs == 0L)) {
                lastProbedCookie = merged
                lastProbeAtMs = now
                if (onLoggedInPage) {
                    statusTip = "已检测到登录票据，正在验证连接…"
                }
                val probe = Ai4sClient.probeSession(upstreamUrl, merged)
                if (probe.alive) {
                    val finalCookie = probe.refreshedCookieHeader ?: merged
                    lastProbeDiagnostic = null
                    statusTip = "验证通过，正在返回…"
                    currentOnLoginSuccess(finalCookie)
                    break
                } else {
                    val diag = probe.error ?: if (probe.statusCode in 301..308) {
                        "认证跳转中（HTTP ${probe.statusCode}），请完成登录"
                    } else if (probe.statusCode > 0) {
                        "会话尚未就绪（HTTP ${probe.statusCode}）"
                    } else {
                        null
                    }
                    if (onLoggedInPage || forceFirstCheck) {
                        lastProbeDiagnostic = diag
                        if (diag != null) {
                            statusTip = diag
                        }
                    }
                }
            }
        }
    }

    DisposableEffect(Unit) {
        onDispose {
            webViewRef?.destroy()
        }
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = {
                    Column {
                        Text(
                            text = if (isLoginMode) "登录合工大 WebVPN" else "合工大 AI4S 科研平台",
                            fontSize = 16.sp,
                            fontWeight = FontWeight.Bold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                        Text(
                            text = statusTip,
                            fontSize = 11.5.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                },
                navigationIcon = {
                    IconButton(onClick = onClose) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "返回")
                    }
                },
                actions = {
                    if (isLoginMode) {
                        TextButton(onClick = { manualVerifySeq += 1 }) {
                            Text("立即验证", fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                        }
                    } else {
                        TextButton(
                            onClick = {
                                blankDetected = true
                                diagDismissed = false
                                webViewRef?.evaluateJavascript(buildDomDiagnosticJs()) { raw ->
                                    domDiagText = formatDomDiagnostic(raw).text
                                }
                            },
                            contentPadding = PaddingValues(horizontal = 6.dp, vertical = 0.dp)
                        ) {
                            Text("诊断", fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold)
                        }
                        TextButton(
                            onClick = {
                                try {
                                    val urlToOpen = currentPageUrl.ifBlank { targetUrl }
                                    context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(urlToOpen)))
                                } catch (_: Exception) {
                                }
                            },
                            contentPadding = PaddingValues(horizontal = 6.dp, vertical = 0.dp)
                        ) {
                            Text("浏览器", fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold)
                        }
                        TextButton(
                            onClick = {
                                httpErrors.clear()
                                consoleErrors.clear()
                                blankDetected = false
                                diagDismissed = false
                                webViewRef?.reload()
                            },
                            contentPadding = PaddingValues(horizontal = 6.dp, vertical = 0.dp)
                        ) {
                            Text("刷新", fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold)
                        }
                    }
                }
            )
        }
    ) { padding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
        ) {
            Column(modifier = Modifier.fillMaxSize()) {
                if (isLoading && loadProgress in 1..99) {
                    LinearProgressIndicator(
                        progress = { loadProgress / 100f },
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(3.dp)
                    )
                } else if (isLoading) {
                    LinearProgressIndicator(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(3.dp)
                    )
                }
                AndroidView(
                    modifier = Modifier
                        .fillMaxSize()
                        .weight(1f),
                    factory = { ctx ->
                        WebView(ctx).apply {
                            webViewRef = this
                            // Enable temporary DevTools inspection on test build (turn off before final release)
                            WebView.setWebContentsDebuggingEnabled(true)
                            configureWebView(this, isPlatformPage = !isLoginMode)
                            webChromeClient = object : WebChromeClient() {
                                override fun onProgressChanged(view: WebView?, newProgress: Int) {
                                    loadProgress = newProgress
                                    isLoading = newProgress < 100
                                }

                                override fun onConsoleMessage(consoleMessage: ConsoleMessage?): Boolean {
                                    val level = consoleMessage?.messageLevel()
                                    val msg = consoleMessage?.message().orEmpty().trim()
                                    val src = consoleMessage?.sourceId().orEmpty().substringAfterLast('/')
                                    val line = consoleMessage?.lineNumber() ?: 0
                                    if (msg.isNotBlank() &&
                                        (level == ConsoleMessage.MessageLevel.ERROR ||
                                            (level == ConsoleMessage.MessageLevel.WARNING &&
                                                (msg.contains("CORS", ignoreCase = true) ||
                                                    msg.contains("blocked", ignoreCase = true) ||
                                                    msg.contains("module", ignoreCase = true))))
                                    ) {
                                        val entry = "[$src:$line] ${msg.take(120)}"
                                        if (consoleErrors.size >= 6) consoleErrors.removeAt(0)
                                        if (!consoleErrors.contains(entry)) consoleErrors.add(entry)
                                        if (!isLoginMode && !msg.contains("Unexpected token '<'")) {
                                            statusTip = "页面异常：${msg.take(60)}"
                                            diagDismissed = false
                                        }
                                    }
                                    return super.onConsoleMessage(consoleMessage)
                                }
                            }
                            webViewClient = object : WebViewClient() {
                                override fun shouldOverrideUrlLoading(
                                    view: WebView?,
                                    request: WebResourceRequest?
                                ): Boolean = false

                                override fun onPageStarted(
                                    view: WebView?,
                                    url: String?,
                                    favicon: Bitmap?
                                ) {
                                    super.onPageStarted(view, url, favicon)
                                    isLoading = true
                                    blankDetected = false
                                    if (!url.isNullOrBlank()) {
                                        currentPageUrl = url
                                        val lower = url.lowercase()
                                        val isAuthPage = isAuthOrLoginUrl(lower)
                                        view?.settings?.apply {
                                            useWideViewPort = !isAuthPage && !isLoginMode
                                            loadWithOverviewMode = !isAuthPage && !isLoginMode
                                        }
                                        if (!isLoginMode && isAuthPage) {
                                            statusTip = "请先完成统一身份认证，成功后自动进入平台"
                                        }
                                    }
                                }

                                override fun doUpdateVisitedHistory(
                                    view: WebView?,
                                    url: String?,
                                    isReload: Boolean
                                ) {
                                    super.doUpdateVisitedHistory(view, url, isReload)
                                    if (!url.isNullOrBlank()) {
                                        currentPageUrl = url
                                    }
                                }

                                override fun onReceivedError(
                                    view: WebView?,
                                    request: WebResourceRequest?,
                                    error: WebResourceError?
                                ) {
                                    super.onReceivedError(view, request, error)
                                    val urlStr = request?.url?.toString().orEmpty()
                                    val shortPath = urlStr.substringAfter("webvpn.hfut.edu.cn").take(64).ifBlank { urlStr.take(64) }
                                    val errDesc = "NET(${error?.errorCode}) ${error?.description}: $shortPath"
                                    if (request?.isForMainFrame == true) {
                                        statusTip = "页面加载出错：${error?.description ?: "请检查网络"}"
                                        diagDismissed = false
                                    }
                                    if (!urlStr.endsWith("favicon.ico")) {
                                        if (httpErrors.size >= 8) httpErrors.removeAt(0)
                                        if (!httpErrors.contains(errDesc)) httpErrors.add(errDesc)
                                    }
                                }

                                override fun onReceivedHttpError(
                                    view: WebView?,
                                    request: WebResourceRequest?,
                                    errorResponse: WebResourceResponse?
                                ) {
                                    super.onReceivedHttpError(view, request, errorResponse)
                                    val code = errorResponse?.statusCode ?: 0
                                    val urlStr = request?.url?.toString().orEmpty()
                                    if (code >= 400 && !urlStr.endsWith("favicon.ico")) {
                                        val shortPath = urlStr.substringAfter("webvpn.hfut.edu.cn").take(64).ifBlank { urlStr.take(64) }
                                        val entry = "HTTP $code ${if (request?.isForMainFrame == true) "[主文档] " else ""}$shortPath"
                                        if (httpErrors.size >= 8) httpErrors.removeAt(0)
                                        if (!httpErrors.contains(entry)) httpErrors.add(entry)
                                        if (request?.isForMainFrame == true) {
                                            statusTip = "页面返回 HTTP $code"
                                            diagDismissed = false
                                        }
                                    }
                                }

                                override fun onReceivedSslError(
                                    view: WebView?,
                                    handler: SslErrorHandler?,
                                    error: SslError?
                                ) {
                                    val entry = "SSL(${error?.primaryError}) ${error?.url.orEmpty().take(50)}"
                                    if (httpErrors.size >= 8) httpErrors.removeAt(0)
                                    if (!httpErrors.contains(entry)) httpErrors.add(entry)
                                    statusTip = "SSL 证书异常（代码 ${error?.primaryError}）"
                                    diagDismissed = false
                                    handler?.cancel()
                                }

                                override fun onPageCommitVisible(view: WebView?, url: String?) {
                                    super.onPageCommitVisible(view, url)
                                    if (!isLoginMode) {
                                        view?.evaluateJavascript(
                                            "(function(){if(window.__ai4sDiagHook)return;window.__ai4sDiagHook=1;window.addEventListener('unhandledrejection',function(e){var r=e&&e.reason;console.error('REJECT: '+(r&&(r.message||r.stack||String(r))||'unknown'));});window.addEventListener('error',function(e){if(e&&e.message)console.error('WINERR: '+e.message);});})();",
                                            null
                                        )
                                    }
                                    val u = url.orEmpty().lowercase()
                                    if (isCasLoginUrl(u)) {
                                        view?.settings?.apply {
                                            useWideViewPort = false
                                            loadWithOverviewMode = false
                                        }
                                        view?.evaluateJavascript(buildCasMobileFixJs(), null)
                                    }
                                }

                                override fun onPageFinished(view: WebView?, url: String?) {
                                    super.onPageFinished(view, url)
                                    isLoading = false
                                    if (!url.isNullOrBlank()) {
                                        currentPageUrl = url
                                    }
                                    val u = url.orEmpty().lowercase()
                                    if (isCasLoginUrl(u)) {
                                        view?.settings?.apply {
                                            useWideViewPort = false
                                            loadWithOverviewMode = false
                                        }
                                        view?.evaluateJavascript(buildCasMobileFixJs(), null)
                                    } else if (!isLoginMode && u.contains("webvpn.hfut.edu.cn") && !isAuthOrLoginUrl(u)) {
                                        view?.settings?.apply {
                                            useWideViewPort = true
                                            loadWithOverviewMode = true
                                        }
                                        if (consoleErrors.isEmpty() && httpErrors.isEmpty()) {
                                            statusTip = "查看额度与复制你的 sk- 密钥"
                                        }
                                    }
                                    if (savedUsername.isNotBlank() &&
                                        savedPassword.isNotBlank() &&
                                        u.contains("hfut.edu.cn") &&
                                        isAuthOrLoginUrl(u)
                                    ) {
                                        view?.evaluateJavascript(
                                            buildPrefillJs(savedUsername, savedPassword),
                                            null
                                        )
                                    }
                                    view?.evaluateJavascript(buildDomDiagnosticJs()) { raw ->
                                        val summary = formatDomDiagnostic(raw)
                                        domDiagText = summary.text
                                        if (summary.isBlank && !isLoginMode) {
                                            blankDetected = true
                                        }
                                    }
                                }
                            }
                            loadUrl(targetUrl)
                        }
                    }
                )
            }

            // Diagnostic card for blank AI4S SPA screens / HTTP errors / JS errors
            val shouldShowDiag = !isLoginMode && !diagDismissed &&
                (blankDetected || httpErrors.isNotEmpty() || consoleErrors.isNotEmpty())
            if (shouldShowDiag) {
                val diagReport = buildString {
                    if (domDiagText.isNotBlank()) appendLine(domDiagText)
                    if (httpErrors.isNotEmpty()) {
                        appendLine("HTTP/网络异常:")
                        httpErrors.forEach { appendLine("• $it") }
                    }
                    if (consoleErrors.isNotEmpty()) {
                        appendLine("JS 报错:")
                        consoleErrors.forEach { appendLine("• $it") }
                    }
                }.trim()
                Surface(
                    modifier = Modifier
                        .align(Alignment.TopCenter)
                        .fillMaxWidth()
                        .padding(12.dp),
                    shape = RoundedCornerShape(16.dp),
                    shadowElevation = 6.dp,
                    color = MaterialTheme.colorScheme.surface.copy(alpha = 0.97f)
                ) {
                    Column(modifier = Modifier.padding(14.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text(
                                text = "白屏/异常实时诊断",
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Bold
                            )
                            Row {
                                TextButton(
                                    onClick = {
                                        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                                        cm.setPrimaryClip(ClipData.newPlainText("AI4S-Diag", diagReport))
                                        statusTip = "诊断信息已复制"
                                    },
                                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 0.dp)
                                ) {
                                    Text("复制", fontSize = 12.sp)
                                }
                                TextButton(
                                    onClick = { diagDismissed = true },
                                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 0.dp)
                                ) {
                                    Text("收起", fontSize = 12.sp)
                                }
                            }
                        }
                        SelectionContainer {
                            Text(
                                text = diagReport.ifBlank { "页面已加载但内容为空，正在采集详情…" },
                                fontFamily = FontFamily.Monospace,
                                fontSize = 11.sp,
                                lineHeight = 16.sp,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                        Spacer(Modifier.height(6.dp))
                        TextButton(
                            onClick = {
                                try {
                                    context.startActivity(
                                        Intent(Intent.ACTION_VIEW, Uri.parse(currentPageUrl.ifBlank { targetUrl }))
                                    )
                                } catch (_: Exception) {
                                }
                            },
                            contentPadding = PaddingValues(horizontal = 0.dp, vertical = 0.dp)
                        ) {
                            Text("改用系统浏览器打开 ↗", fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold)
                        }
                    }
                }
            }

            // Friendly status pill after CAS redirects back to WebVPN so user never stares at a blank SPA
            if (isLoginMode && (looksLoggedInOnWebVpn || lastProbeDiagnostic != null)) {
                Surface(
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .padding(horizontal = 16.dp, vertical = 20.dp),
                    shape = RoundedCornerShape(16.dp),
                    shadowElevation = 6.dp,
                    color = MaterialTheme.colorScheme.surface.copy(alpha = 0.96f)
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        if (lastProbeDiagnostic == null) {
                            CircularProgressIndicator(
                                modifier = Modifier.size(18.dp),
                                strokeWidth = 2.2.dp
                            )
                        }
                        Column(modifier = Modifier.weight(1f, fill = false)) {
                            Text(
                                text = lastProbeDiagnostic
                                    ?: if (hasTicketDetected) "已登录 WebVPN，正在验证并返回…"
                                    else "认证跳转中，正在等待会话票据…",
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Medium
                            )
                            if (lastProbeDiagnostic != null) {
                                Spacer(modifier = Modifier.height(2.dp))
                                Text(
                                    text = "可点右上角「立即验证」重试",
                                    fontSize = 11.5.sp,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                        }
                        if (lastProbeDiagnostic != null) {
                            Spacer(modifier = Modifier.width(4.dp))
                            TextButton(onClick = { manualVerifySeq += 1 }) {
                                Text("重试", fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold)
                            }
                        }
                    }
                }
            }
        }
    }
}

private fun isCasLoginUrl(lowerUrl: String): Boolean {
    return lowerUrl.contains("cas/login") ||
        (lowerUrl.contains("cas.hfut.edu.cn") && lowerUrl.contains("login"))
}

private fun isAuthOrLoginUrl(lowerUrl: String): Boolean {
    return lowerUrl.contains("/login") ||
        lowerUrl.contains("cas/login") ||
        lowerUrl.contains("cas.hfut.edu.cn")
}

private fun isWebVpnLoggedInUrl(url: String): Boolean {
    val lower = url.lowercase()
    return lower.contains("webvpn.hfut.edu.cn") && !isAuthOrLoginUrl(lower)
}

private fun collectWebVpnCookie(upstreamUrl: String, currentPageUrl: String): String {
    val cm = CookieManager.getInstance()
    cm.flush()
    val origin = AppConstants.WEBVPN_ORIGIN
    val originSlash = "$origin/"
    return Ai4sClient.mergeCookieStrings(
        cm.getCookie(origin),
        cm.getCookie(originSlash),
        cm.getCookie(upstreamUrl),
        cm.getCookie("${upstreamUrl.trimEnd('/')}/"),
        currentPageUrl.takeIf { it.startsWith("https://webvpn.hfut.edu.cn") }?.let { cm.getCookie(it) }
    )
}

@SuppressLint("SetJavaScriptEnabled")
private fun configureWebView(webView: WebView, isPlatformPage: Boolean) {
    CookieManager.getInstance().setAcceptCookie(true)
    CookieManager.getInstance().setAcceptThirdPartyCookies(webView, true)
    webView.settings.apply {
        javaScriptEnabled = true
        domStorageEnabled = true
        javaScriptCanOpenWindowsAutomatically = true
        setSupportMultipleWindows(false)
        // Login pages must match the real phone width so CAS media queries don't push .box off-screen.
        useWideViewPort = isPlatformPage
        loadWithOverviewMode = isPlatformPage
        setSupportZoom(true)
        builtInZoomControls = true
        displayZoomControls = false
        cacheMode = WebSettings.LOAD_DEFAULT
        mixedContentMode = WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE

        // Strip "; wv" so WrdVPN & the AI4S SPA treat WebView as standard Chrome
        val defaultUa = userAgentString.orEmpty().replace("; wv", "")
        userAgentString = if (isPlatformPage) {
            "Mozilla/5.0 (Linux; Android 13; Pixel 7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36"
        } else {
            defaultUa
        }
    }
}

/**
 * HFUT CAS login uses `margin-left: 56%; width: 400px` with `html, body { overflow: hidden }`
 * and WrdVPN injects `<base target="_blank">`. When a mobile WebView briefly resolves a desktop
 * layout width, the entire login card gets pushed off-screen right, leaving a blank grey page.
 */
private fun buildCasMobileFixJs(): String {
    return """
        (function() {
          try {
            var metas = document.querySelectorAll('meta[name="viewport"]');
            for (var i = 0; i < metas.length; i++) {
              metas[i].setAttribute('content', 'width=device-width, initial-scale=1.0, maximum-scale=1.0, user-scalable=no');
            }
            var bases = document.querySelectorAll('base');
            for (var j = 0; j < bases.length; j++) {
              bases[j].setAttribute('target', '_self');
            }
            if (!document.getElementById('hfut-ai4s-cas-mobile-fix')) {
              var style = document.createElement('style');
              style.id = 'hfut-ai4s-cas-mobile-fix';
              style.textContent =
                'html, body { width: 100% !important; height: auto !important; min-height: 100% !important; overflow-x: hidden !important; overflow-y: auto !important; margin: 0 !important; padding: 0 !important; }' +
                '.fluid_container, .header-wrap, #footWrap, .browser, #browser360 { display: none !important; }' +
                '#login-form { width: 100% !important; height: auto !important; margin: 0 !important; padding: 12px 0 36px !important; }' +
                '.box, #login { margin: 0 auto !important; left: auto !important; right: auto !important; width: calc(100% - 24px) !important; max-width: 420px !important; height: auto !important; box-sizing: border-box !important; border-radius: 14px !important; background: #fff !important; }' +
                '#InputLogin { display: block !important; }' +
                '.required, .button-submit { width: 100% !important; box-sizing: border-box !important; }';
              (document.head || document.documentElement).appendChild(style);
            }
            window.scrollTo(0, 0);
          } catch (e) {}
        })();
    """.trimIndent()
}

private data class DomDiagnosticSummary(
    val text: String,
    val isBlank: Boolean
)

private fun buildDomDiagnosticJs(): String {
    return """
        (function() {
          try {
            var u = location.href || '';
            var t = document.title || '';
            var b = (document.body ? (document.body.innerText || '') : '').replace(/\s+/g, ' ').trim();
            var children = document.body ? document.body.children.length : -1;
            var htmlLen = document.documentElement ? document.documentElement.innerHTML.length : -1;
            var rootEl = document.querySelector('#app, #root, [data-v-app]') || document.body.firstElementChild;
            var rootLen = rootEl ? (rootEl.innerHTML || '').length : -1;
            var rootInfo = 'none';
            if (rootEl) {
              var rr = rootEl.getBoundingClientRect();
              var rc = getComputedStyle(rootEl);
              rootInfo = rootEl.tagName + (rootEl.id ? '#' + rootEl.id : '') +
                ' ' + Math.round(rr.left) + ',' + Math.round(rr.top) + ' ' + Math.round(rr.width) + 'x' + Math.round(rr.height) +
                ' op=' + rc.opacity + ' vis=' + rc.visibility + ' disp=' + rc.display + ' ov=' + rc.overflow + ' bg=' + rc.backgroundColor;
            }
            var cx = Math.floor(window.innerWidth / 2);
            var cy = Math.floor(window.innerHeight / 2);
            var hit = document.elementFromPoint(cx, cy);
            var hitInfo = 'none';
            if (hit) {
              var hc = getComputedStyle(hit);
              hitInfo = hit.tagName + (hit.id ? '#' + hit.id : '') +
                (hit.className && typeof hit.className === 'string' ? '.' + hit.className.trim().split(/\s+/).slice(0,2).join('.') : '') +
                ' bg=' + hc.backgroundColor + ' op=' + hc.opacity + ' z=' + hc.zIndex;
            }
            var h1 = document.querySelector('h1, h2, .el-card, main, [class*="model"]');
            var h1Info = 'none';
            if (h1) {
              var hr = h1.getBoundingClientRect();
              var h1c = getComputedStyle(h1);
              h1Info = h1.tagName + ' ' + Math.round(hr.left) + ',' + Math.round(hr.top) + ' ' + Math.round(hr.width) + 'x' + Math.round(hr.height) + ' op=' + h1c.opacity + ' vis=' + h1c.visibility;
            }
            return JSON.stringify({
              url: u,
              title: t,
              vp: window.innerWidth + 'x' + window.innerHeight + ' scroll=' + (document.body ? document.body.scrollWidth + 'x' + document.body.scrollHeight : ''),
              textLen: b.length,
              textHead: b.slice(0, 60),
              children: children,
              rootLen: rootLen,
              rootInfo: rootInfo,
              hitInfo: hitInfo,
              h1Info: h1Info,
              htmlLen: htmlLen
            });
          } catch (e) {
            return JSON.stringify({ err: String(e) });
          }
        })();
    """.trimIndent()
}

private fun formatDomDiagnostic(rawJsResult: String?): DomDiagnosticSummary {
    if (rawJsResult.isNullOrBlank() || rawJsResult == "null") {
        return DomDiagnosticSummary("DOM: 读取为空", isBlank = false)
    }
    return try {
        val unquoted = if (rawJsResult.startsWith("\"")) {
            JSONObject("{\"v\":$rawJsResult}").optString("v", rawJsResult)
        } else {
            rawJsResult
        }
        val obj = JSONObject(unquoted)
        val err = if (obj.has("err") && !obj.isNull("err")) obj.optString("err", "") else ""
        if (err.isNotBlank()) {
            return DomDiagnosticSummary("DOM异常: $err", isBlank = true)
        }
        val fullUrl = obj.optString("url", "")
        val shortUrl = fullUrl.substringAfter("webvpn.hfut.edu.cn").take(76).ifBlank { fullUrl.take(76) }
        val title = obj.optString("title", "")
        val vp = obj.optString("vp", "")
        val textLen = obj.optInt("textLen", 0)
        val textHead = obj.optString("textHead", "")
        val rootLen = obj.optInt("rootLen", -1)
        val rootInfo = obj.optString("rootInfo", "")
        val hitInfo = obj.optString("hitInfo", "")
        val h1Info = obj.optString("h1Info", "")
        val text = buildString {
            appendLine("URL: $shortUrl")
            appendLine("标题: ${title.ifBlank { "(空)" }} | vp=$vp")
            appendLine("textLen=$textLen | rootLen=$rootLen")
            appendLine("root: $rootInfo")
            appendLine("centerHit: $hitInfo")
            append("firstNode: $h1Info")
            if (textHead.isNotBlank()) {
                appendLine()
                append("text: $textHead")
            }
        }
        DomDiagnosticSummary(text = text, isBlank = textLen < 5)
    } catch (_: Exception) {
        DomDiagnosticSummary("DOM原始: ${rawJsResult.take(140)}", isBlank = false)
    }
}

private fun buildPrefillJs(username: String, password: String): String {
    val u = JSONObject.quote(username)
    val p = JSONObject.quote(password)
    return """
        (function() {
          try {
            var u = $u, p = $p;
            var setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
            function fill(el, val) {
              if (!el || el.value) return false;
              setter.call(el, val);
              el.dispatchEvent(new Event('input', { bubbles: true }));
              el.dispatchEvent(new Event('change', { bubbles: true }));
              return true;
            }
            var passEl = document.querySelector('input[type="password"]:not([disabled])') || document.querySelector('#password');
            var userEl = document.querySelector('#username:not([disabled])')
              || document.querySelector('input[name="username"]:not([disabled])')
              || document.querySelector('input[placeholder*="学号"]:not([disabled])')
              || document.querySelector('input[type="text"]:not([disabled])');
            if (userEl && passEl) {
              fill(userEl, u);
              fill(passEl, p);
            }
          } catch (e) {}
        })();
    """.trimIndent()
}
