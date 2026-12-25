package cn.edu.hfut.ai4s.ui

import android.annotation.SuppressLint
import android.webkit.CookieManager
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.unit.dp
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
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
    val isLoginMode = mode == "login"
    val targetUrl = remember(mode, upstreamUrl) {
        if (isLoginMode) "${upstreamUrl.trimEnd('/')}/"
        else "${upstreamUrl.trimEnd('/')}/#/research/models"
    }

    var isLoading by remember { mutableStateOf(true) }
    var statusTip by remember {
        mutableStateOf(
            if (isLoginMode) "请完成合工大统一身份认证，成功后将自动返回"
            else "查看额度与复制你的 sk- 密钥"
        )
    }
    var webViewRef by remember { mutableStateOf<WebView?>(null) }

    // Poll CookieManager in login mode to capture HttpOnly wengine_vpn_ticketwebvpn_hfut_edu_cn
    LaunchedEffect(isLoginMode, upstreamUrl) {
        if (!isLoginMode) return@LaunchedEffect
        var lastProbedCookie = ""
        while (true) {
            delay(900)
            val cookieManager = CookieManager.getInstance()
            cookieManager.flush()
            val rawCookie = cookieManager.getCookie(AppConstants.WEBVPN_ORIGIN).orEmpty()
            if (rawCookie.contains(AppConstants.TICKET_COOKIE_NAME)) {
                val merged = Ai4sClient.mergeSetCookieHeaders(rawCookie, emptyList())
                val currentUrl = webViewRef?.url.orEmpty()
                val onWebVpn = currentUrl.contains("webvpn.hfut.edu.cn") && !currentUrl.contains("/login")
                if (merged != lastProbedCookie || onWebVpn) {
                    lastProbedCookie = merged
                    val probe = Ai4sClient.probeSession(upstreamUrl, merged)
                    if (probe.alive) {
                        val finalCookie = probe.refreshedCookieHeader ?: merged
                        onLoginSuccess(finalCookie)
                        break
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
                            fontWeight = FontWeight.Bold
                        )
                        Text(text = statusTip, fontSize = 11.5.sp)
                    }
                },
                navigationIcon = {
                    IconButton(onClick = onClose) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "返回")
                    }
                }
            )
        }
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
        ) {
            if (isLoading) {
                LinearProgressIndicator(modifier = Modifier.fillMaxWidth().height(3.dp))
            }
            AndroidView(
                modifier = Modifier
                    .fillMaxSize()
                    .weight(1f),
                factory = { ctx ->
                    WebView(ctx).apply {
                        webViewRef = this
                        configureWebView(this)
                        webViewClient = object : WebViewClient() {
                            override fun shouldOverrideUrlLoading(
                                view: WebView?,
                                request: WebResourceRequest?
                            ): Boolean = false

                            override fun onPageFinished(view: WebView?, url: String?) {
                                super.onPageFinished(view, url)
                                isLoading = false
                                val u = url.orEmpty().lowercase()
                                if (isLoginMode &&
                                    savedUsername.isNotBlank() &&
                                    savedPassword.isNotBlank() &&
                                    u.contains("hfut.edu.cn") &&
                                    (u.contains("cas.") || u.contains("login"))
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
    }
}

@SuppressLint("SetJavaScriptEnabled")
private fun configureWebView(webView: WebView) {
    CookieManager.getInstance().setAcceptCookie(true)
    CookieManager.getInstance().setAcceptThirdPartyCookies(webView, true)
    webView.settings.apply {
        javaScriptEnabled = true
        domStorageEnabled = true
        databaseEnabled = true
        useWideViewPort = true
        loadWithOverviewMode = true
        mixedContentMode = WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE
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
