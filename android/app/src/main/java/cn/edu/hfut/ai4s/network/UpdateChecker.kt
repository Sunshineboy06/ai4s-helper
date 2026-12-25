package cn.edu.hfut.ai4s.network

import cn.edu.hfut.ai4s.BuildConfig
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONArray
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
    // Dedicated Android update manifest, isolated from desktop latest.json
    const val PRIMARY_MANIFEST_URL = "https://learningos2026.xyz/ai4s/android-latest.json"
    const val FALLBACK_GITHUB_RELEASES_API =
        "https://api.github.com/repos/Sunshineboy06/ai4s-helper/releases?per_page=15"

    private val client: OkHttpClient = OkHttpClient.Builder()
        .connectTimeout(8, TimeUnit.SECONDS)
        .readTimeout(8, TimeUnit.SECONDS)
        .build()

    suspend fun checkForUpdates(): Result<AppUpdateInfo> = withContext(Dispatchers.IO) {
        val manifestResult = fetchFromManifest(PRIMARY_MANIFEST_URL)
        if (manifestResult.isSuccess) return@withContext manifestResult
        fetchFromGithubReleases()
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
                    return Result.failure(IllegalStateException("安卓更新清单返回 HTTP ${resp.code}"))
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
                    .ifEmpty { "https://learningos2026.xyz/ai4s/" }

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

    private fun fetchFromGithubReleases(): Result<AppUpdateInfo> {
        return try {
            val req = Request.Builder()
                .url(FALLBACK_GITHUB_RELEASES_API)
                .header("Accept", "application/vnd.github+json")
                .header("User-Agent", "hfut-ai4s-helper-android")
                .build()
            client.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) {
                    return Result.failure(
                        IllegalStateException("暂无法获取安卓远程版本信息（HTTP ${resp.code}）")
                    )
                }
                val text = resp.body?.string().orEmpty()
                val releases = JSONArray(text)

                var bestObj: JSONObject? = null
                var bestVersion = ""
                var bestSemver: Triple<Long, Long, Long>? = null
                var bestApkUrl = ""
                var bestPrefixedAndroid = false

                for (i in 0 until releases.length()) {
                    val obj = releases.optJSONObject(i) ?: continue
                    if (obj.optBoolean("draft", false) || obj.optBoolean("prerelease", false)) continue

                    val tag = obj.optString("tag_name").trim()
                    val parsedVer = normalizeAndroidTagVersion(tag) ?: continue
                    val semver = parseSemver(parsedVer) ?: continue

                    val apkUrl = findApkDownloadUrl(obj.optJSONArray("assets")) ?: continue
                    val isPrefixedAndroid = tag.lowercase().startsWith("android-v")

                    val shouldReplace = bestSemver == null ||
                        compareSemver(semver, bestSemver) > 0 ||
                        (compareSemver(semver, bestSemver) == 0 && isPrefixedAndroid && !bestPrefixedAndroid)

                    if (shouldReplace) {
                        bestObj = obj
                        bestVersion = parsedVer
                        bestSemver = semver
                        bestApkUrl = apkUrl
                        bestPrefixedAndroid = isPrefixedAndroid
                    }
                }

                val chosen = bestObj ?: return Result.failure(
                    IllegalStateException("暂未找到安卓正式发布版本")
                )
                val releasePage = chosen.optString("html_url").trim()
                    .ifEmpty { "https://github.com/Sunshineboy06/ai4s-helper/releases" }
                val notes = chosen.optString("body")
                    .lines()
                    .filter { it.isNotBlank() }
                    .take(4)
                    .joinToString("\n")
                    .trim()
                val pubDate = chosen.optString("published_at").take(10).ifBlank { null }

                val current = BuildConfig.VERSION_NAME
                Result.success(
                    AppUpdateInfo(
                        hasUpdate = isNewerVersion(bestVersion, current),
                        currentVersion = current,
                        latestVersion = bestVersion,
                        pubDate = pubDate,
                        notes = notes,
                        downloadUrl = bestApkUrl.ifBlank { releasePage },
                        releasePage = releasePage,
                        source = "github"
                    )
                )
            }
        } catch (e: Exception) {
            Result.failure(e)
        }
    }

    private fun findApkDownloadUrl(assets: JSONArray?): String? {
        if (assets == null) return null
        for (i in 0 until assets.length()) {
            val asset = assets.optJSONObject(i) ?: continue
            val name = asset.optString("name").lowercase()
            if (name.endsWith(".apk")) {
                val u = asset.optString("browser_download_url").trim()
                if (u.isNotEmpty()) return u
            }
        }
        return null
    }

    /**
     * Accepts Android release tags (`android-v1.2.4` or legacy `v1.2.4`), rejecting `desktop-v*`.
     */
    fun normalizeAndroidTagVersion(tag: String): String? {
        val trimmed = tag.trim()
        val lower = trimmed.lowercase()
        if (lower.startsWith("desktop-")) return null
        if (lower.startsWith("android-v")) {
            return trimmed.substring(9).takeIf { it.isNotBlank() }
        }
        if (lower.startsWith("v")) {
            return trimmed.substring(1).takeIf { it.isNotBlank() }
        }
        return null
    }

    fun normalizeVersion(v: String): String {
        val t = v.trim()
        val lower = t.lowercase()
        return when {
            lower.startsWith("android-v") -> t.substring(9)
            lower.startsWith("desktop-v") -> t.substring(9)
            lower.startsWith("v") -> t.substring(1)
            else -> t
        }
    }

    fun parseSemver(v: String): Triple<Long, Long, Long>? {
        val core = normalizeVersion(v).substringBefore('-')
        val parts = core.split('.')
        val major = parts.getOrNull(0)?.toLongOrNull() ?: return null
        val minor = parts.getOrNull(1)?.toLongOrNull() ?: 0L
        val patch = parts.getOrNull(2)?.toLongOrNull() ?: 0L
        return Triple(major, minor, patch)
    }

    private fun compareSemver(a: Triple<Long, Long, Long>, b: Triple<Long, Long, Long>): Int {
        if (a.first != b.first) return a.first.compareTo(b.first)
        if (a.second != b.second) return a.second.compareTo(b.second)
        return a.third.compareTo(b.third)
    }

    fun isNewerVersion(remote: String, local: String): Boolean {
        val r = parseSemver(remote) ?: return false
        val l = parseSemver(local) ?: return false
        return compareSemver(r, l) > 0
    }
}
