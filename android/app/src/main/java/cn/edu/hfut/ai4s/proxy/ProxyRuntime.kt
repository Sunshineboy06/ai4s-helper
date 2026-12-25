package cn.edu.hfut.ai4s.proxy

import cn.edu.hfut.ai4s.data.AppConstants
import cn.edu.hfut.ai4s.data.ProxyLogEntry
import cn.edu.hfut.ai4s.data.SessionState
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.atomic.AtomicLong

data class RuntimeUiState(
    val sessionState: SessionState = SessionState.DISCONNECTED,
    val proxyRunning: Boolean = false,
    val activePort: Int = AppConstants.DEFAULT_PORT,
    val proxyError: String? = null,
    val lastVerifiedAt: String? = null,
    val totalRequests: Long = 0,
    val logs: List<ProxyLogEntry> = emptyList()
)

object ProxyRuntime {
    private val _state = MutableStateFlow(RuntimeUiState())
    val state: StateFlow<RuntimeUiState> = _state.asStateFlow()

    @Volatile
    var cookieHeader: String = ""

    @Volatile
    var upstreamUrl: String = AppConstants.DEFAULT_UPSTREAM

    @Volatile
    var fallbackApiKey: String = ""

    @Volatile
    var onCookieRefreshed: ((String) -> Unit)? = null

    private val logIdSeq = AtomicLong(1)
    private val timeFmt = SimpleDateFormat("HH:mm:ss", Locale.CHINA)

    fun nowHms(): String = timeFmt.format(Date())

    fun updateSession(newState: SessionState, verifiedNow: Boolean = false) {
        val prev = _state.value
        _state.value = prev.copy(
            sessionState = newState,
            lastVerifiedAt = if (verifiedNow) nowHms() else prev.lastVerifiedAt
        )
    }

    fun updateProxyStatus(running: Boolean, port: Int, error: String? = null) {
        _state.value = _state.value.copy(
            proxyRunning = running,
            activePort = port,
            proxyError = error
        )
    }

    fun pushLog(method: String, path: String, status: Int, durationMs: Long, note: String) {
        val prev = _state.value
        val entry = ProxyLogEntry(
            id = logIdSeq.getAndIncrement(),
            time = nowHms(),
            method = method,
            path = path,
            status = status,
            durationMs = durationMs,
            note = note
        )
        _state.value = prev.copy(
            totalRequests = prev.totalRequests + 1,
            logs = (listOf(entry) + prev.logs).take(50)
        )
    }

    fun clearLogs() {
        _state.value = _state.value.copy(logs = emptyList())
    }
}
