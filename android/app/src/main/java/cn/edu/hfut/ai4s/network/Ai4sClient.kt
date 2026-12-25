package cn.edu.hfut.ai4s.network

import cn.edu.hfut.ai4s.data.AppConstants
import cn.edu.hfut.ai4s.data.ChatMessage
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.Call
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Protocol
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.json.JSONArray
import org.json.JSONObject
import java.io.BufferedReader
import java.io.InputStreamReader
import java.util.concurrent.TimeUnit

data class ProbeResult(
    val alive: Boolean,
    val statusCode: Int = 0,
    val contentType: String? = null,
    val refreshedCookieHeader: String? = null,
    val error: String? = null
)

data class ModelsTestResult(
    val ok: Boolean,
    val status: Int,
    val latencyMs: Long,
    val models: List<String>,
    val message: String,
    val expired: Boolean = false
)

object Ai4sClient {
    val httpClient: OkHttpClient = OkHttpClient.Builder()
        .protocols(listOf(Protocol.HTTP_1_1))
        .retryOnConnectionFailure(true)
        .followRedirects(false)
        .followSslRedirects(false)
        .connectTimeout(15, TimeUnit.SECONDS)
        .readTimeout(0, TimeUnit.SECONDS) // unlimited for long SSE reasoning streams
        .writeTimeout(30, TimeUnit.SECONDS)
        .build()

    private val shortClient: OkHttpClient = httpClient.newBuilder()
        .readTimeout(15, TimeUnit.SECONDS)
        .build()

    fun mergeSetCookieHeaders(currentCookie: String, setCookies: List<String>): String {
        val map = LinkedHashMap<String, String>()
        currentCookie.split(";").forEach { part ->
            val idx = part.indexOf('=')
            if (idx > 0) {
                val k = part.substring(0, idx).trim()
                val v = part.substring(idx + 1).trim()
                if (k.isNotEmpty() && v.isNotEmpty()) map[k] = v
            }
        }
        setCookies.forEach { raw ->
            val first = raw.substringBefore(';')
            val idx = first.indexOf('=')
            if (idx > 0) {
                val k = first.substring(0, idx).trim()
                val v = first.substring(idx + 1).trim()
                if (k.isNotEmpty() && v.isNotEmpty()) map[k] = v
            }
        }
        if (!map.containsKey("show_vpn")) {
            map["show_vpn"] = "1"
        }
        return map.entries.joinToString("; ") { "${it.key}=${it.value}" }
    }

    fun mergeCookieStrings(vararg rawHeaders: String?): String {
        val map = LinkedHashMap<String, String>()
        rawHeaders.forEach { raw ->
            if (raw.isNullOrBlank()) return@forEach
            raw.split(";").forEach { part ->
                val idx = part.indexOf('=')
                if (idx > 0) {
                    val k = part.substring(0, idx).trim()
                    val v = part.substring(idx + 1).trim()
                    if (k.isNotEmpty() && v.isNotEmpty()) map[k] = v
                }
            }
        }
        if (map.isNotEmpty() && !map.containsKey("show_vpn")) {
            map["show_vpn"] = "1"
        }
        return map.entries.joinToString("; ") { "${it.key}=${it.value}" }
    }

    fun isExpiredResponse(statusCode: Int, contentType: String?): Boolean {
        val lower = contentType?.lowercase().orEmpty()
        return statusCode in listOf(301, 302, 303, 307, 308) ||
            (statusCode < 500 && lower.contains("text/html"))
    }

    fun mergeAllPlatformModels(discovered: List<String>): List<String> {
        val merged = LinkedHashSet<String>()
        merged.addAll(AppConstants.FALLBACK_MODELS)
        discovered.forEach { m ->
            val clean = m.trim()
            if (clean.isNotEmpty()) merged.add(clean)
        }
        return merged.toList()
    }

    suspend fun probeSession(upstreamUrl: String, cookieHeader: String): ProbeResult =
        withContext(Dispatchers.IO) {
            if (cookieHeader.isBlank()) return@withContext ProbeResult(false)
            val url = "${upstreamUrl.trimEnd('/')}/v1/models"
            val req = Request.Builder()
                .url(url)
                .get()
                .header("Cookie", cookieHeader)
                .header("Accept", "application/json")
                .header("Accept-Encoding", "identity")
                .build()
            try {
                shortClient.newCall(req).execute().use { resp ->
                    val ctype = resp.header("Content-Type")
                    val alive = !isExpiredResponse(resp.code, ctype)
                    val merged = if (alive) {
                        val setCookies = resp.headers("Set-Cookie")
                        if (setCookies.isNotEmpty()) mergeSetCookieHeaders(cookieHeader, setCookies) else null
                    } else null
                    ProbeResult(
                        alive = alive,
                        statusCode = resp.code,
                        contentType = ctype,
                        refreshedCookieHeader = merged,
                        error = null
                    )
                }
            } catch (e: Exception) {
                ProbeResult(
                    alive = false,
                    error = "网络连接失败：${e.javaClass.simpleName}: ${e.message ?: "请检查网络"}"
                )
            }
        }

    suspend fun testApiKey(
        upstreamUrl: String,
        cookieHeader: String,
        apiKey: String
    ): ModelsTestResult = withContext(Dispatchers.IO) {
        if (cookieHeader.isBlank()) {
            return@withContext ModelsTestResult(
                ok = false, status = 401, latencyMs = 0, models = emptyList(),
                message = "请先完成第 1 步登录合工大 WebVPN", expired = true
            )
        }
        val url = "${upstreamUrl.trimEnd('/')}/v1/models"
        val started = System.currentTimeMillis()
        val req = Request.Builder()
            .url(url)
            .get()
            .header("Cookie", cookieHeader)
            .header("Authorization", "Bearer ${apiKey.trim()}")
            .header("Accept", "application/json")
            .header("Accept-Encoding", "identity")
            .build()
        try {
            shortClient.newCall(req).execute().use { resp ->
                val latency = System.currentTimeMillis() - started
                val ctype = resp.header("Content-Type")
                if (isExpiredResponse(resp.code, ctype)) {
                    return@withContext ModelsTestResult(
                        ok = false, status = 401, latencyMs = latency, models = emptyList(),
                        message = "WebVPN 会话已过期，请重新登录", expired = true
                    )
                }
                val bodyStr = resp.body?.string().orEmpty()
                if (resp.code == 200) {
                    val models = mutableListOf<String>()
                    try {
                        val data = JSONObject(bodyStr).optJSONArray("data")
                        if (data != null) {
                            for (i in 0 until data.length()) {
                                val id = data.optJSONObject(i)?.optString("id")?.trim().orEmpty()
                                if (id.isNotEmpty()) models.add(id)
                            }
                        }
                    } catch (_: Exception) {
                    }
                    ModelsTestResult(
                        ok = true,
                        status = 200,
                        latencyMs = latency,
                        models = mergeAllPlatformModels(models),
                        message = "验证通过！密钥已加密保存在本机，后续无需重复填写。"
                    )
                } else {
                    val errMsg = try {
                        JSONObject(bodyStr).optJSONObject("error")?.optString("message")
                            ?.takeIf { it.isNotBlank() }
                    } catch (_: Exception) {
                        null
                    } ?: "服务端返回状态码 ${resp.code}"
                    ModelsTestResult(
                        ok = false, status = resp.code, latencyMs = latency,
                        models = emptyList(), message = errMsg
                    )
                }
            }
        } catch (e: Exception) {
            ModelsTestResult(
                ok = false, status = 502, latencyMs = System.currentTimeMillis() - started,
                models = emptyList(), message = "连接失败：${e.message}"
            )
        }
    }

    fun createStreamChatCall(
        upstreamUrl: String,
        cookieHeader: String,
        apiKey: String,
        model: String,
        history: List<ChatMessage>
    ): Call {
        val msgArray = JSONArray()
        history.takeLast(20).forEach { msg ->
            if (msg.content.isNotBlank()) {
                msgArray.put(
                    JSONObject().apply {
                        put("role", msg.role)
                        put("content", msg.content)
                    }
                )
            }
        }
        val payload = JSONObject().apply {
            put("model", model)
            put("stream", true)
            put("messages", msgArray)
        }.toString()

        val req = Request.Builder()
            .url("${upstreamUrl.trimEnd('/')}/v1/chat/completions")
            .post(payload.toRequestBody("application/json; charset=utf-8".toMediaType()))
            .header("Cookie", cookieHeader)
            .header("Authorization", "Bearer ${apiKey.trim()}")
            .header("Accept", "text/event-stream")
            .header("Accept-Encoding", "identity")
            .build()
        return httpClient.newCall(req)
    }

    suspend fun executeStreamChat(
        call: Call,
        onRefreshedCookie: (List<String>) -> Unit,
        onReasoningDelta: (String) -> Unit,
        onContentDelta: (String) -> Unit,
        onSessionExpired: () -> Unit,
        onError: (String) -> Unit
    ) = withContext(Dispatchers.IO) {
        try {
            call.execute().use { resp ->
                val ctype = resp.header("Content-Type")
                if (isExpiredResponse(resp.code, ctype)) {
                    onSessionExpired()
                    return@withContext
                }
                val setCookies = resp.headers("Set-Cookie")
                if (setCookies.isNotEmpty()) {
                    onRefreshedCookie(setCookies)
                }
                if (!resp.isSuccessful) {
                    val errText = resp.body?.string().orEmpty()
                    val msg = try {
                        JSONObject(errText).optJSONObject("error")?.optString("message")
                            ?.takeIf { it.isNotBlank() }
                    } catch (_: Exception) {
                        null
                    } ?: "模型返回错误（HTTP ${resp.code}）"
                    onError(msg)
                    return@withContext
                }

                val body = resp.body ?: run {
                    onError("上游响应为空")
                    return@withContext
                }

                // Handle both SSE stream and unexpected non-streaming JSON gracefully
                if (ctype?.lowercase()?.contains("application/json") == true) {
                    val raw = body.string()
                    val choice = JSONObject(raw).optJSONArray("choices")?.optJSONObject(0)
                    val msgObj = choice?.optJSONObject("message")
                    val reasoning = optNonNullString(msgObj, "reasoning_content")
                    val content = optNonNullString(msgObj, "content")
                    if (reasoning.isNotEmpty()) onReasoningDelta(reasoning)
                    if (content.isNotEmpty()) onContentDelta(content)
                    return@withContext
                }

                BufferedReader(InputStreamReader(body.byteStream(), Charsets.UTF_8)).use { reader ->
                    while (true) {
                        val line = reader.readLine() ?: break
                        if (!line.startsWith("data:")) continue
                        val data = line.removePrefix("data:").trim()
                        if (data.isEmpty() || data == "[DONE]") continue
                        try {
                            val json = JSONObject(data)
                            val delta = json.optJSONArray("choices")
                                ?.optJSONObject(0)
                                ?.optJSONObject("delta") ?: continue
                            val reasoning = optNonNullString(delta, "reasoning_content")
                            if (reasoning.isNotEmpty()) onReasoningDelta(reasoning)
                            val content = optNonNullString(delta, "content")
                            if (content.isNotEmpty()) onContentDelta(content)
                        } catch (_: Exception) {
                        }
                    }
                }
            }
        } catch (e: Exception) {
            if (!call.isCanceled()) {
                onError("网络传输中断：${e.message}")
            }
        }
    }

    /**
     * Android org.json.JSONObject.optString() returns literal "null" when a key's JSON value is null.
     * DeepSeek streaming chunks routinely send {"content": null, "reasoning_content": "..."}.
     */
    private fun optNonNullString(obj: JSONObject?, key: String): String {
        if (obj == null || !obj.has(key) || obj.isNull(key)) return ""
        return obj.optString(key, "")
    }
}
