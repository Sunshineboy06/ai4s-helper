package cn.edu.hfut.ai4s.ui

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import cn.edu.hfut.ai4s.data.AppConstants
import cn.edu.hfut.ai4s.data.ChatMessage
import cn.edu.hfut.ai4s.data.SecureStore
import cn.edu.hfut.ai4s.data.SessionState
import cn.edu.hfut.ai4s.network.Ai4sClient
import cn.edu.hfut.ai4s.network.AppUpdateInfo
import cn.edu.hfut.ai4s.network.ModelsTestResult
import cn.edu.hfut.ai4s.network.UpdateChecker
import cn.edu.hfut.ai4s.proxy.ProxyForegroundService
import cn.edu.hfut.ai4s.proxy.ProxyRuntime
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import okhttp3.Call
import java.util.UUID

data class MainUiState(
    val selectedTab: Int = 0, // 0=对话, 1=本地代理, 2=连接与设置
    val webViewMode: String? = null, // null / "login" / "platform"
    val upstreamUrl: String = AppConstants.DEFAULT_UPSTREAM,
    val preferredPort: Int = AppConstants.DEFAULT_PORT,
    val hasApiKey: Boolean = false,
    val apiKeyPreview: String = "",
    val models: List<String> = AppConstants.FALLBACK_MODELS,
    val selectedModel: String = AppConstants.DEFAULT_MODEL,
    val hasCasCredentials: Boolean = false,
    val casUsernamePreview: String = "",
    val savedCasUserRaw: String = "",
    val savedCasPassRaw: String = "",
    val messages: List<ChatMessage> = emptyList(),
    val isGenerating: Boolean = false,
    val chatError: String? = null,
    val isTestingKey: Boolean = false,
    val keyTestResult: ModelsTestResult? = null,
    val isCheckingUpdate: Boolean = false,
    val updateInfo: AppUpdateInfo? = null,
    val updateCheckError: String? = null,
    val updateBannerDismissed: Boolean = false,
    val snackbarMessage: String? = null
)

class MainViewModel(application: Application) : AndroidViewModel(application) {
    private val store = SecureStore(application)
    private val _ui = MutableStateFlow(MainUiState())
    val ui: StateFlow<MainUiState> = _ui.asStateFlow()
    val runtime = ProxyRuntime.state

    private var activeChatCall: Call? = null

    init {
        reloadFromStore()
        ProxyRuntime.upstreamUrl = store.upstreamUrl
        ProxyRuntime.fallbackApiKey = store.apiKey
        ProxyRuntime.cookieHeader = store.webVpnCookieHeader
        ProxyRuntime.onCookieRefreshed = { refreshed ->
            store.webVpnCookieHeader = refreshed
        }

        // Auto-verify saved WebVPN session on boot
        if (store.webVpnCookieHeader.isNotBlank()) {
            viewModelScope.launch {
                val res = Ai4sClient.probeSession(store.upstreamUrl, store.webVpnCookieHeader)
                if (res.alive) {
                    res.refreshedCookieHeader?.let {
                        store.webVpnCookieHeader = it
                        ProxyRuntime.cookieHeader = it
                    }
                    ProxyRuntime.updateSession(SessionState.CONNECTED, verifiedNow = true)
                } else {
                    ProxyRuntime.updateSession(SessionState.EXPIRED)
                }
            }
        }

        // Silent update check on startup
        viewModelScope.launch {
            delay(1500)
            checkForUpdates(silent = true)
        }

        // Background keepalive every 3 minutes while app is alive (ignore transient offline glitches)
        viewModelScope.launch {
            while (isActive) {
                delay(3 * 60 * 1000L)
                if (ProxyRuntime.state.value.sessionState == SessionState.CONNECTED &&
                    ProxyRuntime.cookieHeader.isNotBlank()
                ) {
                    val probe = Ai4sClient.probeSession(store.upstreamUrl, ProxyRuntime.cookieHeader)
                    if (probe.alive) {
                        probe.refreshedCookieHeader?.let {
                            store.webVpnCookieHeader = it
                            ProxyRuntime.cookieHeader = it
                        }
                        ProxyRuntime.updateSession(SessionState.CONNECTED, verifiedNow = true)
                    } else if (probe.error == null) {
                        delay(1500)
                        val recheck = Ai4sClient.probeSession(store.upstreamUrl, ProxyRuntime.cookieHeader)
                        if (!recheck.alive && recheck.error == null) {
                            ProxyRuntime.updateSession(SessionState.EXPIRED)
                        }
                    }
                }
            }
        }
    }

    private fun reloadFromStore() {
        val key = store.apiKey
        val casU = store.casUsername
        val casP = store.casPassword
        _ui.update {
            it.copy(
                upstreamUrl = store.upstreamUrl,
                preferredPort = store.preferredPort,
                hasApiKey = key.isNotEmpty(),
                apiKeyPreview = if (key.isNotEmpty()) store.maskSecret(key) else "",
                models = Ai4sClient.mergeAllPlatformModels(store.models),
                selectedModel = store.selectedModel,
                hasCasCredentials = casU.isNotEmpty() && casP.isNotEmpty(),
                casUsernamePreview = if (casU.isNotEmpty()) store.maskUsername(casU) else "",
                savedCasUserRaw = casU,
                savedCasPassRaw = casP,
                messages = it.messages.ifEmpty { store.loadChatHistory() }
            )
        }
    }

    fun selectTab(index: Int) {
        _ui.update { it.copy(selectedTab = index) }
    }

    fun openLoginWebView() {
        ProxyRuntime.updateSession(SessionState.LOGGING_IN)
        _ui.update { it.copy(webViewMode = "login") }
    }

    fun openPlatformWebView() {
        _ui.update { it.copy(webViewMode = "platform") }
    }

    fun closeWebView() {
        if (ProxyRuntime.state.value.sessionState == SessionState.LOGGING_IN) {
            val fallback = if (store.webVpnCookieHeader.isNotBlank()) {
                SessionState.EXPIRED
            } else {
                SessionState.DISCONNECTED
            }
            ProxyRuntime.updateSession(fallback)
        }
        _ui.update { it.copy(webViewMode = null) }
    }

    fun onWebVpnLoginSuccess(cookieHeader: String) {
        store.webVpnCookieHeader = cookieHeader
        ProxyRuntime.cookieHeader = cookieHeader
        ProxyRuntime.updateSession(SessionState.CONNECTED, verifiedNow = true)
        _ui.update {
            it.copy(
                webViewMode = null,
                snackbarMessage = "合工大 WebVPN 登录成功！"
            )
        }
    }

    fun checkSessionNow() {
        viewModelScope.launch {
            val cookie = ProxyRuntime.cookieHeader.ifBlank { store.webVpnCookieHeader }
            if (cookie.isBlank()) {
                showToast("尚未登录合工大 WebVPN")
                return@launch
            }
            val res = Ai4sClient.probeSession(store.upstreamUrl, cookie)
            if (res.alive) {
                res.refreshedCookieHeader?.let {
                    store.webVpnCookieHeader = it
                    ProxyRuntime.cookieHeader = it
                }
                ProxyRuntime.updateSession(SessionState.CONNECTED, verifiedNow = true)
                showToast("WebVPN 会话在线且活跃")
            } else {
                ProxyRuntime.updateSession(SessionState.EXPIRED)
                showToast(res.error ?: "会话已过期，请重新登录")
            }
        }
    }

    fun saveCasCredentials(user: String, pass: String) {
        if (user.isBlank() || pass.isEmpty()) {
            showToast("请填写完整学号与密码")
            return
        }
        store.casUsername = user
        store.casPassword = pass
        reloadFromStore()
        showToast("已通过 Android Keystore 加密保存，下次登录自动预填")
    }

    fun clearCasCredentials() {
        store.clearCasCredentials()
        reloadFromStore()
        showToast("已清除保存的学号与密码")
    }

    fun verifyAndSaveApiKey(rawKey: String) {
        val key = rawKey.trim()
        if (key.isEmpty()) {
            showToast("请粘贴你的 sk- 密钥")
            return
        }
        viewModelScope.launch {
            _ui.update { it.copy(isTestingKey = true, keyTestResult = null) }
            val cookie = ProxyRuntime.cookieHeader.ifBlank { store.webVpnCookieHeader }
            val result = Ai4sClient.testApiKey(store.upstreamUrl, cookie, key)
            if (result.expired) {
                ProxyRuntime.updateSession(SessionState.EXPIRED)
            }
            if (result.ok) {
                store.apiKey = key
                ProxyRuntime.fallbackApiKey = key
                if (result.models.isNotEmpty()) {
                    store.models = result.models
                    if (store.selectedModel !in result.models) {
                        store.selectedModel = result.models.firstOrNull {
                            it.equals(AppConstants.DEFAULT_MODEL, ignoreCase = true)
                        } ?: result.models.first()
                    }
                }
                reloadFromStore()
            }
            _ui.update { it.copy(isTestingKey = false, keyTestResult = result) }
        }
    }

    fun retestSavedApiKey() {
        val key = store.apiKey
        if (key.isBlank()) {
            showToast("请先填入你的 sk- 密钥")
            return
        }
        verifyAndSaveApiKey(key)
    }

    fun clearApiKey() {
        store.clearApiKey()
        ProxyRuntime.fallbackApiKey = ""
        reloadFromStore()
        _ui.update { it.copy(keyTestResult = null) }
        showToast("已清除保存的密钥")
    }

    fun logoutWebVpn() {
        store.clearSession()
        ProxyRuntime.cookieHeader = ""
        ProxyRuntime.updateSession(SessionState.DISCONNECTED)
        showToast("已退出当前 WebVPN 会话")
    }

    fun selectModel(model: String) {
        store.selectedModel = model
        _ui.update { it.copy(selectedModel = model) }
    }

    fun updateProxyPort(portStr: String) {
        val p = portStr.trim().toIntOrNull()
        if (p == null || p !in 1024..65535) {
            showToast("端口请填写 1024–65535 之间的数字")
            return
        }
        store.preferredPort = p
        _ui.update { it.copy(preferredPort = p) }
        if (ProxyRuntime.state.value.proxyRunning) {
            ProxyForegroundService.start(getApplication(), p)
        }
        showToast("端口已更新为 $p")
    }

    fun toggleLocalProxy(enable: Boolean) {
        val app = getApplication<Application>()
        if (enable) {
            ProxyForegroundService.start(app, store.preferredPort)
        } else {
            ProxyForegroundService.stop(app)
        }
    }

    fun sendChatMessage(prompt: String) {
        val text = prompt.trim()
        if (text.isEmpty() || _ui.value.isGenerating) return

        val cookie = ProxyRuntime.cookieHeader.ifBlank { store.webVpnCookieHeader }
        val apiKey = store.apiKey
        if (cookie.isBlank() || ProxyRuntime.state.value.sessionState != SessionState.CONNECTED) {
            _ui.update { it.copy(chatError = "请先前往「连接与设置」完成第 1 步合工大 WebVPN 登录。") }
            return
        }
        if (apiKey.isBlank()) {
            _ui.update { it.copy(chatError = "请先前往「连接与设置」填入你的学校 AI4S sk- 密钥。") }
            return
        }

        val userMsg = ChatMessage(
            id = UUID.randomUUID().toString(),
            role = "user",
            content = text
        )
        val assistantId = UUID.randomUUID().toString()
        val assistantMsg = ChatMessage(
            id = assistantId,
            role = "assistant",
            content = "",
            reasoning = "",
            isStreaming = true
        )

        val historyBeforeAssistant = _ui.value.messages + userMsg
        _ui.update {
            it.copy(
                messages = historyBeforeAssistant + assistantMsg,
                isGenerating = true,
                chatError = null
            )
        }
        store.saveChatHistory(historyBeforeAssistant)

        val call = Ai4sClient.createStreamChatCall(
            upstreamUrl = store.upstreamUrl,
            cookieHeader = cookie,
            apiKey = apiKey,
            model = _ui.value.selectedModel,
            history = historyBeforeAssistant
        )
        activeChatCall = call

        viewModelScope.launch {
            Ai4sClient.executeStreamChat(
                call = call,
                onRefreshedCookie = { setCookies ->
                    val merged = Ai4sClient.mergeSetCookieHeaders(cookie, setCookies)
                    store.webVpnCookieHeader = merged
                    ProxyRuntime.cookieHeader = merged
                },
                onReasoningDelta = { delta ->
                    _ui.update { state ->
                        state.copy(
                            messages = state.messages.map { m ->
                                if (m.id == assistantId) m.copy(reasoning = m.reasoning + delta) else m
                            }
                        )
                    }
                },
                onContentDelta = { delta ->
                    _ui.update { state ->
                        state.copy(
                            messages = state.messages.map { m ->
                                if (m.id == assistantId) m.copy(content = m.content + delta) else m
                            }
                        )
                    }
                },
                onSessionExpired = {
                    ProxyRuntime.updateSession(SessionState.EXPIRED)
                    _ui.update { state ->
                        state.copy(
                            chatError = "合工大 WebVPN 会话已过期，请点击下方重新登录。",
                            messages = state.messages.filterNot { it.id == assistantId && it.content.isBlank() }
                        )
                    }
                },
                onError = { errMsg ->
                    _ui.update { state ->
                        state.copy(
                            chatError = errMsg,
                            messages = state.messages.filterNot { it.id == assistantId && it.content.isBlank() }
                        )
                    }
                }
            )

            activeChatCall = null
            _ui.update { state ->
                val finalized = state.messages.map { m ->
                    if (m.id == assistantId) m.copy(isStreaming = false) else m
                }
                store.saveChatHistory(finalized)
                state.copy(messages = finalized, isGenerating = false)
            }
        }
    }

    fun stopGenerating() {
        activeChatCall?.cancel()
        activeChatCall = null
        _ui.update { state ->
            val finalized = state.messages.map { it.copy(isStreaming = false) }
            store.saveChatHistory(finalized)
            state.copy(messages = finalized, isGenerating = false)
        }
    }

    fun newChat() {
        stopGenerating()
        _ui.update { it.copy(messages = emptyList(), chatError = null) }
        store.saveChatHistory(emptyList())
    }

    fun clearProxyLogs() {
        ProxyRuntime.clearLogs()
    }

    fun checkForUpdates(silent: Boolean = false) {
        if (_ui.value.isCheckingUpdate) return
        viewModelScope.launch {
            _ui.update { it.copy(isCheckingUpdate = true, updateCheckError = if (silent) it.updateCheckError else null) }
            val result = UpdateChecker.checkForUpdates()
            result.onSuccess { info ->
                _ui.update {
                    it.copy(
                        isCheckingUpdate = false,
                        updateInfo = info,
                        updateCheckError = null,
                        updateBannerDismissed = if (!silent && info.hasUpdate) false else it.updateBannerDismissed
                    )
                }
                if (!silent) {
                    if (info.hasUpdate) {
                        showToast("发现新版本 v${info.latestVersion}")
                    } else {
                        showToast("当前已是最新版本 v${info.currentVersion}")
                    }
                }
            }.onFailure { err ->
                _ui.update {
                    it.copy(
                        isCheckingUpdate = false,
                        updateCheckError = if (silent) null else (err.message ?: "检查更新失败")
                    )
                }
                if (!silent) {
                    showToast(err.message ?: "检查更新失败，请稍后重试")
                }
            }
        }
    }

    fun dismissUpdateBanner() {
        _ui.update { it.copy(updateBannerDismissed = true) }
    }

    fun showToast(msg: String) {
        _ui.update { it.copy(snackbarMessage = msg) }
    }

    fun consumeSnackbar() {
        _ui.update { it.copy(snackbarMessage = null) }
    }
}
