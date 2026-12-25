package cn.edu.hfut.ai4s.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.OpenInNew
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.filled.AddComment
import androidx.compose.material.icons.filled.ChatBubbleOutline
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.ExpandLess
import androidx.compose.material.icons.filled.ExpandMore
import androidx.compose.material.icons.filled.Hub
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.StopCircle
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.edu.hfut.ai4s.BuildConfig
import cn.edu.hfut.ai4s.R
import cn.edu.hfut.ai4s.data.AppConstants
import cn.edu.hfut.ai4s.data.ChatMessage
import cn.edu.hfut.ai4s.data.SessionState
import cn.edu.hfut.ai4s.proxy.RuntimeUiState
import cn.edu.hfut.ai4s.ui.theme.BrandBlue
import cn.edu.hfut.ai4s.ui.theme.DangerRed
import cn.edu.hfut.ai4s.ui.theme.DangerRedWash
import cn.edu.hfut.ai4s.ui.theme.DeepNavy
import cn.edu.hfut.ai4s.ui.theme.OkGreen
import cn.edu.hfut.ai4s.ui.theme.OkGreenWash
import cn.edu.hfut.ai4s.ui.theme.SkyCanvasEnd
import cn.edu.hfut.ai4s.ui.theme.SkyCanvasMid
import cn.edu.hfut.ai4s.ui.theme.SkyCanvasTop
import cn.edu.hfut.ai4s.ui.theme.WarnAmber

@Composable
fun HfutAi4sApp(
    viewModel: MainViewModel,
    onRequestNotificationPermission: () -> Unit
) {
    val ui by viewModel.ui.collectAsState()
    val runtime by viewModel.runtime.collectAsState()
    val snackbarHostState = remember { SnackbarHostState() }

    LaunchedEffect(ui.snackbarMessage) {
        val msg = ui.snackbarMessage ?: return@LaunchedEffect
        snackbarHostState.showSnackbar(msg)
        viewModel.consumeSnackbar()
    }

    // Full-screen WebVPN login / platform browser overlay
    if (ui.webViewMode != null) {
        WebVpnScreen(
            mode = ui.webViewMode!!,
            upstreamUrl = ui.upstreamUrl,
            savedUsername = ui.savedCasUserRaw,
            savedPassword = ui.savedCasPassRaw,
            onLoginSuccess = { viewModel.onWebVpnLoginSuccess(it) },
            onClose = { viewModel.closeWebView() }
        )
        return
    }

    val skyBrush = Brush.linearGradient(listOf(SkyCanvasTop, SkyCanvasMid, SkyCanvasEnd))

    Scaffold(
        snackbarHost = { SnackbarHost(snackbarHostState) },
        containerColor = Color.Transparent,
        bottomBar = {
            NavigationBar(
                containerColor = MaterialTheme.colorScheme.surface.copy(alpha = 0.94f),
                tonalElevation = 0.dp
            ) {
                NavigationBarItem(
                    selected = ui.selectedTab == 0,
                    onClick = { viewModel.selectTab(0) },
                    icon = { Icon(Icons.Default.ChatBubbleOutline, contentDescription = "对话") },
                    label = { Text("AI 对话") }
                )
                NavigationBarItem(
                    selected = ui.selectedTab == 1,
                    onClick = { viewModel.selectTab(1) },
                    icon = { Icon(Icons.Default.Hub, contentDescription = "本地代理") },
                    label = { Text("本地代理") }
                )
                NavigationBarItem(
                    selected = ui.selectedTab == 2,
                    onClick = { viewModel.selectTab(2) },
                    icon = { Icon(Icons.Default.Settings, contentDescription = "连接与设置") },
                    label = { Text("连接设置") }
                )
            }
        }
    ) { innerPadding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(skyBrush)
                .padding(innerPadding)
        ) {
            Column(modifier = Modifier.fillMaxSize()) {
                val update = ui.updateInfo
                if (update != null && update.hasUpdate && !ui.updateBannerDismissed) {
                    UpdateAvailableBanner(
                        latestVersion = update.latestVersion,
                        notes = update.notes,
                        downloadUrl = update.downloadUrl,
                        onDismiss = { viewModel.dismissUpdateBanner() }
                    )
                }
                Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
                    when (ui.selectedTab) {
                        0 -> ChatTab(ui = ui, runtime = runtime, vm = viewModel)
                        1 -> ProxyTab(
                            ui = ui,
                            runtime = runtime,
                            vm = viewModel,
                            onRequestNotificationPermission = onRequestNotificationPermission
                        )
                        else -> SetupTab(ui = ui, runtime = runtime, vm = viewModel)
                    }
                }
            }
        }
    }
}

/* ==================== TAB 1: 流式对话 ==================== */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ChatTab(ui: MainUiState, runtime: RuntimeUiState, vm: MainViewModel) {
    val context = LocalContext.current
    var inputText by remember { mutableStateOf("") }
    var modelMenuOpen by remember { mutableStateOf(false) }
    val listState = rememberLazyListState()

    LaunchedEffect(ui.messages.size, ui.messages.lastOrNull()?.content?.length) {
        if (ui.messages.isNotEmpty()) {
            listState.scrollToItem(ui.messages.lastIndex)
        }
    }

    val isReady = runtime.sessionState == SessionState.CONNECTED && ui.hasApiKey

    Column(
        modifier = Modifier
            .fillMaxSize()
            .imePadding()
    ) {
        TopAppBar(
            colors = TopAppBarDefaults.topAppBarColors(containerColor = Color.Transparent),
            title = {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Image(
                        painter = painterResource(R.drawable.ic_ai4s_logo),
                        contentDescription = "AI4S",
                        modifier = Modifier
                            .size(30.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(Color.White)
                            .padding(2.dp)
                    )
                    Spacer(Modifier.width(10.dp))
                    Box {
                        Surface(
                            shape = RoundedCornerShape(99.dp),
                            color = MaterialTheme.colorScheme.surface.copy(alpha = 0.85f),
                            modifier = Modifier.clickable { modelMenuOpen = true }
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text(
                                    text = ui.selectedModel,
                                    fontSize = 13.sp,
                                    fontWeight = FontWeight.Bold,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f, fill = false)
                                )
                                Icon(
                                    Icons.Default.ExpandMore,
                                    contentDescription = "切换模型",
                                    modifier = Modifier.size(18.dp)
                                )
                            }
                        }
                        DropdownMenu(
                            expanded = modelMenuOpen,
                            onDismissRequest = { modelMenuOpen = false }
                        ) {
                            ui.models.forEach { m ->
                                DropdownMenuItem(
                                    text = { Text(m) },
                                    onClick = {
                                        vm.selectModel(m)
                                        modelMenuOpen = false
                                    }
                                )
                            }
                        }
                    }
                }
            },
            actions = {
                StatusDotPill(runtime.sessionState) {
                    vm.selectTab(2)
                }
                IconButton(onClick = { vm.newChat() }) {
                    Icon(Icons.Default.AddComment, contentDescription = "新对话")
                }
            }
        )

        if (!isReady) {
            // Prominent Quick Setup Banner inside Chat Tab
            Card(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 6.dp),
                shape = RoundedCornerShape(20.dp),
                colors = CardDefaults.cardColors(containerColor = DeepNavy)
            ) {
                Column(modifier = Modifier.padding(18.dp)) {
                    Text(
                        text = if (runtime.sessionState != SessionState.CONNECTED) {
                            "第 1 步：请先登录合工大 WebVPN"
                        } else {
                            "第 2 步：请先填入一次 AI4S 密钥"
                        },
                        color = Color.White,
                        fontSize = 16.sp,
                        fontWeight = FontWeight.Bold
                    )
                    Spacer(Modifier.height(6.dp))
                    Text(
                        text = "完成后即可在校外免费直连学校 DeepSeek / GLM / Qwen 大模型，每天 1 亿免费 Token。",
                        color = Color.White.copy(alpha = 0.82f),
                        fontSize = 13.sp,
                        lineHeight = 19.sp
                    )
                    Spacer(Modifier.height(12.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        if (runtime.sessionState != SessionState.CONNECTED) {
                            Button(
                                onClick = { vm.openLoginWebView() },
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = Color.White,
                                    contentColor = DeepNavy
                                ),
                                shape = RoundedCornerShape(99.dp)
                            ) {
                                Text("立即登录 WebVPN", fontWeight = FontWeight.Bold)
                            }
                        }
                        OutlinedButton(
                            onClick = { vm.selectTab(2) },
                            shape = RoundedCornerShape(99.dp),
                            colors = ButtonDefaults.outlinedButtonColors(contentColor = Color.White),
                            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 8.dp)
                        ) {
                            Text("连接设置", maxLines = 1, softWrap = false)
                        }
                    }
                }
            }
        }

        if (ui.chatError != null) {
            Surface(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 4.dp),
                shape = RoundedCornerShape(12.dp),
                color = DangerRedWash
            ) {
                Text(
                    text = ui.chatError!!,
                    color = DangerRed,
                    fontSize = 12.5.sp,
                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 9.dp)
                )
            }
        }

        if (ui.messages.isEmpty()) {
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .padding(24.dp),
                contentAlignment = Alignment.Center
            ) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(
                        text = "合肥工业大学 AI4S 助手",
                        fontSize = 20.sp,
                        fontWeight = FontWeight.Bold,
                        color = MaterialTheme.colorScheme.onBackground
                    )
                    Spacer(Modifier.height(8.dp))
                    Text(
                        text = "支持深度思考折叠、逐字流式输出与本地代理转发。\n在下方输入问题即可开始。",
                        fontSize = 13.5.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }
        } else {
            LazyColumn(
                state = listState,
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth(),
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                items(ui.messages, key = { it.id }) { msg ->
                    ChatBubble(
                        message = msg,
                        onCopy = {
                            copyToClipboard(context, msg.content)
                            vm.showToast("已复制回答")
                        }
                    )
                }
            }
        }

        // Composer bar
        Surface(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 8.dp),
            shape = RoundedCornerShape(26.dp),
            color = Color.White,
            shadowElevation = 2.dp
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 10.dp, end = 6.dp, top = 2.dp, bottom = 2.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                TextField(
                    value = inputText,
                    onValueChange = { inputText = it },
                    modifier = Modifier.weight(1f),
                    placeholder = { Text("向 ${ui.selectedModel} 提问…", fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    maxLines = 4,
                    colors = TextFieldDefaults.colors(
                        focusedContainerColor = Color.Transparent,
                        unfocusedContainerColor = Color.Transparent,
                        disabledContainerColor = Color.Transparent,
                        focusedIndicatorColor = Color.Transparent,
                        unfocusedIndicatorColor = Color.Transparent,
                        disabledIndicatorColor = Color.Transparent
                    )
                )
                Spacer(Modifier.width(6.dp))
                if (ui.isGenerating) {
                    IconButton(onClick = { vm.stopGenerating() }) {
                        Icon(
                            Icons.Default.StopCircle,
                            contentDescription = "停止生成",
                            tint = DangerRed,
                            modifier = Modifier.size(30.dp)
                        )
                    }
                } else {
                    IconButton(
                        onClick = {
                            val q = inputText
                            inputText = ""
                            vm.sendChatMessage(q)
                        },
                        enabled = inputText.isNotBlank()
                    ) {
                        Icon(
                            Icons.AutoMirrored.Filled.Send,
                            contentDescription = "发送",
                            tint = if (inputText.isNotBlank()) DeepNavy else Color.Gray
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun ChatBubble(message: ChatMessage, onCopy: () -> Unit) {
    val isUser = message.role == "user"
    var reasoningExpanded by remember(message.id) { mutableStateOf(false) }

    Column(
        modifier = Modifier.fillMaxWidth(),
        horizontalAlignment = if (isUser) Alignment.End else Alignment.Start
    ) {
        Surface(
            shape = RoundedCornerShape(
                topStart = 18.dp,
                topEnd = 18.dp,
                bottomStart = if (isUser) 18.dp else 6.dp,
                bottomEnd = if (isUser) 6.dp else 18.dp
            ),
            color = if (isUser) DeepNavy else MaterialTheme.colorScheme.surface.copy(alpha = 0.88f),
            modifier = Modifier.widthIn(max = 320.dp)
        ) {
            Column(modifier = Modifier.padding(14.dp)) {
                if (!isUser && message.reasoning.isNotBlank()) {
                    Surface(
                        shape = RoundedCornerShape(12.dp),
                        color = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.65f),
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { reasoningExpanded = !reasoningExpanded }
                    ) {
                        Column(modifier = Modifier.padding(10.dp)) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween,
                                modifier = Modifier.fillMaxWidth()
                            ) {
                                Text(
                                    text = if (message.isStreaming && message.content.isBlank()) {
                                        "深度思考中…"
                                    } else {
                                        "思考过程（点击展开/收起）"
                                    },
                                    fontSize = 11.5.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    color = BrandBlue
                                )
                                Icon(
                                    imageVector = if (reasoningExpanded) Icons.Default.ExpandLess else Icons.Default.ExpandMore,
                                    contentDescription = null,
                                    modifier = Modifier.size(16.dp),
                                    tint = BrandBlue
                                )
                            }
                            AnimatedVisibility(visible = reasoningExpanded || (message.isStreaming && message.content.isBlank())) {
                                SelectionContainer {
                                    Text(
                                        text = message.reasoning,
                                        fontSize = 12.sp,
                                        lineHeight = 18.sp,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                        modifier = Modifier.padding(top = 6.dp)
                                    )
                                }
                            }
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                }

                SelectionContainer {
                    Text(
                        text = message.content.ifBlank {
                            if (message.isStreaming) "正在生成回答…" else ""
                        },
                        color = if (isUser) Color.White else MaterialTheme.colorScheme.onSurface,
                        fontSize = 14.5.sp,
                        lineHeight = 22.sp
                    )
                }

                if (!isUser && !message.isStreaming && message.content.isNotBlank()) {
                    Spacer(Modifier.height(6.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.End
                    ) {
                        TextButton(
                            onClick = onCopy,
                            contentPadding = PaddingValues(horizontal = 8.dp, vertical = 0.dp)
                        ) {
                            Icon(Icons.Default.ContentCopy, contentDescription = null, modifier = Modifier.size(14.dp))
                            Spacer(Modifier.width(4.dp))
                            Text("复制", fontSize = 12.sp)
                        }
                    }
                }
            }
        }
    }
}

/* ==================== TAB 2: 本地代理（供其他 App 接入） ==================== */
@Composable
private fun ProxyTab(
    ui: MainUiState,
    runtime: RuntimeUiState,
    vm: MainViewModel,
    onRequestNotificationPermission: () -> Unit
) {
    val context = LocalContext.current
    val baseUrl = "http://127.0.0.1:${runtime.activePort}/v1"

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        // Hero Proxy Switch Card
        Card(
            shape = RoundedCornerShape(22.dp),
            colors = CardDefaults.cardColors(
                containerColor = if (runtime.proxyRunning) Color(0xFF13554A) else DeepNavy
            )
        ) {
            Column(modifier = Modifier.padding(20.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = if (runtime.proxyRunning) "本机代理运行中" else "本机本地代理服务",
                            color = Color.White,
                            fontSize = 18.sp,
                            fontWeight = FontWeight.Bold
                        )
                        Spacer(Modifier.height(4.dp))
                        Text(
                            text = if (runtime.proxyRunning) {
                                "已在后台保活 · 监听 127.0.0.1:${runtime.activePort}"
                            } else {
                                "开启后可供手机版 Chatbox / RikkaHub / Termux 使用"
                            },
                            color = Color.White.copy(alpha = 0.82f),
                            fontSize = 12.5.sp
                        )
                    }
                    Switch(
                        checked = runtime.proxyRunning,
                        onCheckedChange = { checked ->
                            if (checked) onRequestNotificationPermission()
                            vm.toggleLocalProxy(checked)
                        }
                    )
                }

                if (runtime.proxyError != null) {
                    Spacer(Modifier.height(8.dp))
                    Text(
                        text = runtime.proxyError!!,
                        color = Color(0xFFFFD8D8),
                        fontSize = 12.sp
                    )
                }
            }
        }

        // Copyable Base URL
        GlassSectionCard(title = "手机客户端接入地址") {
            Surface(
                shape = RoundedCornerShape(14.dp),
                color = Color(0xFFF3F6FB),
                modifier = Modifier.fillMaxWidth()
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Text(
                        text = baseUrl,
                        fontFamily = FontFamily.Monospace,
                        fontWeight = FontWeight.Bold,
                        color = BrandBlue,
                        fontSize = 12.5.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f)
                    )
                    FilledTonalButton(
                        onClick = {
                            copyToClipboard(context, baseUrl)
                            vm.showToast("已复制 $baseUrl")
                        },
                        shape = RoundedCornerShape(99.dp),
                        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 0.dp)
                    ) {
                        Text("复制", fontSize = 12.5.sp)
                    }
                }
            }
            Spacer(Modifier.height(10.dp))
            Text(
                text = "1. 在手机版 Chatbox / RikkaHub / Cherry Studio 中选择「OpenAI 兼容」。\n" +
                    "2. Base URL 填入上方地址，API Key 填你的 sk- 密钥（或留空由助手自动注入已存密钥）。\n" +
                    "3. 为防国产系统杀后台，建议在系统设置中为本应用开启「允许后台运行 / 锁定多任务」。",
                fontSize = 12.5.sp,
                lineHeight = 19.sp,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }

        // Live Logs
        GlassSectionCard(
            title = "实时转发记录（共 ${runtime.totalRequests} 次）",
            trailing = {
                TextButton(onClick = { vm.clearProxyLogs() }) {
                    Text("清空", fontSize = 12.5.sp)
                }
            }
        ) {
            if (runtime.logs.isEmpty()) {
                Text(
                    text = "暂无转发记录。开启上方开关并在其他 App 发送消息后，这里会实时显示状态与耗时。",
                    fontSize = 12.5.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            } else {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    runtime.logs.take(15).forEach { log ->
                        Surface(
                            shape = RoundedCornerShape(10.dp),
                            color = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.55f),
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 10.dp, vertical = 7.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text(
                                    text = log.time,
                                    fontFamily = FontFamily.Monospace,
                                    fontSize = 11.sp,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                                Spacer(Modifier.width(8.dp))
                                Text(
                                    text = "${log.method} ${log.path}",
                                    fontFamily = FontFamily.Monospace,
                                    fontSize = 11.5.sp,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f)
                                )
                                Spacer(Modifier.width(6.dp))
                                Text(
                                    text = "${log.status} · ${log.durationMs}ms",
                                    fontFamily = FontFamily.Monospace,
                                    fontSize = 11.sp,
                                    fontWeight = FontWeight.Bold,
                                    color = if (log.status in 200..299) OkGreen else DangerRed
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

/* ==================== TAB 3: 连接与设置（三步醒目引导 + Learning OS 校友卡片） ==================== */
@Composable
private fun SetupTab(ui: MainUiState, runtime: RuntimeUiState, vm: MainViewModel) {
    val context = LocalContext.current
    var showCasEditor by remember { mutableStateOf(false) }
    var casUser by remember { mutableStateOf("") }
    var casPass by remember { mutableStateOf("") }

    var editingKey by remember { mutableStateOf(false) }
    var keyInput by remember { mutableStateOf("") }
    var portInput by remember(ui.preferredPort) { mutableStateOf(ui.preferredPort.toString()) }

    val connected = runtime.sessionState == SessionState.CONNECTED

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        // Step 1: WebVPN Login & Keystore Autofill
        GlassSectionCard(
            title = "第 1 步 · 登录合工大 WebVPN",
            trailing = { StepBadge(done = connected, stepNum = "1") }
        ) {
            Text(
                text = if (connected) {
                    "已接通合工大 WebVPN${runtime.lastVerifiedAt?.let { "（最近校验 $it）" } ?: ""}，后台自动保活。"
                } else {
                    "点下方按钮弹出学校官方统一身份认证窗口，登录成功后自动抓取会话并返回。"
                },
                fontSize = 13.sp,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            Spacer(Modifier.height(12.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(
                    onClick = { vm.openLoginWebView() },
                    shape = RoundedCornerShape(99.dp)
                ) {
                    Text(if (connected) "重新登录" else "登录 WebVPN")
                }
                if (connected) {
                    FilledTonalButton(
                        onClick = { vm.checkSessionNow() },
                        shape = RoundedCornerShape(99.dp)
                    ) {
                        Text("检查保活")
                    }
                    TextButton(onClick = { vm.logoutWebVpn() }) {
                        Text("退出", color = DangerRed)
                    }
                }
            }

            Spacer(Modifier.height(12.dp))
            if (ui.hasCasCredentials && !showCasEditor) {
                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.65f),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 12.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Text(
                            text = "已加密保存学号 ${ui.casUsernamePreview}（自动预填）",
                            fontSize = 12.sp
                        )
                        Row {
                            TextButton(onClick = { showCasEditor = true }) { Text("修改", fontSize = 12.sp) }
                            TextButton(onClick = { vm.clearCasCredentials() }) {
                                Text("清除", fontSize = 12.sp, color = DangerRed)
                            }
                        }
                    }
                }
            } else {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .clickable { showCasEditor = !showCasEditor }
                        .padding(vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = if (showCasEditor) "收起账号密码自动预填设置 ▲"
                        else "记住学号和密码，下次重登自动填入（Keystore 加密）▼",
                        fontSize = 12.5.sp,
                        lineHeight = 18.sp,
                        color = BrandBlue,
                        modifier = Modifier.fillMaxWidth()
                    )
                }
                AnimatedVisibility(visible = showCasEditor) {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedTextField(
                            value = casUser,
                            onValueChange = { casUser = it },
                            label = { Text("合工大学号 / 工号") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(12.dp)
                        )
                        OutlinedTextField(
                            value = casPass,
                            onValueChange = { casPass = it },
                            label = { Text("统一身份认证密码") },
                            visualTransformation = PasswordVisualTransformation(),
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                            shape = RoundedCornerShape(12.dp)
                        )
                        FilledTonalButton(
                            onClick = {
                                vm.saveCasCredentials(casUser, casPass)
                                casUser = ""
                                casPass = ""
                                showCasEditor = false
                            },
                            shape = RoundedCornerShape(99.dp)
                        ) {
                            Text("加密保存到本机")
                        }
                    }
                }
            }
        }

        // Step 2: API Key (fill once, collapsed once saved)
        GlassSectionCard(
            title = "第 2 步 · 填入 AI4S 密钥（仅需一次）",
            trailing = { StepBadge(done = ui.hasApiKey, stepNum = "2") }
        ) {
            if (ui.hasApiKey && !editingKey) {
                Surface(
                    shape = RoundedCornerShape(14.dp),
                    color = OkGreenWash,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(modifier = Modifier.padding(14.dp)) {
                        Text(
                            text = "密钥已加密保存在本机，无需重复填写",
                            color = OkGreen,
                            fontWeight = FontWeight.Bold,
                            fontSize = 13.5.sp
                        )
                        Spacer(Modifier.height(3.dp))
                        Text(
                            text = "当前密钥：${ui.apiKeyPreview}",
                            fontFamily = FontFamily.Monospace,
                            color = OkGreen,
                            fontSize = 12.sp
                        )
                        Spacer(Modifier.height(10.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            FilledTonalButton(
                                onClick = { vm.retestSavedApiKey() },
                                enabled = !ui.isTestingKey,
                                shape = RoundedCornerShape(99.dp)
                            ) {
                                Text(if (ui.isTestingKey) "测试中…" else "测试连通", fontSize = 12.5.sp)
                            }
                            TextButton(onClick = { editingKey = true }) { Text("更换密钥") }
                            TextButton(onClick = { vm.clearApiKey() }) {
                                Text("清除", color = DangerRed)
                            }
                        }
                    }
                }
            } else {
                Text(
                    text = "点下方打开学校 AI4S 平台复制 sk- 密钥，填一次验证后自动加密保存，直接去「AI 对话」开聊。",
                    fontSize = 13.sp,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Spacer(Modifier.height(10.dp))
                OutlinedTextField(
                    value = keyInput,
                    onValueChange = { keyInput = it },
                    placeholder = { Text("粘贴你的 sk-... 密钥") },
                    visualTransformation = PasswordVisualTransformation(),
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(14.dp)
                )
                Spacer(Modifier.height(10.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(
                        onClick = {
                            vm.verifyAndSaveApiKey(keyInput)
                            keyInput = ""
                            editingKey = false
                        },
                        enabled = !ui.isTestingKey && keyInput.isNotBlank(),
                        shape = RoundedCornerShape(99.dp)
                    ) {
                        Text(if (ui.isTestingKey) "验证中…" else "验证并保存")
                    }
                    OutlinedButton(
                        onClick = { vm.openPlatformWebView() },
                        shape = RoundedCornerShape(99.dp)
                    ) {
                        Text("打开平台取密钥")
                    }
                    if (ui.hasApiKey) {
                        TextButton(onClick = { editingKey = false }) { Text("取消") }
                    }
                }
            }

            ui.keyTestResult?.let { res ->
                Spacer(Modifier.height(10.dp))
                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = if (res.ok) OkGreenWash else DangerRedWash,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Text(
                        text = if (res.ok) {
                            "${res.message}（延迟 ${res.latencyMs} ms，共 ${res.models.size} 个模型）"
                        } else {
                            "验证失败（HTTP ${res.status}）：${res.message}"
                        },
                        color = if (res.ok) OkGreen else DangerRed,
                        fontSize = 12.5.sp,
                        modifier = Modifier.padding(12.dp)
                    )
                }
            }
        }

        // Step 3: Local Port Setting
        GlassSectionCard(title = "本地代理端口设置") {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                OutlinedTextField(
                    value = portInput,
                    onValueChange = { portInput = it.filter { ch -> ch.isDigit() } },
                    label = { Text("代理端口") },
                    singleLine = true,
                    modifier = Modifier.weight(1f),
                    shape = RoundedCornerShape(12.dp)
                )
                FilledTonalButton(
                    onClick = { vm.updateProxyPort(portInput) },
                    shape = RoundedCornerShape(99.dp)
                ) {
                    Text("保存")
                }
            }
            Spacer(Modifier.height(6.dp))
            Text(
                text = "默认 8787，端口被占用时自动顺延至 8788–8792。",
                fontSize = 12.sp,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }

        // Version & Update Card
        GlassSectionCard(
            title = "应用版本与更新",
            trailing = {
                Text(
                    text = "v${BuildConfig.VERSION_NAME}",
                    fontFamily = FontFamily.Monospace,
                    fontSize = 12.5.sp,
                    fontWeight = FontWeight.Bold,
                    color = BrandBlue
                )
            }
        ) {
            val info = ui.updateInfo
            val statusText = when {
                ui.isCheckingUpdate -> "正在检查最新版本…"
                info != null && info.hasUpdate ->
                    "发现新版本 v${info.latestVersion}${info.pubDate?.let { "（$it）" } ?: ""}" +
                        if (info.notes.isNotBlank()) "\n${info.notes}" else ""
                info != null -> "当前已是最新版本 v${info.currentVersion}（手机端独立更新通道）"
                ui.updateCheckError != null -> ui.updateCheckError!!
                else -> "启动时自动静默检查更新，也可以随时点击下方手动检查。"
            }
            Text(
                text = statusText,
                fontSize = 12.5.sp,
                lineHeight = 19.sp,
                color = if (info?.hasUpdate == true) OkGreen else MaterialTheme.colorScheme.onSurfaceVariant
            )
            Spacer(Modifier.height(10.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FilledTonalButton(
                    onClick = { vm.checkForUpdates(silent = false) },
                    enabled = !ui.isCheckingUpdate,
                    shape = RoundedCornerShape(99.dp)
                ) {
                    Text(if (ui.isCheckingUpdate) "检查中…" else "检查更新", fontSize = 12.5.sp)
                }
                if (info != null && info.hasUpdate) {
                    Button(
                        onClick = { openUrl(context, info.downloadUrl) },
                        shape = RoundedCornerShape(99.dp)
                    ) {
                        Text("下载 v${info.latestVersion} APK", fontSize = 12.5.sp)
                    }
                }
            }
        }

        // Alumni Card: Learning OS
        Card(
            shape = RoundedCornerShape(22.dp),
            colors = CardDefaults.cardColors(containerColor = DeepNavy)
        ) {
            Column(modifier = Modifier.padding(20.dp)) {
                Text(
                    text = "合工大校友自研 · 免费开源",
                    color = Color(0xFF8EC5FF),
                    fontSize = 11.5.sp,
                    fontWeight = FontWeight.Bold
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    text = "Learning OS — 大学生本地优先 AI 学习空间",
                    color = Color.White,
                    fontSize = 16.5.sp,
                    fontWeight = FontWeight.Bold
                )
                Spacer(Modifier.height(6.dp))
                Text(
                    text = "电脑端把课件、板书、外刊阅读、四六级批改与 Ice 个人管家收在一起，搭配合工大 AI4S 每天 1 亿免费 Token 堪称绝配。",
                    color = Color.White.copy(alpha = 0.82f),
                    fontSize = 13.sp,
                    lineHeight = 19.sp
                )
                Spacer(Modifier.height(14.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Button(
                        onClick = { openUrl(context, AppConstants.LEARNING_OS_HFUT_URL) },
                        colors = ButtonDefaults.buttonColors(
                            containerColor = Color.White,
                            contentColor = DeepNavy
                        ),
                        shape = RoundedCornerShape(99.dp)
                    ) {
                        Text("校友适配指南 & 下载", fontWeight = FontWeight.Bold, fontSize = 12.5.sp)
                        Spacer(Modifier.width(4.dp))
                        Icon(Icons.AutoMirrored.Filled.OpenInNew, contentDescription = null, modifier = Modifier.size(15.dp))
                    }
                    OutlinedButton(
                        onClick = { openUrl(context, AppConstants.LEARNING_OS_HOME_URL) },
                        shape = RoundedCornerShape(99.dp),
                        colors = ButtonDefaults.outlinedButtonColors(contentColor = Color.White)
                    ) {
                        Text("官网", fontSize = 12.5.sp)
                    }
                }
            }
        }
    }
}

@Composable
private fun UpdateAvailableBanner(
    latestVersion: String,
    notes: String,
    downloadUrl: String,
    onDismiss: () -> Unit
) {
    val context = LocalContext.current
    Surface(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 6.dp),
        shape = RoundedCornerShape(16.dp),
        color = OkGreenWash
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 14.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "发现新版本 v$latestVersion",
                    color = OkGreen,
                    fontWeight = FontWeight.Bold,
                    fontSize = 13.sp
                )
                if (notes.isNotBlank()) {
                    Text(
                        text = notes,
                        color = OkGreen.copy(alpha = 0.88f),
                        fontSize = 11.5.sp,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }
            Spacer(Modifier.width(8.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Button(
                    onClick = { openUrl(context, downloadUrl) },
                    shape = RoundedCornerShape(99.dp),
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 0.dp)
                ) {
                    Text("下载更新", fontSize = 12.sp)
                }
                TextButton(
                    onClick = onDismiss,
                    contentPadding = PaddingValues(horizontal = 6.dp, vertical = 0.dp)
                ) {
                    Text("稍后", fontSize = 12.sp, color = OkGreen)
                }
            }
        }
    }
}

@Composable
private fun GlassSectionCard(
    title: String,
    trailing: (@Composable () -> Unit)? = null,
    content: @Composable () -> Unit
) {
    Surface(
        shape = RoundedCornerShape(22.dp),
        color = Color.White.copy(alpha = 0.90f),
        shadowElevation = 0.dp,
        modifier = Modifier
            .fillMaxWidth()
            .border(1.dp, Color.White.copy(alpha = 0.95f), RoundedCornerShape(22.dp))
    ) {
        Column(modifier = Modifier.padding(18.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Text(
                    text = title,
                    fontSize = 15.5.sp,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier
                        .weight(1f)
                        .padding(end = 10.dp)
                )
                trailing?.invoke()
            }
            Spacer(Modifier.height(10.dp))
            content()
        }
    }
}

@Composable
private fun StepBadge(done: Boolean, stepNum: String) {
    Box(
        modifier = Modifier
            .size(28.dp)
            .clip(CircleShape)
            .background(if (done) OkGreen else BrandBlue),
        contentAlignment = Alignment.Center
    ) {
        if (done) {
            Icon(
                Icons.Default.Check,
                contentDescription = "已完成",
                tint = Color.White,
                modifier = Modifier.size(16.dp)
            )
        } else {
            Text(text = stepNum, color = Color.White, fontWeight = FontWeight.Bold, fontSize = 13.sp)
        }
    }
}

@Composable
private fun StatusDotPill(state: SessionState, onClick: () -> Unit) {
    val (color, label) = when (state) {
        SessionState.CONNECTED -> OkGreen to "已连接"
        SessionState.LOGGING_IN -> WarnAmber to "登录中"
        SessionState.EXPIRED -> DangerRed to "已过期"
        SessionState.DISCONNECTED -> Color.Gray to "未登录"
    }
    Surface(
        shape = RoundedCornerShape(99.dp),
        color = MaterialTheme.colorScheme.surface.copy(alpha = 0.85f),
        modifier = Modifier.clickable(onClick = onClick)
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Box(
                modifier = Modifier
                    .size(8.dp)
                    .clip(CircleShape)
                    .background(color)
            )
            Spacer(Modifier.width(5.dp))
            Text(text = label, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
        }
    }
}

private fun copyToClipboard(context: Context, text: String) {
    val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
    cm.setPrimaryClip(ClipData.newPlainText("HFUT-AI4S", text))
}

private fun openUrl(context: Context, url: String) {
    try {
        context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
    } catch (_: Exception) {
    }
}
