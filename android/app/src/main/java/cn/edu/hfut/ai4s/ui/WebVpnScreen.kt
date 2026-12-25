package cn.edu.hfut.ai4s.ui

import android.annotation.SuppressLint
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.net.http.SslError
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.SslErrorHandler
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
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
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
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
                                try {
                                    val urlToOpen = currentPageUrl.ifBlank { targetUrl }
                                    context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(urlToOpen)))
                                } catch (_: Exception) {
                                }
                            },
                            contentPadding = PaddingValues(horizontal = 8.dp, vertical = 0.dp)
                        ) {
                            Text("浏览器", fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold)
                        }
                        TextButton(
                            onClick = { webViewRef?.reload() },
                            contentPadding = PaddingValues(horizontal = 8.dp, vertical = 0.dp)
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
                            // CRITICAL: Without MATCH_PARENT layoutParams, Compose AndroidView defaults
                            // WebView to WRAP_CONTENT, causing Chromium to resolve CSS 100%/100vh as 0px
                            // and rendering both HFUT CAS login and AI4S React SPA as blank screens.
                            layoutParams = ViewGroup.LayoutParams(
                                ViewGroup.LayoutParams.MATCH_PARENT,
                                ViewGroup.LayoutParams.MATCH_PARENT
                            )
                            webViewRef = this
                            configureWebView(this, allowWideZoom = !isLoginMode)
                            webChromeClient = object : WebChromeClient() {
                                override fun onProgressChanged(view: WebView?, newProgress: Int) {
                                    loadProgress = newProgress
                                    isLoading = newProgress < 100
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
                                    if (!url.isNullOrBlank()) {
                                        currentPageUrl = url
                                        if (!isLoginMode && isAuthOrLoginUrl(url.lowercase())) {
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
                                    if (request?.isForMainFrame == true) {
                                        statusTip = "页面加载出错：${error?.description ?: "请检查网络"}"
                                    }
                                }

                                override fun onReceivedSslError(
                                    view: WebView?,
                                    handler: SslErrorHandler?,
                                    error: SslError?
                                ) {
                                    statusTip = "SSL 证书校验失败（代码 ${error?.primaryError}）"
                                    handler?.cancel()
                                }

                                override fun onPageCommitVisible(view: WebView?, url: String?) {
                                    super.onPageCommitVisible(view, url)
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
                                            loadWithOverviewMode = false
                                        }
                                        view?.evaluateJavascript(buildPlatformMobileFixJs(), null)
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
                                            loadWithOverviewMode = false
                                        }
                                        statusTip = "查看额度与复制你的 sk- 密钥（支持双指缩放）"
                                        view?.evaluateJavascript(buildPlatformMobileFixJs(), null)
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
                                }
                            }
                            loadUrl(targetUrl)
                        }
                    }
                )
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
private fun configureWebView(webView: WebView, allowWideZoom: Boolean) {
    CookieManager.getInstance().setAcceptCookie(true)
    CookieManager.getInstance().setAcceptThirdPartyCookies(webView, true)
    webView.settings.apply {
        javaScriptEnabled = true
        domStorageEnabled = true
        javaScriptCanOpenWindowsAutomatically = true
        setSupportMultipleWindows(false)
        // Login pages stay strictly device-width; platform pages allow pinch-zooming in & out freely.
        useWideViewPort = allowWideZoom
        loadWithOverviewMode = false
        setSupportZoom(true)
        builtInZoomControls = true
        displayZoomControls = false
        cacheMode = WebSettings.LOAD_DEFAULT
        mixedContentMode = WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE

        // Strip "; wv" so WrdVPN & the AI4S SPA treat WebView as standard Chrome
        userAgentString = userAgentString.orEmpty().replace("; wv", "")
    }
}

/**
 * Unlocks free pinch-to-zoom (0.35x - 3.0x), makes AntD modals (e.g. "新建 API 密钥") fit & scroll
 * cleanly on phones, and keeps a 0px height safety net for OEM WebViews.
 */
private fun buildPlatformMobileFixJs(): String {
    return """
        (function() {
          try {
            var vp = document.querySelector('meta[name="viewport"]');
            if (!vp) {
              vp = document.createElement('meta');
              vp.name = 'viewport';
              (document.head || document.documentElement).appendChild(vp);
            }
            vp.setAttribute('content', 'width=device-width, initial-scale=1.0, minimum-scale=0.35, maximum-scale=3.0, user-scalable=yes');

            var st = document.getElementById('hfut-ai4s-platform-mobile-fix');
            if (!st) {
              st = document.createElement('style');
              st.id = 'hfut-ai4s-platform-mobile-fix';
              (document.head || document.documentElement).appendChild(st);
            }
            var extraHeight = '';
            var root = document.getElementById('root');
            if (root && root.getBoundingClientRect().height < 50 && window.innerHeight > 100) {
              var h = window.innerHeight + 'px';
              extraHeight = 'html, body, #root, .runtime-keep-alive-layout-no, .runtime-keep-alive-layout-no > div { height: ' + h + ' !important; min-height: ' + h + ' !important; } ';
            }
            st.textContent = extraHeight +
              '.ant-modal-wrap { overflow: auto !important; -webkit-overflow-scrolling: touch !important; }' +
              '.ant-modal { max-width: calc(100vw - 24px) !important; margin: 16px auto !important; }' +
              '.ant-modal-content { max-height: 85vh !important; overflow-y: auto !important; }' +
              '.ant-drawer-content-wrapper { max-width: 100vw !important; }';
          } catch (e) {}
        })();
    """.trimIndent()
}

/**
 * HFUT CAS login uses `margin-left: 56%; width: 400px` with `html, body { overflow: hidden }`
 * and WrdVPN injects `<base target="_blank">`. Center the login box cleanly on phones.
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
