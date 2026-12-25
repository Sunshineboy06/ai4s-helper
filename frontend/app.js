const DEFAULT_UPSTREAM =
  "https://webvpn.hfut.edu.cn/http/77726476706e69737468656265737421a1a013d2746126022a5bc7fec802";
const LEARNING_OS_HFUT_URL = "https://learningos2026.xyz/hfut/";
const LEARNING_OS_HOME_URL = "https://learningos2026.xyz/";
const IS_MAC = /mac/i.test(navigator.platform || navigator.userAgent || "");

const tauriCore = window.__TAURI__?.core;
const tauriEvent = window.__TAURI__?.event;

async function invoke(cmd, args = {}) {
  if (!tauriCore?.invoke) {
    throw new Error("未检测到桌面运行时环境");
  }
  return tauriCore.invoke(cmd, args);
}

const el = {
  // Sidebar status
  proxyDot: document.getElementById("proxyDot"),
  sidebarStatusTitle: document.getElementById("sidebarStatusTitle"),
  proxyPillText: document.getElementById("proxyPillText"),
  navLogCount: document.getElementById("navLogCount"),

  // Hero banner
  heroStage: document.getElementById("heroStage"),
  heroChipText: document.getElementById("heroChipText"),
  heroTitle: document.getElementById("heroTitle"),
  heroSub: document.getElementById("heroSub"),
  proxyErrorBanner: document.getElementById("proxyErrorBanner"),

  // 3-Step Blocks
  step1Block: document.getElementById("step1Block"),
  step1Badge: document.getElementById("step1Badge"),
  step1Tag: document.getElementById("step1Tag"),
  step1Desc: document.getElementById("step1Desc"),
  sessionMeta: document.getElementById("sessionMeta"),
  ticketPreview: document.getElementById("ticketPreview"),
  lastVerified: document.getElementById("lastVerified"),
  loginBtn: document.getElementById("loginBtn"),
  checkSessionBtn: document.getElementById("checkSessionBtn"),
  casSavedBar: document.getElementById("casSavedBar"),
  casUserPreview: document.getElementById("casUserPreview"),
  editCasBtn: document.getElementById("editCasBtn"),
  clearCasBtn: document.getElementById("clearCasBtn"),
  casFold: document.getElementById("casFold"),
  casFoldSummary: document.getElementById("casFoldSummary"),
  calmFootNote: document.getElementById("calmFootNote"),
  claudeGuideLead: document.getElementById("claudeGuideLead"),
  casForm: document.getElementById("casForm"),
  casUserInput: document.getElementById("casUserInput"),
  casPassInput: document.getElementById("casPassInput"),
  saveCasBtn: document.getElementById("saveCasBtn"),
  casFeedback: document.getElementById("casFeedback"),

  step2Block: document.getElementById("step2Block"),
  step2Badge: document.getElementById("step2Badge"),
  step2Tag: document.getElementById("step2Tag"),
  step2Desc: document.getElementById("step2Desc"),
  openPlatformBtn: document.getElementById("openPlatformBtn"),
  keyEditor: document.getElementById("keyEditor"),
  retestSavedKeyBtn: document.getElementById("retestSavedKeyBtn"),
  changeKeyBtn: document.getElementById("changeKeyBtn"),
  cancelChangeKeyBtn: document.getElementById("cancelChangeKeyBtn"),
  testForm: document.getElementById("testForm"),
  testKeyInput: document.getElementById("testKeyInput"),
  testSubmitBtn: document.getElementById("testSubmitBtn"),
  saveForSyncCheck: document.getElementById("saveForSyncCheck"),
  clearSyncedKeyBtn: document.getElementById("clearSyncedKeyBtn"),
  syncedSummary: document.getElementById("syncedSummary"),
  syncedKeyPreview: document.getElementById("syncedKeyPreview"),
  syncEndpointValue: document.getElementById("syncEndpointValue"),
  testResult: document.getElementById("testResult"),
  testMsg: document.getElementById("testMsg"),
  modelChips: document.getElementById("modelChips"),

  step3Block: document.getElementById("step3Block"),
  step3Badge: document.getElementById("step3Badge"),
  step3Tag: document.getElementById("step3Tag"),
  step3Desc: document.getElementById("step3Desc"),
  baseUrlValue: document.getElementById("baseUrlValue"),
  jumpGuidesBtn: document.getElementById("jumpGuidesBtn"),
  jumpLearningOsBtn: document.getElementById("jumpLearningOsBtn"),
  quickOpenHfutGuideBtn: document.getElementById("quickOpenHfutGuideBtn"),

  // Client guides & alumni links
  learningosUrl: document.getElementById("learningosUrl"),
  learningosModel: document.getElementById("learningosModel"),
  cherryUrl: document.getElementById("cherryUrl"),
  cherryModel: document.getElementById("cherryModel"),
  chatboxUrl: document.getElementById("chatboxUrl"),
  claudeSnippet: document.getElementById("claudeSnippet"),
  sdkSnippet: document.getElementById("sdkSnippet"),
  openHfutGuideFromTabBtn: document.getElementById("openHfutGuideFromTabBtn"),
  openHfutGuideBtn: document.getElementById("openHfutGuideBtn"),
  openLearningOsHomeBtn: document.getElementById("openLearningOsHomeBtn"),

  // Logs & Stats
  statPort: document.getElementById("statPort"),
  totalRequests: document.getElementById("totalRequests"),
  statSync: document.getElementById("statSync"),
  logList: document.getElementById("logList"),
  clearLogsBtn: document.getElementById("clearLogsBtn"),

  // Settings dialog
  openSettingsBtn: document.getElementById("openSettingsBtn"),
  checkUpdateBtn: document.getElementById("checkUpdateBtn"),
  checkUpdateLabel: document.getElementById("checkUpdateLabel"),
  updateBanner: document.getElementById("updateBanner"),
  updateTitle: document.getElementById("updateTitle"),
  updateNotes: document.getElementById("updateNotes"),
  updateDownloadBtn: document.getElementById("updateDownloadBtn"),
  dismissUpdateBtn: document.getElementById("dismissUpdateBtn"),
  createShortcutBtn: document.getElementById("createShortcutBtn"),
  createShortcutLabel: document.getElementById("createShortcutLabel"),
  quickShortcutBtn: document.getElementById("quickShortcutBtn"),
  settingsDialog: document.getElementById("settingsDialog"),
  settingsForm: document.getElementById("settingsForm"),
  closeSettingsBtn: document.getElementById("closeSettingsBtn"),
  portInput: document.getElementById("portInput"),
  upstreamInput: document.getElementById("upstreamInput"),
  manualCookieInput: document.getElementById("manualCookieInput"),
  applyCookieBtn: document.getElementById("applyCookieBtn"),
  manualCookieFeedback: document.getElementById("manualCookieFeedback"),
  settingsFeedback: document.getElementById("settingsFeedback"),
  logoutBtn: document.getElementById("logoutBtn"),
  resetDefaultBtn: document.getElementById("resetDefaultBtn"),
};

let currentSnapshot = null;
let editingApiKey = false;
let pendingUpdateUrl = "";

// ---- Reusable Accessible Tab Group Helper ----
function bindTabGroup(tabSelector, panelSelector, onBeforeMatch = true) {
  const tabs = Array.from(document.querySelectorAll(tabSelector));
  const panels = Array.from(document.querySelectorAll(panelSelector));

  function select(nextTab, shouldFocus = false) {
    for (const tab of tabs) {
      const active = tab === nextTab;
      tab.setAttribute("aria-selected", String(active));
      tab.tabIndex = active ? 0 : -1;
    }
    for (const panel of panels) {
      const active = panel.getAttribute("aria-labelledby") === nextTab.id;
      if (active) {
        panel.removeAttribute("hidden");
        panel.tabIndex = 0;
      } else {
        panel.setAttribute("hidden", "until-found");
        panel.removeAttribute("tabindex");
      }
    }
    if (shouldFocus) nextTab.focus();
  }

  for (const tab of tabs) {
    tab.addEventListener("click", () => select(tab));
    tab.addEventListener("keydown", (event) => {
      const idx = tabs.indexOf(tab);
      let targetIdx = null;
      if (event.key === "ArrowRight" || event.key === "ArrowDown") {
        targetIdx = (idx + 1) % tabs.length;
      } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
        targetIdx = (idx - 1 + tabs.length) % tabs.length;
      } else if (event.key === "Home") {
        targetIdx = 0;
      } else if (event.key === "End") {
        targetIdx = tabs.length - 1;
      }
      if (targetIdx !== null) {
        event.preventDefault();
        select(tabs[targetIdx], true);
      }
    });
  }

  if (onBeforeMatch) {
    for (const panel of panels) {
      panel.addEventListener("beforematch", () => {
        const owner = document.getElementById(panel.getAttribute("aria-labelledby"));
        if (owner) select(owner);
      });
    }
  }

  return { selectById: (id) => { const t = document.getElementById(id); if (t) select(t); } };
}

const mainNav = bindTabGroup(".nav-list [role='tab']", ".main-canvas > [role='tabpanel']");
bindTabGroup(".seg-tabs [role='tab']", "#view-guides [role='tabpanel']");

// ---- Render Snapshot ----
function renderSnapshot(snap) {
  currentSnapshot = snap;
  const port = snap.port || 8787;
  const origin = `http://127.0.0.1:${port}`;
  const v1Url = `${origin}/v1`;
  const defaultModel = snap.synced_default_model || "DeepSeek-V4.1-Flash";

  // Dynamic URLs & Snippets
  el.baseUrlValue.textContent = v1Url;
  el.syncEndpointValue.textContent = `127.0.0.1:${port}/local/sync`;
  el.learningosUrl.textContent = v1Url;
  el.learningosModel.textContent = defaultModel;
  el.cherryUrl.textContent = v1Url;
  el.cherryModel.textContent = defaultModel;
  el.chatboxUrl.textContent = v1Url;
  el.claudeSnippet.textContent = IS_MAC
    ? `export ANTHROPIC_BASE_URL="${origin}"
export ANTHROPIC_AUTH_TOKEN="粘贴你的sk密钥"
export ANTHROPIC_MODEL="${defaultModel}"
claude`
    : `$env:ANTHROPIC_BASE_URL="${origin}"
$env:ANTHROPIC_AUTH_TOKEN="粘贴你的sk密钥"
$env:ANTHROPIC_MODEL="${defaultModel}"
claude`;
  el.sdkSnippet.textContent =
`from openai import OpenAI

client = OpenAI(
    base_url="${v1Url}",
    api_key="粘贴你的sk密钥",
)
resp = client.chat.completions.create(
    model="${defaultModel}",
    messages=[{"role": "user", "content": "你好"}],
)
print(resp.choices[0].message.content)`;

  // Proxy status & stats
  el.proxyPillText.textContent = `127.0.0.1:${port}`;
  el.statPort.textContent = `127.0.0.1:${port}`;
  el.totalRequests.textContent = String(snap.total_requests ?? 0);
  el.statSync.textContent = snap.has_api_key ? "已同步就绪" : "未保存密钥";

  if (snap.logs?.length) {
    el.navLogCount.hidden = false;
    el.navLogCount.textContent = String(snap.logs.length);
  } else {
    el.navLogCount.hidden = true;
  }

  if (!snap.proxy_running && snap.proxy_error) {
    el.proxyErrorBanner.textContent = snap.proxy_error;
    el.proxyErrorBanner.hidden = false;
  } else {
    el.proxyErrorBanner.hidden = true;
  }

  const isConnected = snap.session_state === "connected";
  const isLoggingIn = snap.session_state === "logging_in";
  const isExpired = snap.session_state === "expired";

  // Hero stage & sidebar dot
  el.heroStage.dataset.state = snap.session_state;
  el.heroChipText.textContent = snap.proxy_running
    ? `本机服务运行中 · 127.0.0.1:${port}`
    : `端口 ${port} 未启动`;

  if (isConnected) {
    el.proxyDot.className = "status-dot is-ok";
    el.sidebarStatusTitle.textContent = "WebVPN 已连接";
    if (snap.has_api_key) {
      el.heroTitle.textContent = "一切就绪，现在可以开始使用了";
      el.heroSub.textContent = "校外通道畅通，密钥已保存在本机。打开 Learning OS 即可自动同步，或复制下方地址填进其他工具。";
    } else {
      el.heroTitle.textContent = "WebVPN 已连通，填入密钥就能用";
      el.heroSub.textContent = "第 1 步已完成！接着在第 2 步粘贴学校 AI4S 平台的 sk- 密钥验证，即可自动同步给 Learning OS。";
    }
  } else if (isLoggingIn) {
    el.proxyDot.className = "status-dot is-warn";
    el.sidebarStatusTitle.textContent = "正在登录…";
    el.heroTitle.textContent = "请在弹出窗口中完成合工大登录";
    el.heroSub.textContent = "完成统一身份认证后，登录窗口会自动关闭并接管本机代理。";
  } else if (isExpired) {
    el.proxyDot.className = "status-dot is-err";
    el.sidebarStatusTitle.textContent = "会话已过期";
    el.heroTitle.textContent = "WebVPN 会话已过期，点一下即可续期";
    el.heroSub.textContent = "重新完成一次统一身份认证即可恢复，已配置好的 Learning OS 和其他客户端无需修改。";
  } else {
    el.proxyDot.className = "status-dot";
    el.sidebarStatusTitle.textContent = "等待登录";
    el.heroTitle.textContent = "三步连上学校 AI4S，校外也能免费用大模型";
    el.heroSub.textContent = "免申请客户端 VPN、免手动抓包。按下面 1 → 2 → 3 顺序操作，约 30 秒即可接入 Learning OS 或其他 AI 工具。";
  }

  // Step 1 state
  el.ticketPreview.textContent = snap.ticket_preview || "——";
  el.lastVerified.textContent = snap.last_verified_at || "——";
  if (isConnected) {
    el.step1Block.dataset.step = "done";
    el.step1Badge.textContent = "✓";
    el.step1Tag.textContent = "已完成";
    el.step1Desc.textContent = "合工大 WebVPN 校外通道已接通，后台每 8 分钟自动探活续期。";
    el.sessionMeta.hidden = false;
    el.loginBtn.textContent = "重新登录";
    el.loginBtn.className = "pill pill-subtle";
    el.checkSessionBtn.hidden = false;
  } else if (isExpired) {
    el.step1Block.dataset.step = "error";
    el.step1Badge.textContent = "!";
    el.step1Tag.textContent = "需重新登录";
    el.step1Desc.textContent = "学校 WebVPN 会话已失效，请重新完成一次统一身份认证。";
    el.sessionMeta.hidden = false;
    el.loginBtn.textContent = "一键重新登录";
    el.loginBtn.className = "pill pill-primary";
    el.checkSessionBtn.hidden = false;
  } else {
    el.step1Block.dataset.step = "active";
    el.step1Badge.textContent = "1";
    el.step1Tag.textContent = isLoggingIn ? "登录中…" : "当前步骤";
    el.step1Desc.textContent = "点击右侧按钮，在弹出的学校统一身份认证窗口登录；认证通过后窗口会自动关闭。";
    el.sessionMeta.hidden = !snap.has_ticket;
    el.loginBtn.textContent = isLoggingIn ? "切到登录窗口" : "登录 WebVPN";
    el.loginBtn.className = "pill pill-primary";
    el.checkSessionBtn.hidden = true;
  }

  // CAS saved credentials UI
  if (snap.has_cas_credentials) {
    el.casSavedBar.hidden = false;
    el.casUserPreview.textContent = snap.cas_username_preview || "••••";
    if (!el.casFold.open) {
      el.casFold.hidden = true;
    }
  } else {
    el.casSavedBar.hidden = true;
    el.casFold.hidden = false;
  }

  // Step 2 state (collapse input once saved — user only needs to enter sk- once)
  if (snap.has_api_key) {
    el.step2Block.dataset.step = "done";
    el.step2Badge.textContent = "✓";
    el.step2Tag.textContent = "已保存 · 自动同步";
    el.step2Desc.textContent = "你的 AI4S 密钥已加密存在本机，后续启动自动复用并同步给 Learning OS，无需重复输入。";
    el.syncedSummary.hidden = false;
    el.syncedKeyPreview.textContent = snap.api_key_preview || "sk-••••";
    el.keyEditor.hidden = !editingApiKey;
    el.cancelChangeKeyBtn.hidden = !editingApiKey;
  } else if (isConnected) {
    editingApiKey = false;
    el.step2Block.dataset.step = "active";
    el.step2Badge.textContent = "2";
    el.step2Tag.textContent = "当前步骤";
    el.step2Desc.textContent = "点右侧打开学校 AI4S 平台复制 sk- 密钥，填一次验证保存后即可长期复用。";
    el.syncedSummary.hidden = true;
    el.keyEditor.hidden = false;
    el.cancelChangeKeyBtn.hidden = true;
  } else {
    editingApiKey = false;
    el.step2Block.dataset.step = "pending";
    el.step2Badge.textContent = "2";
    el.step2Tag.textContent = "第二步";
    el.step2Desc.textContent = "点右侧打开学校 AI4S 平台复制 sk- 密钥，验证保存后后续自动复用并同步给 Learning OS。";
    el.syncedSummary.hidden = true;
    el.keyEditor.hidden = false;
    el.cancelChangeKeyBtn.hidden = true;
  }

  // Step 3 state
  if (isConnected && snap.total_requests > 0) {
    el.step3Block.dataset.step = "done";
    el.step3Badge.textContent = "✓";
    el.step3Tag.textContent = "已成功转发";
    el.step3Desc.textContent = `本地网关已正常转发 ${snap.total_requests} 次请求，你可以放心在客户端中持续使用。`;
  } else if (isConnected && snap.has_api_key) {
    el.step3Block.dataset.step = "active";
    el.step3Badge.textContent = "3";
    el.step3Tag.textContent = "去使用";
    el.step3Desc.textContent = "打开 Learning OS 自动同步，或复制下方本机地址填进你常用的 AI 客户端。";
  } else {
    el.step3Block.dataset.step = "pending";
    el.step3Badge.textContent = "3";
    el.step3Tag.textContent = "第三步";
    el.step3Desc.textContent = "复制下方本机地址填进 Learning OS、Cherry Studio、Chatbox 或 Claude Code；最小化到托盘后持续生效。";
  }

  renderLogs(snap.logs || []);
}

function renderLogs(logs) {
  el.logList.textContent = "";
  if (!logs.length) {
    const empty = document.createElement("p");
    empty.className = "empty-log";
    empty.textContent = "尚无请求。完成「开始使用」并在客户端发送一条消息后，这里会实时出现转发记录。";
    el.logList.append(empty);
    return;
  }

  const frag = document.createDocumentFragment();
  for (const item of logs) {
    const row = document.createElement("div");
    row.className = "log-row";
    row.title = item.note || "";

    const time = document.createElement("span");
    time.className = "log-time";
    time.textContent = item.time;

    const method = document.createElement("span");
    method.className = "log-method";
    method.textContent = item.method;

    const path = document.createElement("span");
    path.className = "log-path";
    path.textContent = item.note && item.note !== "正常" ? `${item.path} · ${item.note}` : item.path;

    const status = document.createElement("span");
    const statusClass = item.status >= 500 ? "s5xx" : item.status >= 400 ? "s4xx" : "s2xx";
    status.className = `log-status ${statusClass}`;
    status.textContent = String(item.status);

    const ms = document.createElement("span");
    ms.className = "log-ms";
    ms.textContent = `${item.duration_ms}ms`;

    row.append(time, method, path, status, ms);
    frag.append(row);
  }
  el.logList.append(frag);
}

// ---- Copy Button (Invoker Commands + fallback) ----
const copyTimers = new WeakMap();
let lastCopyMessage = "";

function legacyCopy(text) {
  const previousFocus = document.activeElement;
  const field = Object.assign(document.createElement("textarea"), { value: text });
  field.setAttribute("readonly", "");
  field.style.cssText = "position:fixed;inset-block-start:0;opacity:0";
  document.body.append(field);
  field.select();
  try {
    return document.execCommand("copy");
  } finally {
    field.remove();
    previousFocus?.focus({ preventScroll: true });
  }
}

function reportCopy(button, ok) {
  const tip = button.nextElementSibling;
  clearTimeout(copyTimers.get(button));
  button.removeAttribute("data-copied");
  button.removeAttribute("data-failed");
  let message = ok ? "已复制" : "复制失败";
  if (message === lastCopyMessage) message += "\u00A0";
  lastCopyMessage = message;

  if (tip) tip.textContent = "";
  void button.offsetWidth;
  button.setAttribute(ok ? "data-copied" : "data-failed", "");
  requestAnimationFrame(() => {
    if (tip) tip.textContent = message;
  });
  copyTimers.set(
    button,
    setTimeout(() => {
      button.removeAttribute("data-copied");
      button.removeAttribute("data-failed");
      if (tip) tip.textContent = "";
    }, 1800)
  );
}

async function performCopy(button, target) {
  const text = target.matches("input, textarea") ? target.value : target.innerText.trim();
  if (!text) return;
  try {
    await navigator.clipboard.writeText(text);
    reportCopy(button, true);
  } catch {
    reportCopy(button, legacyCopy(text));
  }
}

if ("CommandEvent" in window) {
  document.addEventListener(
    "command",
    (event) => {
      if (event.command === "--copy" && event.source && event.target) {
        performCopy(event.source, event.target);
      }
    },
    true
  );
} else {
  document.addEventListener("click", (event) => {
    if (event.defaultPrevented) return;
    const button = event.target.closest('button[command="--copy"]');
    if (!button) return;
    const target = document.getElementById(button.getAttribute("commandfor"));
    if (target) performCopy(button, target);
  });
}

// ---- Actions ----
async function openExternal(url) {
  try {
    await invoke("open_external_url", { url });
  } catch (err) {
    alert(String(err));
  }
}

el.loginBtn.addEventListener("click", async () => {
  try {
    await invoke("open_login_window");
  } catch (err) {
    alert(String(err));
  }
});

el.openPlatformBtn.addEventListener("click", async () => {
  try {
    await invoke("open_platform_window");
  } catch (err) {
    alert(String(err));
  }
});

function showUpdateBanner(info) {
  if (!info || !info.has_update) return;
  pendingUpdateUrl = info.download_url || info.release_page || LEARNING_OS_HFUT_URL;
  el.updateTitle.textContent = `发现新版本 v${info.latest_version}（当前 v${info.current_version} · ${info.platform_label}）`;
  el.updateNotes.textContent = info.notes || "点击右侧按钮前往下载最新安装包。";
  el.updateBanner.hidden = false;
}

el.updateDownloadBtn.addEventListener("click", () => {
  if (pendingUpdateUrl) openExternal(pendingUpdateUrl);
});

el.dismissUpdateBtn.addEventListener("click", () => {
  el.updateBanner.hidden = true;
});

el.checkUpdateBtn.addEventListener("click", async () => {
  el.checkUpdateBtn.disabled = true;
  const oldText = el.checkUpdateLabel.textContent;
  el.checkUpdateLabel.textContent = "检查中…";
  try {
    const info = await invoke("check_update");
    if (info.has_update) {
      showUpdateBanner(info);
      el.checkUpdateLabel.textContent = `发现 v${info.latest_version}`;
    } else {
      el.checkUpdateLabel.textContent = `已是最新 v${info.current_version}`;
    }
    setTimeout(() => {
      el.checkUpdateLabel.textContent = oldText;
      el.checkUpdateBtn.disabled = false;
    }, 2600);
  } catch {
    el.checkUpdateLabel.textContent = "暂未发布新版";
    setTimeout(() => {
      el.checkUpdateLabel.textContent = oldText;
      el.checkUpdateBtn.disabled = false;
    }, 2400);
  }
});

async function handleCreateShortcut(triggerBtn, labelEl) {
  triggerBtn.disabled = true;
  const oldText = labelEl.textContent;
  labelEl.textContent = "创建中…";
  try {
    await invoke("create_desktop_shortcut");
    labelEl.textContent = "已创建到桌面 ✓";
    setTimeout(() => {
      labelEl.textContent = oldText;
      triggerBtn.disabled = false;
    }, 2400);
  } catch (err) {
    alert(String(err));
    labelEl.textContent = oldText;
    triggerBtn.disabled = false;
  }
}

el.createShortcutBtn.addEventListener("click", () =>
  handleCreateShortcut(el.createShortcutBtn, el.createShortcutLabel)
);
el.quickShortcutBtn.addEventListener("click", () =>
  handleCreateShortcut(el.quickShortcutBtn, el.quickShortcutBtn)
);

el.jumpGuidesBtn.addEventListener("click", () => mainNav.selectById("nav-guides"));
el.jumpLearningOsBtn.addEventListener("click", () => mainNav.selectById("nav-learningos"));
el.quickOpenHfutGuideBtn.addEventListener("click", () => openExternal(LEARNING_OS_HFUT_URL));
el.openHfutGuideFromTabBtn.addEventListener("click", () => openExternal(LEARNING_OS_HFUT_URL));
el.openHfutGuideBtn.addEventListener("click", () => openExternal(LEARNING_OS_HFUT_URL));
el.openLearningOsHomeBtn.addEventListener("click", () => openExternal(LEARNING_OS_HOME_URL));

el.checkSessionBtn.addEventListener("click", async () => {
  el.checkSessionBtn.disabled = true;
  const old = el.checkSessionBtn.textContent;
  el.checkSessionBtn.textContent = "检查中…";
  try {
    renderSnapshot(await invoke("check_session_now"));
  } catch (err) {
    alert(String(err));
  } finally {
    el.checkSessionBtn.disabled = false;
    el.checkSessionBtn.textContent = old;
  }
});

function renderTestResult(res) {
  el.testResult.hidden = false;
  el.testResult.className = `test-feedback ${res.ok ? "ok" : "err"}`;
  el.testMsg.textContent = res.ok
    ? `${res.message}（延迟 ${res.latency_ms} ms，共 ${res.models.length} 个模型，点击可复制）`
    : `验证失败（HTTP ${res.status}，${res.latency_ms} ms）：${res.message}`;
  el.modelChips.textContent = "";

  for (const modelId of res.models || []) {
    const chip = document.createElement("button");
    chip.type = "button";
    chip.className = "model-chip";
    chip.textContent = modelId;
    chip.title = "点击复制模型名称";
    chip.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(modelId);
      } catch {
        legacyCopy(modelId);
      }
      const prev = chip.textContent;
      chip.textContent = `已复制 ${modelId}`;
      setTimeout(() => (chip.textContent = prev), 1200);
    });
    el.modelChips.append(chip);
  }
}

el.casForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  const username = el.casUserInput.value.trim();
  const password = el.casPassInput.value;
  if (!username || !password) return;
  el.saveCasBtn.disabled = true;
  el.casFeedback.textContent = "正在加密保存…";
  el.casFeedback.className = "inline-feedback";
  try {
    const snap = await invoke("save_cas_credentials", { username, password });
    el.casUserInput.value = "";
    el.casPassInput.value = "";
    el.casFold.open = false;
    el.casFeedback.textContent = "";
    renderSnapshot(snap);
  } catch (err) {
    el.casFeedback.textContent = String(err);
    el.casFeedback.className = "inline-feedback err";
  } finally {
    el.saveCasBtn.disabled = false;
  }
});

el.editCasBtn.addEventListener("click", () => {
  el.casFold.hidden = false;
  el.casFold.open = true;
  el.casUserInput.focus();
});

el.clearCasBtn.addEventListener("click", async () => {
  try {
    el.casFold.open = false;
    renderSnapshot(await invoke("clear_cas_credentials"));
  } catch (err) {
    alert(String(err));
  }
});

el.changeKeyBtn.addEventListener("click", () => {
  editingApiKey = true;
  if (currentSnapshot) renderSnapshot(currentSnapshot);
  el.testKeyInput.focus();
});

el.cancelChangeKeyBtn.addEventListener("click", () => {
  editingApiKey = false;
  el.testKeyInput.value = "";
  if (currentSnapshot) renderSnapshot(currentSnapshot);
});

el.retestSavedKeyBtn.addEventListener("click", async () => {
  el.retestSavedKeyBtn.disabled = true;
  const oldText = el.retestSavedKeyBtn.textContent;
  el.retestSavedKeyBtn.textContent = "测试中…";
  el.testResult.hidden = false;
  el.testResult.className = "test-feedback";
  el.testMsg.textContent = "正在使用已保存的密钥测试连通性…";
  el.modelChips.textContent = "";
  try {
    const res = await invoke("test_saved_api_key");
    renderTestResult(res);
  } catch (err) {
    el.testResult.className = "test-feedback err";
    el.testMsg.textContent = String(err);
  } finally {
    el.retestSavedKeyBtn.disabled = false;
    el.retestSavedKeyBtn.textContent = oldText;
  }
});

el.testForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  const apiKey = el.testKeyInput.value.trim();
  if (!apiKey) {
    el.testKeyInput.focus();
    return;
  }
  el.testSubmitBtn.disabled = true;
  el.testSubmitBtn.textContent = "验证中…";
  el.testResult.hidden = false;
  el.testResult.className = "test-feedback";
  el.testMsg.textContent = "正在通过本机代理验证密钥并拉取可用模型…";
  el.modelChips.textContent = "";

  try {
    const res = await invoke("test_api_key", {
      apiKey,
      saveForSync: el.saveForSyncCheck.checked,
    });
    if (res.ok && res.saved_for_sync) {
      el.testKeyInput.value = "";
      editingApiKey = false;
      renderSnapshot(await invoke("get_status"));
    }
    renderTestResult(res);
  } catch (err) {
    el.testResult.className = "test-feedback err";
    el.testMsg.textContent = String(err);
  } finally {
    el.testSubmitBtn.disabled = false;
    el.testSubmitBtn.textContent = "验证并保存";
  }
});

el.clearSyncedKeyBtn.addEventListener("click", async () => {
  try {
    editingApiKey = false;
    renderSnapshot(await invoke("clear_synced_key"));
  } catch (err) {
    alert(String(err));
  }
});

el.clearLogsBtn.addEventListener("click", async () => {
  try {
    renderSnapshot(await invoke("clear_logs"));
  } catch (err) {
    console.error(err);
  }
});

// ---- Settings Dialog ----
el.openSettingsBtn.addEventListener("click", () => {
  if (currentSnapshot) {
    el.portInput.value = String(currentSnapshot.port);
    el.upstreamInput.value = currentSnapshot.upstream_url;
  }
  el.settingsFeedback.textContent = "";
  el.settingsFeedback.className = "inline-feedback";
  el.manualCookieFeedback.textContent = "";
  el.manualCookieFeedback.className = "inline-feedback";
  el.manualCookieInput.value = "";
  el.settingsDialog.showModal();
});

el.closeSettingsBtn.addEventListener("click", () => el.settingsDialog.close());

el.resetDefaultBtn.addEventListener("click", () => {
  el.portInput.value = "8787";
  el.upstreamInput.value = DEFAULT_UPSTREAM;
});

el.settingsForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  const port = Number(el.portInput.value);
  const upstreamUrl = el.upstreamInput.value.trim();
  el.settingsFeedback.textContent = "正在保存并应用…";
  el.settingsFeedback.className = "inline-feedback";
  try {
    renderSnapshot(await invoke("update_settings", { input: { port, upstream_url: upstreamUrl } }));
    el.settingsFeedback.textContent = "设置已保存并生效。";
    el.settingsFeedback.className = "inline-feedback ok";
    setTimeout(() => el.settingsDialog.close(), 450);
  } catch (err) {
    el.settingsFeedback.textContent = String(err);
    el.settingsFeedback.className = "inline-feedback err";
  }
});

el.applyCookieBtn.addEventListener("click", async () => {
  const ticket = el.manualCookieInput.value.trim();
  if (!ticket) {
    el.manualCookieInput.focus();
    return;
  }
  el.applyCookieBtn.disabled = true;
  el.manualCookieFeedback.textContent = "正在校验…";
  el.manualCookieFeedback.className = "inline-feedback";
  try {
    renderSnapshot(await invoke("set_manual_cookie", { ticket }));
    el.manualCookieFeedback.textContent = "校验通过！会话已连接。";
    el.manualCookieFeedback.className = "inline-feedback ok";
    el.manualCookieInput.value = "";
  } catch (err) {
    el.manualCookieFeedback.textContent = String(err);
    el.manualCookieFeedback.className = "inline-feedback err";
  } finally {
    el.applyCookieBtn.disabled = false;
  }
});

el.logoutBtn.addEventListener("click", async () => {
  try {
    renderSnapshot(await invoke("logout_session"));
    el.settingsFeedback.textContent = "已清除当前登录态。";
    el.settingsFeedback.className = "inline-feedback ok";
  } catch (err) {
    el.settingsFeedback.textContent = String(err);
    el.settingsFeedback.className = "inline-feedback err";
  }
});

async function bootstrap() {
  if (IS_MAC) {
    if (el.casFoldSummary) {
      el.casFoldSummary.textContent = "记住学号和密码，下次重登自动填入（macOS 钥匙串加密存本机，不上传）";
    }
    if (el.calmFootNote) {
      el.calmFootNote.textContent = "关闭窗口后会隐藏到顶部菜单栏并在后台持续服务；点击 Dock 或顶部菜单栏图标可重新打开，菜单栏里可完全退出。";
    }
    if (el.claudeGuideLead) {
      el.claudeGuideLead.innerHTML = '合工大 AI4S 平台原生支持 <code>/v1/messages</code>，在终端（zsh / bash）中设置以下环境变量后直接运行 <code>claude</code>：';
    }
  }
  try {
    renderSnapshot(await invoke("get_status"));
    if (tauriEvent?.listen) {
      await tauriEvent.listen("proxy-status-updated", (event) => {
        if (event.payload) renderSnapshot(event.payload);
      });
      await tauriEvent.listen("update-available", (event) => {
        if (event.payload) showUpdateBanner(event.payload);
      });
    }
  } catch (err) {
    el.sidebarStatusTitle.textContent = "预览模式";
    console.error("Bootstrap error:", err);
  }
}

bootstrap();
