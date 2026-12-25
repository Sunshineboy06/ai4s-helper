package cn.edu.hfut.ai4s.network

import cn.edu.hfut.ai4s.BuildConfig
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONObject
import java.util.concurrent.TimeUnit

data class AppUpdateInfo(
    val hasUpdate: Boolean,
    val currentVersion: String,
    val latestVersion: String,
    val pubDate: String? = null,
    val notes: String = "",
    val downloadUrl: String,
    val releasePage: String,
    val source: String
)

object UpdateChecker {
    const val PRIMARY_MANIFEST_URL = "https://learningos2026.xyz/ai4s/latest.json"
    const val FALLBACK_GITHUB_RELEASE_API =
        "https://api.github.com/repos/Sunshineboy06/ai4s-helper/releases/latest"

    private val client: OkHttpClient = OkHttpClient.Builder()
        .connectTimeout(8, TimeUnit.SECONDS)
        .readTimeout(8, TimeUnit.SECONDS)
        .build()

    suspend fun checkForUpdates(): Result<AppUpdateInfo> = withContext(Dispatchers.IO) {
        val manifestResult = fetchFromManifest(PRIMARY_MANIFEST_URL)
        if (manifestResult.isSuccess) return@withContext manifestResult
        fetchFromGithubRelease()
    }

    private fun fetchFromManifest(url: String): Result<AppUpdateInfo> {
        return try {
            val req = Request.Builder()
                .url(url)
                .header("Accept", "application/json")
                .header("Cache-Control", "no-cache")
                .build()
            client.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) {
                    return Result.failure(IllegalStateException("更新清单返回 HTTP ${resp.code}"))
                }
                val text = resp.body?.string().orEmpty()
                val obj = JSONObject(text)
                val latestRaw = obj.optString("version").trim()
                if (latestRaw.isEmpty()) {
                    return Result.failure(IllegalStateException("更新清单缺少 version 字段"))
                }
                val latestVersion = normalizeVersion(latestRaw)
                val pubDate = obj.optString("pub_date").trim().ifEmpty { null }
                val notes = obj.optString("notes").trim()
                val releasePage = obj.optString("release_page").trim()
                    .ifEmpty { "https://learningos2026.xyz/hfut/" }

                val downloads = obj.optJSONObject("downloads")
                val downloadUrl = listOf(
                    downloads?.optString("android_apk").orEmpty(),
                    downloads?.optString("android").orEmpty(),
                    obj.optString("android_url"),
                    releasePage
                ).firstOrNull { it.isNotBlank() }?.trim() ?: releasePage

                val current = BuildConfig.VERSION_NAME
                Result.success(
                    AppUpdateInfo(
                        hasUpdate = isNewerVersion(latestVersion, current),
                        currentVersion = current,
                        latestVersion = latestVersion,
                        pubDate = pubDate,
                        notes = notes,
                        downloadUrl = downloadUrl,
                        releasePage = releasePage,
                        source = "manifest"
                    )
                )
            }
        } catch (e: Exception) {
            Result.failure(e)
        }
    }

    private fun fetchFromGithubRelease(): Result<AppUpdateInfo> {
        return try {
            val req = Request.Builder()
                .url(FALLBACK_GITHUB_RELEASE_API)
                .header("Accept", "application/vnd.github+json")
                .header("User-Agent", "hfut-ai4s-helper-android")
                .build()
            client.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) {
                    return Result.failure(
                        IllegalStateException("暂无法获取远程版本信息（HTTP ${resp.code}）")
                    )
                }
                val text = resp.body?.string().orEmpty()
                val obj = JSONObject(text)
                val tag = obj.optString("tag_name").trim()
                if (tag.isEmpty()) {
                    return Result.failure(IllegalStateException("发布信息缺少 tag_name"))
                }
                val latestVersion = normalizeVersion(tag)
                val releasePage = obj.optString("html_url").trim()
                    .ifEmpty { "https://github.com/Sunshineboy06/ai4s-helper/releases" }
                val notes = obj.optString("body")
                    .lines()
                    .filter { it.isNotBlank() }
                    .take(4)
                    .joinToString("\n")
                    .trim()
                val pubDate = obj.optString("published_at").take(10).ifBlank { null }

                var downloadUrl = releasePage
                val assets = obj.optJSONArray("assets")
                if (assets != null) {
                    for (i in 0 until assets.length()) {
                        val asset = assets.optJSONObject(i) ?: continue
                        val name = asset.optString("name").lowercase()
                        if (name.endsWith(".apk")) {
                            val u = asset.optString("browser_download_url").trim()
                            if (u.isNotEmpty()) {
                                downloadUrl = u
                                break
                            }
                        }
                    }
                }

                val current = BuildConfig.VERSION_NAME
                Result.success(
                    AppUpdateInfo(
                        hasUpdate = isNewerVersion(latestVersion, current),
                        currentVersion = current,
                        latestVersion = latestVersion,
                        pubDate = pubDate,
                        notes = notes,
                        downloadUrl = downloadUrl,
                        releasePage = releasePage,
                        source = "github"
                    )
                )
            }
        } catch (e: Exception) {
            Result.failure(e)
        }
    }

    fun normalizeVersion(v: String): String =
        v.trim().removePrefix("v").removePrefix("V")

    fun parseSemver(v: String): Triple<Long, Long, Long>? {
        val core = normalizeVersion(v).substringBefore('-')
        val parts = core.split('.')
        val major = parts.getOrNull(0)?.toLongOrNull() ?: return null
        val minor = parts.getOrNull(1)?.toLongOrNull() ?: 0L
        val patch = parts.getOrNull(2)?.toLongOrNull() ?: 0L
        return Triple(major, minor, patch)
    }

    fun isNewerVersion(remote: String, local: String): Boolean {
        val r = parseSemver(remote) ?: return false
        val l = parseSemver(local) ?: return false
        if (r.first != l.first) return r.first > l.first
        if (r.second != l.second) return r.second > l.second
        return r.third > l.third
    }
}
