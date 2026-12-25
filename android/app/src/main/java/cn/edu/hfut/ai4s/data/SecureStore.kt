package cn.edu.hfut.ai4s.data

import android.content.Context
import android.content.SharedPreferences
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey
import org.json.JSONArray
import org.json.JSONObject

object AppConstants {
    const val APP_NAME = "合肥工业大学AI4S使用助手"
    const val DEFAULT_PORT = 8787
    const val PORT_FALLBACK_START = 8787
    const val PORT_FALLBACK_END = 8792
    const val WEBVPN_ORIGIN = "https://webvpn.hfut.edu.cn"
    const val DEFAULT_UPSTREAM =
        "https://webvpn.hfut.edu.cn/http/77726476706e69737468656265737421a1a013d2746126022a5bc7fec802"
    const val TICKET_COOKIE_NAME = "wengine_vpn_ticketwebvpn_hfut_edu_cn"
    const val DEFAULT_MODEL = "DeepSeek-V4.1-Flash"
    const val LEARNING_OS_HFUT_URL = "https://learningos2026.xyz/hfut/"
    const val LEARNING_OS_HOME_URL = "https://learningos2026.xyz/"
    val FALLBACK_MODELS = listOf(
        "DeepSeek-V4.1-Flash",
        "GLM-5.3",
        "GLM-5.3-Flash",
        "Qwen3.8-Flash"
    )
}

enum class SessionState {
    DISCONNECTED,
    LOGGING_IN,
    CONNECTED,
    EXPIRED
}

data class ChatMessage(
    val id: String,
    val role: String, // "user" or "assistant"
    val content: String,
    val reasoning: String = "",
    val isStreaming: Boolean = false
)

data class ProxyLogEntry(
    val id: Long,
    val time: String,
    val method: String,
    val path: String,
    val status: Int,
    val durationMs: Long,
    val note: String
)

class SecureStore(context: Context) {
    private val prefs: SharedPreferences = createEncryptedPrefs(context.applicationContext)

    private fun createEncryptedPrefs(appCtx: Context): SharedPreferences {
        return try {
            val masterKey = MasterKey.Builder(appCtx)
                .setKeyScheme(MasterKey.KeyScheme.AES256_GCM)
                .build()
            EncryptedSharedPreferences.create(
                appCtx,
                "hfut_ai4s_secure_vault",
                masterKey,
                EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
                EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM
            )
        } catch (_: Exception) {
            appCtx.getSharedPreferences("hfut_ai4s_fallback_prefs", Context.MODE_PRIVATE)
        }
    }

    var upstreamUrl: String
        get() = prefs.getString("upstream_url", AppConstants.DEFAULT_UPSTREAM)
            ?.trim()?.trimEnd('/')?.ifEmpty { AppConstants.DEFAULT_UPSTREAM }
            ?: AppConstants.DEFAULT_UPSTREAM
        set(value) = prefs.edit().putString("upstream_url", value.trim().trimEnd('/')).apply()

    var preferredPort: Int
        get() = prefs.getInt("preferred_port", AppConstants.DEFAULT_PORT)
            .takeIf { it in 1024..65535 } ?: AppConstants.DEFAULT_PORT
        set(value) = prefs.edit().putInt("preferred_port", value).apply()

    var apiKey: String
        get() = prefs.getString("api_key", "")?.trim() ?: ""
        set(value) = prefs.edit().putString("api_key", value.trim()).apply()

    var selectedModel: String
        get() = prefs.getString("selected_model", AppConstants.DEFAULT_MODEL)
            ?.ifBlank { AppConstants.DEFAULT_MODEL } ?: AppConstants.DEFAULT_MODEL
        set(value) = prefs.edit().putString("selected_model", value.trim()).apply()

    var casUsername: String
        get() = prefs.getString("cas_username", "")?.trim() ?: ""
        set(value) = prefs.edit().putString("cas_username", value.trim()).apply()

    var casPassword: String
        get() = prefs.getString("cas_password", "") ?: ""
        set(value) = prefs.edit().putString("cas_password", value).apply()

    var webVpnCookieHeader: String
        get() = prefs.getString("webvpn_cookie", "")?.trim() ?: ""
        set(value) = prefs.edit().putString("webvpn_cookie", value.trim()).apply()

    var models: List<String>
        get() {
            val raw = prefs.getString("models_json", null) ?: return AppConstants.FALLBACK_MODELS
            return try {
                val arr = JSONArray(raw)
                val list = mutableListOf<String>()
                for (i in 0 until arr.length()) {
                    val m = arr.optString(i).trim()
                    if (m.isNotEmpty()) list.add(m)
                }
                if (list.isEmpty()) AppConstants.FALLBACK_MODELS else list
            } catch (_: Exception) {
                AppConstants.FALLBACK_MODELS
            }
        }
        set(value) {
            val arr = JSONArray()
            value.forEach { arr.put(it) }
            prefs.edit().putString("models_json", arr.toString()).apply()
        }

    fun saveChatHistory(messages: List<ChatMessage>) {
        val arr = JSONArray()
        messages.takeLast(40).forEach { msg ->
            arr.put(
                JSONObject().apply {
                    put("id", msg.id)
                    put("role", msg.role)
                    put("content", msg.content)
                    put("reasoning", msg.reasoning)
                }
            )
        }
        prefs.edit().putString("chat_history", arr.toString()).apply()
    }

    fun loadChatHistory(): List<ChatMessage> {
        val raw = prefs.getString("chat_history", null) ?: return emptyList()
        return try {
            val arr = JSONArray(raw)
            buildList {
                for (i in 0 until arr.length()) {
                    val obj = arr.optJSONObject(i) ?: continue
                    add(
                        ChatMessage(
                            id = obj.optString("id", "msg_$i"),
                            role = obj.optString("role", "user"),
                            content = obj.optString("content", ""),
                            reasoning = obj.optString("reasoning", ""),
                            isStreaming = false
                        )
                    )
                }
            }
        } catch (_: Exception) {
            emptyList()
        }
    }

    fun clearCasCredentials() {
        prefs.edit().remove("cas_username").remove("cas_password").apply()
    }

    fun clearApiKey() {
        prefs.edit().remove("api_key").apply()
    }

    fun clearSession() {
        prefs.edit().remove("webvpn_cookie").apply()
    }

    fun hasCasCredentials(): Boolean = casUsername.isNotEmpty() && casPassword.isNotEmpty()

    fun maskSecret(secret: String): String {
        if (secret.length <= 10) return "••••"
        return "${secret.take(6)}••••${secret.takeLast(4)}"
    }

    fun maskUsername(user: String): String {
        if (user.length <= 4) return "••••"
        return "${user.take(3)}••••${user.takeLast(2)}"
    }
}
