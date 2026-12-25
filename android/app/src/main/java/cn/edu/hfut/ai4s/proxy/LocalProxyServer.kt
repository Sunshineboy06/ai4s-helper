package cn.edu.hfut.ai4s.proxy

import cn.edu.hfut.ai4s.data.AppConstants
import cn.edu.hfut.ai4s.data.SessionState
import cn.edu.hfut.ai4s.network.Ai4sClient
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import okhttp3.MediaType.Companion.toMediaTypeOrNull
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.json.JSONObject
import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.BufferedReader
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.io.InputStreamReader
import java.io.OutputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket

/**
 * Lightweight zero-buffer streaming HTTP reverse proxy bound strictly to 127.0.0.1.
 * Supports OpenAI Chat, OpenAI Responses, Anthropic Messages, CORS preflight, and auto port fallback.
 */
class LocalProxyServer {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var serverSocket: ServerSocket? = null
    private var acceptJob: Job? = null

    fun start(preferredPort: Int): Result<Int> {
        stop()
        val candidates = buildList {
            add(preferredPort)
            for (p in AppConstants.PORT_FALLBACK_START..AppConstants.PORT_FALLBACK_END) {
                if (p != preferredPort) add(p)
            }
        }

        var boundSocket: ServerSocket? = null
        var boundPort = preferredPort
        var lastErr = ""

        for (port in candidates) {
            try {
                val ss = ServerSocket(port, 50, InetAddress.getByName("127.0.0.1"))
                boundSocket = ss
                boundPort = port
                break
            } catch (e: Exception) {
                lastErr = e.message ?: "端口被占用"
            }
        }

        val ss = boundSocket ?: run {
            val err = "端口 $preferredPort 及备用范围均不可用：$lastErr"
            ProxyRuntime.updateProxyStatus(false, preferredPort, err)
            return Result.failure(IllegalStateException(err))
        }

        serverSocket = ss
        ProxyRuntime.updateProxyStatus(true, boundPort, null)

        acceptJob = scope.launch {
            while (isActive && !ss.isClosed) {
                try {
                    val client = ss.accept()
                    launch { handleClient(client) }
                } catch (_: Exception) {
                    if (ss.isClosed) break
                }
            }
        }
        return Result.success(boundPort)
    }

    fun stop() {
        acceptJob?.cancel()
        acceptJob = null
        try {
            serverSocket?.close()
        } catch (_: Exception) {
        }
        serverSocket = null
        val curPort = ProxyRuntime.state.value.activePort
        ProxyRuntime.updateProxyStatus(false, curPort, null)
    }

    private fun handleClient(socket: Socket) {
        socket.use { sock ->
            sock.soTimeout = 30_000
            val input = BufferedInputStream(sock.getInputStream())
            val output = BufferedOutputStream(sock.getOutputStream())

            val requestLine = readAsciiLine(input) ?: return
            val parts = requestLine.split(" ")
            if (parts.size < 2) return
            val method = parts[0].uppercase()
            val rawTarget = parts[1]

            val headers = LinkedHashMap<String, String>()
            while (true) {
                val line = readAsciiLine(input) ?: break
                if (line.isEmpty()) break
                val colon = line.indexOf(':')
                if (colon > 0) {
                    headers[line.substring(0, colon).trim().lowercase()] =
                        line.substring(colon + 1).trim()
                }
            }

            // Handle CORS preflight immediately
            if (method == "OPTIONS") {
                writeJsonResponse(output, 200, "OK", "{}")
                return
            }

            val pathOnly = rawTarget.substringBefore('?')
            if (method == "GET" && pathOnly == "/health") {
                val st = ProxyRuntime.state.value
                val json = JSONObject().apply {
                    put("app", "hfut-ai4s-helper-android")
                    put("status", "ok")
                    put("port", st.activePort)
                    put("base_url", "http://127.0.0.1:${st.activePort}/v1")
                    put("session_state", st.sessionState.name.lowercase())
                }.toString()
                writeJsonResponse(output, 200, "OK", json)
                return
            }

            // Read request body (supports Content-Length and chunked transfer)
            val bodyBytes = readRequestBody(input, headers)
            val started = System.currentTimeMillis()

            val cookie = ProxyRuntime.cookieHeader
            if (cookie.isBlank()) {
                val ms = System.currentTimeMillis() - started
                ProxyRuntime.pushLog(method, pathOnly, 401, ms, "未登录 WebVPN")
                writeErrorJson(output, 401, "Unauthorized", "webvpn_not_logged_in", "请先在合肥工业大学AI4S使用助手中登录 WebVPN。")
                return
            }

            val normalizedTarget = normalizeUpstreamPath(rawTarget)
            val upstreamUrl = "${ProxyRuntime.upstreamUrl.trimEnd('/')}$normalizedTarget"

            val reqBuilder = Request.Builder().url(upstreamUrl)
            val forwardAllowed = setOf(
                "authorization", "x-api-key", "anthropic-version", "anthropic-beta",
                "content-type", "accept", "openai-organization", "openai-project", "openai-beta"
            )
            var hasAuth = false
            headers.forEach { (k, v) ->
                if (k in forwardAllowed) {
                    if (k == "authorization" || k == "x-api-key") hasAuth = true
                    reqBuilder.header(k, v)
                }
            }
            if (!hasAuth && ProxyRuntime.fallbackApiKey.isNotBlank()) {
                reqBuilder.header("Authorization", "Bearer ${ProxyRuntime.fallbackApiKey}")
            }
            reqBuilder.header("Cookie", cookie)
            reqBuilder.header("Accept-Encoding", "identity")

            if (method == "GET" || method == "HEAD") {
                reqBuilder.method(method, null)
            } else {
                val mediaType = (headers["content-type"] ?: "application/json").toMediaTypeOrNull()
                reqBuilder.method(method, bodyBytes.toRequestBody(mediaType))
            }

            try {
                Ai4sClient.httpClient.newCall(reqBuilder.build()).execute().use { resp ->
                    val status = resp.code
                    val ctype = resp.header("Content-Type") ?: "application/json"
                    val setCookies = resp.headers("Set-Cookie")
                    if (setCookies.isNotEmpty()) {
                        val merged = Ai4sClient.mergeSetCookieHeaders(cookie, setCookies)
                        ProxyRuntime.cookieHeader = merged
                        ProxyRuntime.onCookieRefreshed?.invoke(merged)
                    }

                    if (Ai4sClient.isExpiredResponse(status, ctype)) {
                        ProxyRuntime.updateSession(SessionState.EXPIRED)
                        val ms = System.currentTimeMillis() - started
                        ProxyRuntime.pushLog(method, pathOnly, 401, ms, "WebVPN 会话已过期")
                        writeErrorJson(output, 401, "Unauthorized", "webvpn_session_expired", "合工大 WebVPN 会话已过期，请重新登录。")
                        return
                    }

                    if (status >= 500 && ctype.lowercase().contains("text/html")) {
                        val ms = System.currentTimeMillis() - started
                        ProxyRuntime.pushLog(method, pathOnly, status, ms, "上游网关繁忙")
                        writeErrorJson(output, status, "Bad Gateway", "upstream_gateway_busy", "学校 WebVPN 或模型网关临时繁忙（HTTP $status），请稍后重试。")
                        return
                    }

                    ProxyRuntime.updateSession(SessionState.CONNECTED, verifiedNow = true)
                    val isSse = ctype.lowercase().contains("text/event-stream")
                    val ms = System.currentTimeMillis() - started
                    ProxyRuntime.pushLog(
                        method,
                        pathOnly,
                        status,
                        ms,
                        if (isSse) "流式透传" else if (status in 200..299) "正常" else "上游错误"
                    )

                    // Stream response chunk-by-chunk with zero buffering
                    val statusLine = "HTTP/1.1 $status ${resp.message.ifBlank { "OK" }}\r\n"
                    val sb = StringBuilder(statusLine)
                    sb.append("Content-Type: ").append(ctype).append("\r\n")
                    sb.append("Transfer-Encoding: chunked\r\n")
                    sb.append("Connection: close\r\n")
                    sb.append("Access-Control-Allow-Origin: *\r\n")
                    sb.append("Access-Control-Allow-Headers: *\r\n")
                    sb.append("Access-Control-Allow-Methods: GET, POST, PUT, DELETE, OPTIONS\r\n")
                    if (isSse) {
                        sb.append("Cache-Control: no-cache\r\n")
                        sb.append("X-Accel-Buffering: no\r\n")
                    }
                    sb.append("\r\n")
                    output.write(sb.toString().toByteArray(Charsets.US_ASCII))
                    output.flush()

                    val bodyStream = resp.body?.byteStream()
                    if (bodyStream != null) {
                        if (isSse) {
                            streamSanitizedSse(bodyStream, output)
                        } else {
                            val buf = ByteArray(4096)
                            while (true) {
                                val n = bodyStream.read(buf)
                                if (n <= 0) break
                                writeChunk(output, buf, n)
                            }
                        }
                    }
                    output.write("0\r\n\r\n".toByteArray(Charsets.US_ASCII))
                    output.flush()
                }
            } catch (e: Exception) {
                val ms = System.currentTimeMillis() - started
                ProxyRuntime.pushLog(method, pathOnly, 502, ms, "连接 WebVPN 失败")
                writeErrorJson(output, 502, "Bad Gateway", "upstream_error", "连接学校 WebVPN 失败：${e.message}")
            }
        }
    }

    private fun writeChunk(output: OutputStream, bytes: ByteArray, length: Int = bytes.size) {
        if (length <= 0) return
        val hexLen = "${Integer.toHexString(length)}\r\n".toByteArray(Charsets.US_ASCII)
        output.write(hexLen)
        output.write(bytes, 0, length)
        output.write("\r\n".toByteArray(Charsets.US_ASCII))
        output.flush()
    }

    /**
     * Shields strict SSE clients from WrdVPN truncating the final SSE JSON frame or dropping [DONE].
     */
    private fun streamSanitizedSse(bodyStream: InputStream, output: OutputStream) {
        var isAnthropic = false
        var sawOpenAiChunk = false
        var sawToolCalls = false
        var hintedFinishReason: String? = null
        var sawFinishReason = false
        var sawDoneMarker = false
        var sawAnthropicToolUse = false
        var sawAnthropicMessageDelta = false
        var openAnthropicBlockIndex: Int? = null
        var sawAnthropicStop = false
        var lastId = "chatcmpl-hfut-ai4s"
        var lastModel = AppConstants.DEFAULT_MODEL
        var lastCreated = System.currentTimeMillis() / 1000L

        var pendingEvent: String? = null
        val dataLines = mutableListOf<String>()

        fun flushEvent() {
            if (dataLines.isEmpty()) {
                pendingEvent = null
                return
            }
            val payload = dataLines.joinToString("\n").trim()
            dataLines.clear()
            val ev = pendingEvent
            pendingEvent = null

            if (payload == "[DONE]") {
                sawDoneMarker = true
                writeChunk(output, "data: [DONE]\n\n".toByteArray(Charsets.UTF_8))
                return
            }

            val parsed = try {
                JSONObject(payload)
            } catch (_: Exception) {
                // Capture finish_reason hint before dropping WrdVPN-truncated trailing JSON frame
                when {
                    payload.contains("\"finish_reason\":\"tool_calls\"") ||
                        payload.contains("\"finish_reason\": \"tool_calls\"") -> hintedFinishReason = "tool_calls"
                    payload.contains("\"finish_reason\":\"length\"") ||
                        payload.contains("\"finish_reason\": \"length\"") -> hintedFinishReason = "length"
                    payload.contains("\"stop_reason\":\"tool_use\"") ||
                        payload.contains("\"stop_reason\": \"tool_use\"") -> sawAnthropicToolUse = true
                }
                return
            }

            if (parsed.optString("object") == "chat.completion.chunk" || parsed.has("choices")) {
                sawOpenAiChunk = true
                parsed.optString("id").takeIf { it.isNotBlank() }?.let { lastId = it }
                parsed.optString("model").takeIf { it.isNotBlank() }?.let { lastModel = it }
                if (parsed.has("created")) lastCreated = parsed.optLong("created", lastCreated)
                val choices = parsed.optJSONArray("choices")
                if (choices != null) {
                    for (i in 0 until choices.length()) {
                        val choiceObj = choices.optJSONObject(i) ?: continue
                        val deltaObj = choiceObj.optJSONObject("delta")
                        if (deltaObj != null) {
                            val tc = deltaObj.optJSONArray("tool_calls")
                            if (tc != null && tc.length() > 0) sawToolCalls = true
                            val fc = deltaObj.opt("function_call")
                            if (fc != null && fc != JSONObject.NULL) sawToolCalls = true
                        }
                        val fr = choiceObj.opt("finish_reason")
                        if (fr != null && fr != JSONObject.NULL) sawFinishReason = true
                    }
                }
            }
            when (parsed.optString("type")) {
                "content_block_start" -> {
                    isAnthropic = true
                    if (parsed.has("index")) openAnthropicBlockIndex = parsed.optInt("index")
                    if (parsed.optJSONObject("content_block")?.optString("type") == "tool_use") {
                        sawAnthropicToolUse = true
                    }
                }
                "content_block_stop" -> {
                    isAnthropic = true
                    openAnthropicBlockIndex = null
                }
                "message_delta" -> {
                    isAnthropic = true
                    val sr = parsed.optJSONObject("delta")?.opt("stop_reason")
                    if (sr != null && sr != JSONObject.NULL) sawAnthropicMessageDelta = true
                }
                "message_stop" -> {
                    isAnthropic = true
                    sawAnthropicStop = true
                }
            }

            val frame = buildString {
                if (!ev.isNullOrBlank()) append("event: ").append(ev).append('\n')
                append("data: ").append(payload).append("\n\n")
            }
            writeChunk(output, frame.toByteArray(Charsets.UTF_8))
        }

        try {
            BufferedReader(InputStreamReader(bodyStream, Charsets.UTF_8)).use { reader ->
                while (true) {
                    val line = reader.readLine() ?: break
                    when {
                        line.isEmpty() -> flushEvent()
                        line.startsWith("event:") -> {
                            val name = line.removePrefix("event:").trim()
                            pendingEvent = name
                            if (name in setOf(
                                    "message_start", "content_block_start", "content_block_delta",
                                    "content_block_stop", "message_delta", "message_stop"
                                )
                            ) {
                                isAnthropic = true
                            }
                            if (name == "message_stop") sawAnthropicStop = true
                        }
                        line.startsWith("data:") -> {
                            dataLines.add(line.removePrefix("data:").trimStart())
                        }
                    }
                }
            }
        } catch (_: Exception) {
            // Gracefully finalize below if upstream drops abruptly after valid content
        }

        flushEvent()

        if (isAnthropic) {
            openAnthropicBlockIndex?.let { idx ->
                val closeBlock = "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":$idx}\n\n"
                writeChunk(output, closeBlock.toByteArray(Charsets.UTF_8))
            }
            if (!sawAnthropicMessageDelta) {
                val stopReason = if (sawAnthropicToolUse) "tool_use" else "end_turn"
                val deltaFrame = "event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"$stopReason\",\"stop_sequence\":null},\"usage\":{\"output_tokens\":0}}\n\n"
                writeChunk(output, deltaFrame.toByteArray(Charsets.UTF_8))
            }
            if (!sawAnthropicStop) {
                val stopFrame = "event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n"
                writeChunk(output, stopFrame.toByteArray(Charsets.UTF_8))
            }
        } else if (sawOpenAiChunk) {
            if (!sawFinishReason) {
                val inferredReason = if (sawToolCalls || hintedFinishReason == "tool_calls") {
                    "tool_calls"
                } else {
                    hintedFinishReason ?: "stop"
                }
                val synth = JSONObject().apply {
                    put("id", lastId)
                    put("object", "chat.completion.chunk")
                    put("created", lastCreated)
                    put("model", lastModel)
                    put(
                        "choices",
                        org.json.JSONArray().put(
                            JSONObject().apply {
                                put("index", 0)
                                put("delta", JSONObject())
                                put("finish_reason", inferredReason)
                            }
                        )
                    )
                }.toString()
                writeChunk(output, "data: $synth\n\n".toByteArray(Charsets.UTF_8))
            }
            if (!sawDoneMarker) {
                writeChunk(output, "data: [DONE]\n\n".toByteArray(Charsets.UTF_8))
            }
        }
    }

    private fun normalizeUpstreamPath(rawTarget: String): String {
        val pathOnly = rawTarget.substringBefore('?')
        if (pathOnly.startsWith("/v1/") || pathOnly == "/v1") return rawTarget
        val compat = listOf("/models", "/chat/completions", "/responses", "/messages", "/embeddings")
        return if (compat.any { pathOnly == it || pathOnly.startsWith("$it/") }) {
            "/v1$rawTarget"
        } else {
            rawTarget
        }
    }

    private fun readAsciiLine(input: InputStream): String? {
        val out = ByteArrayOutputStream()
        var b = input.read()
        if (b == -1) return null
        while (b != -1) {
            if (b == '\n'.code) break
            if (b != '\r'.code) out.write(b)
            b = input.read()
        }
        return out.toString("UTF-8")
    }

    private fun readRequestBody(input: InputStream, headers: Map<String, String>): ByteArray {
        val contentLength = headers["content-length"]?.toIntOrNull()
        if (contentLength != null && contentLength > 0) {
            val capped = contentLength.coerceAtMost(16 * 1024 * 1024)
            val buf = ByteArray(capped)
            var readTotal = 0
            while (readTotal < capped) {
                val n = input.read(buf, readTotal, capped - readTotal)
                if (n <= 0) break
                readTotal += n
            }
            return if (readTotal == capped) buf else buf.copyOf(readTotal)
        }
        if (headers["transfer-encoding"]?.lowercase()?.contains("chunked") == true) {
            val out = ByteArrayOutputStream()
            while (true) {
                val sizeLine = readAsciiLine(input) ?: break
                val chunkSize = sizeLine.substringBefore(';').trim().toIntOrNull(16) ?: break
                if (chunkSize == 0) {
                    readAsciiLine(input)
                    break
                }
                val chunk = ByteArray(chunkSize)
                var read = 0
                while (read < chunkSize) {
                    val n = input.read(chunk, read, chunkSize - read)
                    if (n <= 0) break
                    read += n
                }
                out.write(chunk, 0, read)
                readAsciiLine(input)
            }
            return out.toByteArray()
        }
        return ByteArray(0)
    }

    private fun writeErrorJson(
        output: OutputStream,
        status: Int,
        reason: String,
        code: String,
        message: String
    ) {
        val body = JSONObject().apply {
            put("type", "error")
            put(
                "error",
                JSONObject().apply {
                    put("type", "authentication_error")
                    put("code", code)
                    put("message", message)
                }
            )
        }.toString()
        writeJsonResponse(output, status, reason, body)
    }

    private fun writeJsonResponse(output: OutputStream, status: Int, reason: String, json: String) {
        val bytes = json.toByteArray(Charsets.UTF_8)
        val headers = buildString {
            append("HTTP/1.1 ").append(status).append(' ').append(reason).append("\r\n")
            append("Content-Type: application/json; charset=utf-8\r\n")
            append("Content-Length: ").append(bytes.size).append("\r\n")
            append("Connection: close\r\n")
            append("Access-Control-Allow-Origin: *\r\n")
            append("Access-Control-Allow-Headers: *\r\n")
            append("Access-Control-Allow-Methods: GET, POST, PUT, DELETE, OPTIONS\r\n")
            append("\r\n")
        }
        output.write(headers.toByteArray(Charsets.US_ASCII))
        output.write(bytes)
        output.flush()
    }
}
