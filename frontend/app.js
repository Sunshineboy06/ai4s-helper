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
  // Sidebar
  proxyDot: document.getElementById("proxyDot"),
  sidebarStatusTitle: document.getElementById("sidebarStatusTitle"),
  proxyPillText: document.getElementById("proxyPillText"),
  navLogCount: document.getElementById("navLogCount"),

  // Update banner & utilities
  checkUpdateBtn: document.getElementById("checkUpdateBtn"),
  checkUpdateLabel: document.getElementById("checkUpdateLabel"),
  updateBanner: document.getElementById("updateBanner"),
  updateTitle: document.getElementById("updateTitle"),
  updateNotes: document.getElementById("updateNotes"),
  updateDownloadBtn: document.getElementById("updateDownloadBtn"),
  dismissUpdateBtn: document.getElementById("dismissUpdateBtn"),
  createShortcutBtn: document.getElementById("createShortcutBtn"),
  createShortcutLabel: document.getElementById("createShortcutLabel"),
  openSettingsBtn: document.getElementById("openSettingsBtn"),

  // Hero
  heroStage: document.getElementById("heroStage"),
  heroChipText: document.getElementById("heroChipText"),
  heroTitle: document.getElementById("heroTitle"),
  heroSub: document.getElementById("heroSub"),
  proxyErrorBanner: document.getElementById("proxyErrorBanner"),
  calmFootNote: document.getElementById("calmFootNote"),

  // Step 1
  step1Block: document.getElementById("step1Block"),
  step1Badge: document.getElementById("step1Badge"),
  step1Tag: document.getElementById("step1Tag"),
  step1Desc: document.getElementById("step1Desc"),
  sessionMeta: document.getElementById("sessionMeta"),
  ticketPreview: document.getElementById("ticketPreview"),
  lastVerified: document.getElementById("lastVerified"),
  loginBtn: document.getElementById("loginBtn"),
  checkSessionBtn: document.getElementById("checkSessionBtn"),
  rememberCasCheck: document.getElementById("rememberCasCheck"),
  rememberCasLabel: document.getElementById("rememberCasLabel"),
  casSavedBar: document.getElementById("casSavedBar"),
  casUserPreview: document.getElementById("casUserPreview"),
  editCasBtn: document.getElementById("editCasBtn"),
  clearCasBtn: document.getElementById("clearCasBtn"),
  casFold: document.getElementById("casFold"),
  casFoldSummary: document.getElementById("casFoldSummary"),
  casForm: document.getElementById("casForm"),
  casUserInput: document.getElementById("casUserInput"),
  casPassInput: document.getElementById("casPassInput"),
  saveCasBtn: document.getElementById("saveCasBtn"),
  casFeedback: document.getElementById("casFeedback"),

  // Step 2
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

  // Step 3
  step3Block: document.getElementById("step3Block"),
  step3Badge: document.getElementById("step3Badge"),
  step3Tag: document.getElementById("step3Tag"),
  step3Desc: document.getElementById("step3Desc"),
  baseUrlValue: document.getElementById("baseUrlValue"),
  jumpGuidesBtn: document.getElementById("jumpGuidesBtn"),
  jumpLearningOsBtn: document.getElementById("jumpLearningOsBtn"),
  quickShortcutBtn: document.getElementById("quickShortcutBtn"),

  // Guides (Learning OS, Claude Code, Codex, DeepSeek Harness, WorkBuddy, More)
  guideModelPills: document.getElementById("guideModelPills"),
  modelSwitcherNote: document.getElementById("modelSwitcherNote"),
  guideKeyPreview: document.getElementById("guideKeyPreview"),
  guideKeyAutoHint: document.getElementById("guideKeyAutoHint"),
  goSaveKeyBtn: document.getElementById("goSaveKeyBtn"),
  guideCopyKeyBtn: document.getElementById("guideCopyKeyBtn"),
  altModels: document.getElementById("altModels"),
  learningosUrl: document.getElementById("learningosUrl"),
  learningosModel: document.getElementById("learningosModel"),
  claudeGuideLead: document.getElementById("claudeGuideLead"),
  claudeTermLabel: document.getElementById("claudeTermLabel"),
  claudeSnippet: document.getElementById("claudeSnippet"),
  claudeSettingsSnippet: document.getElementById("claudeSettingsSnippet"),
  codexConfigSnippet: document.getElementById("codexConfigSnippet"),
  codexEnvLabel: document.getElementById("codexEnvLabel"),
  codexEnvSnippet: document.getElementById("codexEnvSnippet"),
  codexCliLabel: document.getElementById("codexCliLabel"),
  codexCliSnippet: document.getElementById("codexCliSnippet"),
  dshBaseUrl: document.getElementById("dshBaseUrl"),
  dshModelId: document.getElementById("dshModelId"),
  dshContextWindow: document.getElementById("dshContextWindow"),
  dshMaxTokens: document.getElementById("dshMaxTokens"),
  dshInputTypes: document.getElementById("dshInputTypes"),
  dshEfforts: document.getElementById("dshEfforts"),
  workbuddyUrl: document.getElementById("workbuddyUrl"),
  workbuddyModel: document.getElementById("workbuddyModel"),
  cherryUrl: document.getElementById("cherryUrl"),
  sdkSnippet: document.getElementById("sdkSnippet"),
  openHfutGuideFromTabBtn: document.getElementById("openHfutGuideFromTabBtn"),

  // Learning OS & Ice Stage
  openHfutGuideBtn: document.getElementById("openHfutGuideBtn"),
  openLearningOsHomeBtn: document.getElementById("openLearningOsHomeBtn"),
  iceCanvas: document.getElementById("iceCanvas"),
  iceFallbackImg: document.getElementById("iceFallbackImg"),
  iceGreetBtn: document.getElementById("iceGreetBtn"),
  iceGreetingText: document.getElementById("iceGreetingText"),

  // Logs & Stats
  statPort: document.getElementById("statPort"),
  totalRequests: document.getElementById("totalRequests"),
  totalInputTokens: document.getElementById("totalInputTokens"),
  totalOutputTokens: document.getElementById("totalOutputTokens"),
  logList: document.getElementById("logList"),
  specModelId: document.getElementById("specModelId"),
  specRoleTag: document.getElementById("specRoleTag"),
  specGrid: document.getElementById("specGrid"),
  specPitfall: document.getElementById("specPitfall"),
  workbuddyChecklist: document.getElementById("workbuddyChecklist"),
  clearLogsBtn: document.getElementById("clearLogsBtn"),

  // Settings dialog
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

  // First-launch shortcut prompt
  firstShortcutDialog: document.getElementById("firstShortcutDialog"),
  firstShortcutFeedback: document.getElementById("firstShortcutFeedback"),
  confirmFirstShortcutBtn: document.getElementById("confirmFirstShortcutBtn"),
  skipFirstShortcutBtn: document.getElementById("skipFirstShortcutBtn"),
};

const PLATFORM_MODELS = [
  "DeepSeek-V4.1-Flash",
  "GLM-5.3",
  "GLM-5.3-Flash",
  "Qwen3.8-Flash",
];
const MODEL_SPECS = {
  "DeepSeek-V4.1-Flash": {
    role: "全能多模态 · 高速主力",
    context: "1M (1,048,576)",
    maxOutput: "256K+（建议填 65536）",
    vision: { text: "支持（文本 + 图片）", cls: "is-ok" },
    thinking: { text: "默认开启 · 允许关闭", cls: "is-ok" },
    efforts: "none / low / high / max（默认 high）",
    tools: { text: "原生支持工具调用 & JSON", cls: "is-ok" },
    pitfall: "避坑提示：WorkBuddy 请取消勾选「OpenAI Responses API」改走标准 Chat Completions；日常对话、代码与识图首选此模型。",
    calmPitfall: true,
    wb: {
      toolCall: true,
      vision: true,
      thinking: true,
      thinkingOnly: false,
      allowDisableThinking: true,
      efforts: ["低", "高", "极致"],
      defaultEffort: "高",
      maxInputTokens: "131072（或 262144）",
      maxOutputTokens: "65536",
    },
    codexEffort: "high",
    dsh: { contextWindow: "131072", maxTokens: "65536", image: true, efforts: "low / high / max" },
    sdkEffort: "high",
  },
  "GLM-5.3": {
    role: "旗舰推理 · 复杂工程与代码",
    context: "1M (1,048,576)",
    maxOutput: "128K (131,072)",
    vision: { text: "不支持（仅文本，勿传图）", cls: "is-no" },
    thinking: { text: "强制常开 · 禁止关闭", cls: "is-warn" },
    efforts: "low / high / max（默认 max）",
    tools: { text: "原生支持长程 Agent 工具调用", cls: "is-ok" },
    pitfall: "重要避坑：GLM-5.3 思考模式不可关闭（传入 thinking.type=disabled 会直接报错），且不支持图片输入！在 WorkBuddy 中必须勾选「仅思考模式」、取消「允许关闭思考」与「图片输入」。",
    calmPitfall: false,
    wb: {
      toolCall: true,
      vision: false,
      thinking: true,
      thinkingOnly: true,
      allowDisableThinking: false,
      efforts: ["低", "高", "极致"],
      defaultEffort: "极致",
      maxInputTokens: "131072",
      maxOutputTokens: "65536",
    },
    codexEffort: "high",
    dsh: { contextWindow: "131072", maxTokens: "65536", image: false, efforts: "low / high / max" },
    sdkEffort: "max",
  },
  "GLM-5.3-Flash": {
    role: "原生多模态 · 视觉编程高速版",
    context: "1M (1,048,576)",
    maxOutput: "128K (131,072)",
    vision: { text: "支持（文本 + 图片 + 视频 + 文档）", cls: "is-ok" },
    thinking: { text: "支持思考 · 可调强度", cls: "is-ok" },
    efforts: "low / high / max（默认 max）",
    tools: { text: "原生支持工具调用 & GUI 视觉", cls: "is-ok" },
    pitfall: "使用建议：需要给 GLM 传 UI 截图、板书图片或图表时，请选择 GLM-5.3-Flash（不要选纯文本版 GLM-5.3）；WorkBuddy 同样取消「OpenAI Responses API」。",
    calmPitfall: true,
    wb: {
      toolCall: true,
      vision: true,
      thinking: true,
      thinkingOnly: false,
      allowDisableThinking: false,
      efforts: ["低", "高", "极致"],
      defaultEffort: "极致",
      maxInputTokens: "131072",
      maxOutputTokens: "65536",
    },
    codexEffort: "high",
    dsh: { contextWindow: "131072", maxTokens: "65536", image: true, efforts: "low / high / max" },
    sdkEffort: "high",
  },
  "Qwen3.8-Flash": {
    role: "多模态高速 · 扫描件与长文档",
    context: "1M（开源权重 256K）",
    maxOutput: "128K（思考链可达 256K）",
    vision: { text: "支持（文本 + 图片 + 视频）", cls: "is-ok" },
    thinking: { text: "默认开启 · 允许关闭", cls: "is-ok" },
    efforts: "支持 enable_thinking 与 reasoning_effort",
    tools: { text: "原生支持工具调用", cls: "is-ok" },
    pitfall: "使用建议：识别文档扫描件、图表、多轮长上下文问答表现均衡；支持动态开关思考，在 WorkBuddy 中同样取消勾选「OpenAI Responses API」。",
    calmPitfall: true,
    wb: {
      toolCall: true,
      vision: true,
      thinking: true,
      thinkingOnly: false,
      allowDisableThinking: true,
      efforts: ["低", "中", "高"],
      defaultEffort: "自动（使用请求层默认值）",
      maxInputTokens: "131072（或 262144）",
      maxOutputTokens: "65536",
    },
    codexEffort: "high",
    dsh: { contextWindow: "131072", maxTokens: "65536", image: true, efforts: "low / medium / high" },
    sdkEffort: "high",
  },
};
// Shown for models the platform lists but this guide has no verified entry for.
const FALLBACK_SPEC = {
  role: "学校 AI4S 平台模型",
  context: "以平台配置为准",
  maxOutput: "建议填 16384–65536",
  vision: { text: "以模型实际能力为准", cls: "" },
  thinking: { text: "支持（视模型版本）", cls: "" },
  efforts: "low / high / max",
  tools: { text: "支持 OpenAI 兼容调用", cls: "is-ok" },
  pitfall: "提示：若在 WorkBuddy 等客户端报错，优先取消勾选「OpenAI Responses API」，改走标准 Chat Completions 协议。",
  calmPitfall: true,
  wb: {
    toolCall: true,
    vision: false,
    thinking: true,
    thinkingOnly: false,
    allowDisableThinking: true,
    efforts: ["低", "中", "高"],
    defaultEffort: "自动（使用请求层默认值）",
    maxInputTokens: "131072",
    maxOutputTokens: "65536",
  },
  codexEffort: "high",
  dsh: { contextWindow: "131072", maxTokens: "65536", image: false, efforts: "low / medium / high" },
  sdkEffort: "high",
};
const KEY_PLACEHOLDER = "粘贴你的sk密钥";

let currentSnapshot = null;
let editingApiKey = false;
let pendingUpdate = null;
let downloadedUpdate = null;
let updatePhase = "idle";
let updateProgress = 0;
let selectedGuideModel = "";
let availableGuideModels = [...PLATFORM_MODELS];
let verifiedModelsSet = new Set();
let firstShortcutModalShown = false;

// ---- Subtle Spotlight Hover (motion-2.md) ----
if (window.matchMedia?.("(hover: hover) and (prefers-reduced-motion: no-preference)").matches) {
  for (const card of document.querySelectorAll(".spotlight-card")) {
    card.addEventListener("pointermove", (e) => {
      const rect = card.getBoundingClientRect();
      card.style.setProperty("--spot-x", `${e.clientX - rect.left}px`);
      card.style.setProperty("--spot-y", `${e.clientY - rect.top}px`);
    });
  }
}

// ---- Ice Animated Sprite Player (ported cleanly from Learning OS IceSprite.svelte) ----
const ICE_GREETINGS = [
  "嗨，校友！我是 Ice，Learning OS 的个人学习管家。AI4S 接好后，我在那边等你一起看课件呀～",
  "卡住时问一句，想通的还是你自己。高数、大物和外刊都可以带进来问我。",
  "平时三五次认真听课留下的提问和错题，到了期末我帮你串成考前一晚清单。",
  "你的 AI4S 密钥在助手里填一次就好，打开 Learning OS 我会自动认出并同步哦。"
];

function createIceSpritePlayer() {
  const canvas = el.iceCanvas;
  if (!canvas) return { triggerGreeting() {}, setVisible() {} };

  const FRAME_W = 144;
  const FRAME_H = 288;
  const COLS = 12;
  const COUNT = 72;
  const reduced = window.matchMedia?.("(prefers-reduced-motion: reduce)");

  const cache = new Map();
  let mode = "talk";
  let frame = 0;
  let timer = null;
  let talkUntil = 0;
  let visible = false;
  let greetIdx = 0;

  function loadSprite(name) {
    if (cache.has(name)) return Promise.resolve(cache.get(name));
    return new Promise((resolve, reject) => {
      const img = new Image();
      img.decoding = "async";
      img.onload = () => {
        cache.set(name, img);
        resolve(img);
      };
      img.onerror = reject;
      img.src = `ice/${name}.webp`;
    });
  }

  function stop() {
    if (timer) {
      clearTimeout(timer);
      timer = null;
    }
  }

  function paint() {
    stop();
    if (!visible || document.hidden) return;
    if (mode === "talk" && Date.now() > talkUntil && cache.has("idle")) {
      mode = "idle";
      frame = 0;
    }
    const img = cache.get(mode) || cache.get("talk") || cache.get("idle");
    if (!img) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const f = reduced?.matches ? 28 : frame % COUNT;
    const sx = (f % COLS) * FRAME_W;
    const sy = Math.floor(f / COLS) * FRAME_H;
    ctx.clearRect(0, 0, FRAME_W, FRAME_H);
    ctx.drawImage(img, sx, sy, FRAME_W, FRAME_H, 0, 0, FRAME_W, FRAME_H);
    if (!reduced?.matches) {
      frame = (frame + 1) % COUNT;
      timer = setTimeout(paint, mode === "idle" ? 210 : 62);
    }
  }

  async function ensureLoaded() {
    try {
      await loadSprite("talk");
      loadSprite("idle").catch(() => {});
      if (el.iceFallbackImg) el.iceFallbackImg.hidden = true;
      canvas.hidden = false;
      paint();
    } catch {
      canvas.hidden = true;
      if (el.iceFallbackImg) el.iceFallbackImg.hidden = false;
    }
  }

  function triggerGreeting(cycleText = false) {
    if (cycleText && el.iceGreetingText) {
      greetIdx = (greetIdx + 1) % ICE_GREETINGS.length;
      el.iceGreetingText.textContent = ICE_GREETINGS[greetIdx];
    }
    mode = "talk";
    frame = 0;
    talkUntil = Date.now() + 4200;
    if (visible) paint();
  }

  function setVisible(on) {
    visible = on;
    if (on) {
      mode = "talk";
      talkUntil = Date.now() + 4500;
      ensureLoaded();
    } else {
      stop();
    }
  }

  document.addEventListener("visibilitychange", () => {
    if (document.hidden) stop();
    else if (visible) paint();
  });

  el.iceGreetBtn?.addEventListener("click", () => triggerGreeting(true));

  return { triggerGreeting, setVisible };
}

const icePlayer = createIceSpritePlayer();

// ---- Accessible Tab Group Helper ----
function bindTabGroup(tabSelector, panelSelector, onSelect) {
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
    onSelect?.(nextTab.id);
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

  for (const panel of panels) {
    panel.addEventListener("beforematch", () => {
      const owner = document.getElementById(panel.getAttribute("aria-labelledby"));
      if (owner) select(owner);
    });
  }

  return {
    selectById: (id) => {
      const t = document.getElementById(id);
      if (t) select(t);
    },
  };
}

const mainNav = bindTabGroup(".nav-list [role='tab']", ".main-canvas > [role='tabpanel']", (tabId) => {
  icePlayer.setVisible(tabId === "nav-learningos");
});
bindTabGroup(".seg-tabs [role='tab']", "#view-guides [role='tabpanel']");

let guidePillsKey = "";
function renderGuideModelPills() {
  if (!el.guideModelPills) return;
  // Status events arrive several times per second while streaming. Rebuilding
  // the pills each time would drop focus and swallow clicks, so only rebuild
  // when the model list, selection or verified set actually changes.
  const key = JSON.stringify([availableGuideModels, selectedGuideModel, [...verifiedModelsSet]]);
  if (key === guidePillsKey) return;
  guidePillsKey = key;
  el.guideModelPills.textContent = "";
  for (const modelId of availableGuideModels) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "model-pick";
    btn.setAttribute("role", "radio");
    btn.setAttribute("aria-checked", String(modelId === selectedGuideModel));
    if (verifiedModelsSet.has(modelId)) {
      const dot = document.createElement("span");
      dot.className = "model-pick-dot";
      dot.setAttribute("aria-hidden", "true");
      btn.title = `${modelId}（当前密钥已验证放行）`;
      btn.append(dot);
    }
    btn.append(document.createTextNode(modelId));
    btn.addEventListener("click", () => {
      selectedGuideModel = modelId;
      renderGuideModelPills();
      if (currentSnapshot) renderGuideSnippets(currentSnapshot);
    });
    el.guideModelPills.append(btn);
  }
  if (el.altModels) {
    el.altModels.textContent = availableGuideModels.join(" / ");
  }
}

let specPanelModel = null;
function renderModelSpecPanel(modelId) {
  if (modelId === specPanelModel) return;
  specPanelModel = modelId;
  const spec = MODEL_SPECS[modelId] || FALLBACK_SPEC;

  if (el.specModelId) el.specModelId.textContent = modelId;
  if (el.specRoleTag) el.specRoleTag.textContent = spec.role;

  if (el.specGrid) {
    el.specGrid.textContent = "";
    const cells = [
      { k: "上下文窗口", v: spec.context, cls: "" },
      { k: "最大输出", v: spec.maxOutput, cls: "" },
      { k: "图片 / 多模态", v: spec.vision.text, cls: spec.vision.cls },
      { k: "思考模式", v: spec.thinking.text, cls: spec.thinking.cls },
      { k: "思考强度", v: spec.efforts, cls: "" },
      { k: "工具调用", v: spec.tools.text, cls: spec.tools.cls },
    ];
    for (const c of cells) {
      const box = document.createElement("div");
      box.className = "spec-cell";
      const k = document.createElement("span");
      k.className = "spec-cell-k";
      k.textContent = c.k;
      const v = document.createElement("span");
      v.className = `spec-cell-v ${c.cls}`.trim();
      v.textContent = c.v;
      box.append(k, v);
      el.specGrid.append(box);
    }
  }

  if (el.specPitfall) {
    el.specPitfall.textContent = spec.pitfall;
    el.specPitfall.className = `spec-pitfall${spec.calmPitfall ? " is-calm" : ""}`;
  }

  if (el.workbuddyChecklist) {
    const wb = spec.wb;
    el.workbuddyChecklist.textContent = "";

    const title = document.createElement("div");
    title.className = "wb-checklist-title";
    title.textContent = `WorkBuddy「高级配置」照抄清单（当前：${modelId}）`;

    const checks = document.createElement("div");
    checks.className = "wb-checks";
    // Labels are the exact checkbox names in WorkBuddy's 高级配置 form. The two
    // protocol switches are always left off for the school gateway.
    const items = [
      { label: "工具调用", on: wb.toolCall, dangerOff: false },
      { label: "图片输入", on: wb.vision, dangerOff: !wb.vision },
      { label: "思考模式", on: wb.thinking, dangerOff: false },
      { label: "仅思考模式", on: wb.thinkingOnly, dangerOff: false },
      { label: "允许关闭思考", on: wb.allowDisableThinking, dangerOff: !wb.allowDisableThinking && wb.thinkingOnly },
      { label: "OpenAI Responses API", on: false, dangerOff: true },
      { label: "自定义协议", on: false, dangerOff: true },
    ];
    for (const it of items) {
      const pill = document.createElement("span");
      const cls = it.on ? "on" : it.dangerOff ? "danger-off" : "off";
      pill.className = `wb-check-pill ${cls}`;
      pill.textContent = `${it.on ? "☑" : "☐"} ${it.label}`;
      checks.append(pill);
    }

    const efforts = document.createElement("div");
    efforts.className = "wb-params-line";
    efforts.textContent = `支持的思考强度：勾选 ${wb.efforts.join(" / ")} ｜ 默认思考强度：${wb.defaultEffort}`;

    const limits = document.createElement("div");
    limits.className = "wb-params-line";
    limits.textContent = `最大输入 Token：${wb.maxInputTokens} ｜ 最大输出 Token：${wb.maxOutputTokens}（留空则跟随提供商默认值）`;

    el.workbuddyChecklist.append(title, checks, efforts, limits);
  }
}

let guideSnippetsKey = "";
function renderGuideSnippets(snap) {
  const port = snap.port || 8787;
  const origin = `http://127.0.0.1:${port}`;
  const v1Url = `${origin}/v1`;
  const activeModel = selectedGuideModel || snap.synced_default_model || PLATFORM_MODELS[0];
  const activeSpec = MODEL_SPECS[activeModel] || FALLBACK_SPEC;
  const displayKey = snap.has_api_key ? (snap.api_key_preview || "sk-••••") : KEY_PLACEHOLDER;

  // Every snippet below depends on these three values only.
  const key = JSON.stringify([port, activeModel, displayKey]);
  if (key === guideSnippetsKey) return;
  guideSnippetsKey = key;

  renderModelSpecPanel(activeModel);

  el.learningosUrl.textContent = v1Url;
  el.learningosModel.textContent = activeModel;
  el.dshBaseUrl.textContent = v1Url;
  el.dshModelId.textContent = activeModel;
  el.dshContextWindow.textContent = activeSpec.dsh.contextWindow;
  el.dshMaxTokens.textContent = activeSpec.dsh.maxTokens;
  el.dshInputTypes.textContent = activeSpec.dsh.image ? "文本 + 图片" : "仅文本";
  el.dshEfforts.textContent = activeSpec.dsh.efforts;
  el.workbuddyUrl.textContent = v1Url;
  el.workbuddyModel.textContent = activeModel;
  el.cherryUrl.textContent = v1Url;

  if (snap.has_api_key) {
    el.guideKeyPreview.textContent = displayKey;
    el.guideKeyAutoHint.hidden = false;
    el.guideCopyKeyBtn.hidden = false;
    el.goSaveKeyBtn.hidden = true;
  } else {
    el.guideKeyPreview.textContent = "尚未保存密钥，请先在「开始」第 2 步保存";
    el.guideKeyAutoHint.hidden = true;
    el.guideCopyKeyBtn.hidden = true;
    el.goSaveKeyBtn.hidden = false;
  }

  for (const node of document.querySelectorAll(".key-mask-val")) {
    node.textContent = snap.has_api_key ? displayKey : "尚未保存（先去「开始」第 2 步保存）";
  }

  el.claudeSnippet.textContent = IS_MAC
    ? `export ANTHROPIC_BASE_URL="${origin}"
export ANTHROPIC_AUTH_TOKEN="${displayKey}"
export ANTHROPIC_MODEL="${activeModel}"
claude`
    : `$env:ANTHROPIC_BASE_URL="${origin}"
$env:ANTHROPIC_AUTH_TOKEN="${displayKey}"
$env:ANTHROPIC_MODEL="${activeModel}"
claude`;

  // The alias rows keep Claude Code's /model picker (Sonnet / Opus / Haiku) on
  // school models; without them those aliases request Anthropic model names.
  el.claudeSettingsSnippet.textContent = `{
  "env": {
    "ANTHROPIC_BASE_URL": "${origin}",
    "ANTHROPIC_AUTH_TOKEN": "${displayKey}",
    "ANTHROPIC_MODEL": "${activeModel}",
    "ANTHROPIC_DEFAULT_SONNET_MODEL": "${activeModel}",
    "ANTHROPIC_DEFAULT_OPUS_MODEL": "${activeModel}",
    "ANTHROPIC_DEFAULT_HAIKU_MODEL": "${activeModel}"
  }
}`;

  // Current Codex builds reject wire_api = "chat"; the provider must speak Responses.
  el.codexConfigSnippet.textContent = `# ① 文件最上面、第一个 [xxx] 之前的三行
model = "${activeModel}"
model_reasoning_effort = "${activeSpec.codexEffort}"
model_provider = "hfut_ai4s"

# ② 追加到文件末尾的一段
[model_providers.hfut_ai4s]
name = "HFUT AI4S"
base_url = "${v1Url}"
env_key = "HFUT_AI4S_API_KEY"
wire_api = "responses"`;

  el.codexEnvSnippet.textContent = IS_MAC
    ? `export HFUT_AI4S_API_KEY="${displayKey}"`
    : `setx HFUT_AI4S_API_KEY "${displayKey}"`;

  el.codexCliSnippet.textContent = `${IS_MAC ? "export " : "$env:"}HFUT_AI4S_API_KEY="${displayKey}"
codex`;

  const effort = activeSpec.sdkEffort || "high";
  el.sdkSnippet.textContent = `from openai import OpenAI

client = OpenAI(
    base_url="${v1Url}",
    api_key="${displayKey}",
)
stream = client.chat.completions.create(
    model="${activeModel}",
    stream=True,
    reasoning_effort="${effort}",
    messages=[{"role": "user", "content": "你好"}],
)
for chunk in stream:
    delta = chunk.choices[0].delta
    if getattr(delta, "reasoning_content", None):
        print(delta.reasoning_content, end="", flush=True)
    if delta.content:
        print(delta.content, end="", flush=True)`;
}

// ---- Render Status Snapshot ----
function renderSnapshot(snap) {
  currentSnapshot = snap;
  const port = snap.port || 8787;
  const origin = `http://127.0.0.1:${port}`;
  const v1Url = `${origin}/v1`;

  // Always show all 4 official HFUT AI4S models, merged with any extra models discovered from /v1/models
  const synced = Array.isArray(snap.synced_models) ? snap.synced_models : [];
  verifiedModelsSet = new Set(synced);
  const merged = [...PLATFORM_MODELS];
  for (const m of synced) {
    if (m && !merged.includes(m)) merged.push(m);
  }
  availableGuideModels = merged;

  if (el.modelSwitcherNote) {
    el.modelSwitcherNote.textContent = synced.length
      ? `展示学校全部 ${merged.length} 个模型（绿点为当前密钥已验证放行），点选即可切换全部配置`
      : `展示学校全部 ${merged.length} 个模型，点选即可切换下方全部工具配置`;
  }

  if (!selectedGuideModel || !availableGuideModels.includes(selectedGuideModel)) {
    selectedGuideModel = snap.synced_default_model || availableGuideModels[0];
  }

  // Dynamic URLs & Harness Snippets
  el.baseUrlValue.textContent = v1Url;
  el.syncEndpointValue.textContent = `127.0.0.1:${port}/local/sync`;
  renderGuideModelPills();
  renderGuideSnippets(snap);

  // Sidebar & Stats
  el.proxyPillText.textContent = `127.0.0.1:${port}`;
  el.statPort.textContent = `127.0.0.1:${port}`;
  el.totalRequests.textContent = String(snap.total_requests ?? 0);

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

  // Hero & Sidebar Status
  el.heroStage.dataset.state = snap.session_state;
  el.heroChipText.textContent = snap.proxy_running
    ? `本机就绪 · 127.0.0.1:${port}`
    : `端口 ${port} 未启动`;

  if (isConnected) {
    el.proxyDot.className = "status-dot is-ok";
    el.sidebarStatusTitle.textContent = "已连接";
    if (snap.has_api_key) {
      el.heroTitle.textContent = "通道已就绪，打开工具就能用。";
      el.heroSub.textContent = "校外连接畅通，密钥也收好了。现在去 Learning OS、Claude Code 或 Codex 直接发问就行。";
    } else {
      el.heroTitle.textContent = "WebVPN 通了，填一次密钥就好。";
      el.heroSub.textContent = "第 1 步已经接好，把学校平台的 sk- 密钥贴进第 2 步，之后就能长期省心复用。";
    }
  } else if (isLoggingIn) {
    el.proxyDot.className = "status-dot is-warn";
    const autoLoggingIn = !!snap.has_cas_credentials && snap.remember_cas !== false;
    el.sidebarStatusTitle.textContent = autoLoggingIn ? "登录中…" : "等待登录…";
    if (autoLoggingIn) {
      el.heroTitle.textContent = "正在登录 WebVPN…";
      el.heroSub.textContent = "已加密保存学号与密码，助手会先自动识别验证码；若需要二次验证或自动登录未完成，会弹出官方窗口。";
    } else {
      el.heroTitle.textContent = "在弹出的窗口里完成登录就好。";
      el.heroSub.textContent = "合工大统一身份认证通过后，登录窗会自动收起并接管本机代理。";
    }
  } else if (isExpired) {
    el.proxyDot.className = "status-dot is-err";
    el.sidebarStatusTitle.textContent = "需重新登录";
    el.heroTitle.textContent = "WebVPN 会话过期了，点一下续上。";
    el.heroSub.textContent = "重新认证一次就能接着用，Learning OS 和其他工具里的配置都不用动。";
  } else {
    el.proxyDot.className = "status-dot";
    el.sidebarStatusTitle.textContent = "等待登录";
    el.heroTitle.textContent = "把校内 AI4S，轻轻接到你手边。";
    el.heroSub.textContent = "连一次 WebVPN，填一次密钥。之后不管在宿舍、家里还是咖啡馆，打开工具就能直接用。";
  }

  // Step 1
  el.ticketPreview.textContent = snap.ticket_preview || "——";
  el.lastVerified.textContent = snap.last_verified_at || "——";
  if (isConnected) {
    el.step1Block.dataset.step = "done";
    el.step1Badge.textContent = "✓";
    el.step1Tag.textContent = "已连上";
    el.step1Desc.textContent = "校外通道已接通，后台每 3 分钟自动探活续期。";
    el.sessionMeta.hidden = false;
    el.loginBtn.textContent = "重新登录";
    el.loginBtn.className = "pill pill-subtle";
    el.checkSessionBtn.hidden = false;
  } else if (isExpired) {
    el.step1Block.dataset.step = "error";
    el.step1Badge.textContent = "!";
    el.step1Tag.textContent = "需续期";
    el.step1Desc.textContent =
      snap.has_cas_credentials && snap.remember_cas !== false
        ? "会话已过期，点击「一键重连」会自动识别验证码并重新登录。"
        : "先尝试恢复已有登录，必要时打开学校认证窗口。";
    el.sessionMeta.hidden = false;
    el.loginBtn.textContent = "一键重连";
    el.loginBtn.className = "pill pill-primary";
    el.checkSessionBtn.hidden = false;
  } else {
    el.step1Block.dataset.step = "active";
    el.step1Badge.textContent = "1";
    el.step1Tag.textContent = isLoggingIn ? "登录中…" : "先做这步";
    if (isLoggingIn) {
      el.step1Desc.textContent =
        snap.has_cas_credentials && snap.remember_cas !== false
          ? "正在自动识别验证码并登录；遇到二次验证会自动弹出官方窗口。"
          : "请在官方窗口完成登录，验证成功后窗口会自动关闭。";
    } else if (snap.has_cas_credentials && snap.remember_cas !== false) {
      el.step1Desc.textContent = "点击「一键连接 WebVPN」会自动识别验证码并登录。";
    } else {
      el.step1Desc.textContent =
        "首次登录在官方窗口输入学号、密码和验证码；成功后以后启动会自动识别验证码并登录 WebVPN。";
    }
    el.sessionMeta.hidden = !snap.has_ticket;
    el.loginBtn.textContent = isLoggingIn ? "切到登录窗" : "一键连接 WebVPN";
    el.loginBtn.className = "pill pill-primary";
    el.checkSessionBtn.hidden = true;
  }

  // CAS automatic remember & saved strip
  if (el.rememberCasCheck) {
    el.rememberCasCheck.checked = snap.remember_cas !== false;
  }
  if (snap.has_cas_credentials) {
    el.casSavedBar.hidden = false;
    el.casUserPreview.textContent = snap.cas_username_preview || "••••";
    if (!el.casFold.open) el.casFold.hidden = true;
  } else {
    el.casSavedBar.hidden = true;
    if (!el.casFold.open) el.casFold.hidden = true;
  }

  // Step 2
  if (snap.has_api_key) {
    el.step2Block.dataset.step = "done";
    el.step2Badge.textContent = "✓";
    el.step2Tag.textContent = "已收好";
    el.step2Desc.textContent = "密钥已加密保存在本机，后续启动自动复用并同步给 Learning OS。";
    el.syncedSummary.hidden = false;
    el.syncedKeyPreview.textContent = snap.api_key_preview || "sk-••••";
    el.keyEditor.hidden = !editingApiKey;
    el.cancelChangeKeyBtn.hidden = !editingApiKey;
  } else if (isConnected) {
    editingApiKey = false;
    el.step2Block.dataset.step = "active";
    el.step2Badge.textContent = "2";
    el.step2Tag.textContent = "下一步";
    el.step2Desc.textContent = "去学校平台复制 sk- 密钥贴进来，验证一次就能长期省心。";
    el.syncedSummary.hidden = true;
    el.keyEditor.hidden = false;
    el.cancelChangeKeyBtn.hidden = true;
  } else {
    editingApiKey = false;
    el.step2Block.dataset.step = "pending";
    el.step2Badge.textContent = "2";
    el.step2Tag.textContent = "只填一次";
    el.step2Desc.textContent = "在学校平台复制 sk- 密钥贴进来，验证后加密存在本机，Learning OS 会自动认出它。";
    el.syncedSummary.hidden = true;
    el.keyEditor.hidden = false;
    el.cancelChangeKeyBtn.hidden = true;
  }

  // Step 3
  if (isConnected && snap.total_requests > 0) {
    el.step3Block.dataset.step = "done";
    el.step3Badge.textContent = "✓";
    el.step3Tag.textContent = "已连通";
    el.step3Desc.textContent = `已安静转发 ${snap.total_requests} 次请求，放心在你的工具里继续用。`;
  } else if (isConnected && snap.has_api_key) {
    el.step3Block.dataset.step = "active";
    el.step3Badge.textContent = "3";
    el.step3Tag.textContent = "可以开了";
    el.step3Desc.textContent = "打开 Learning OS 自动同步，或把下方地址贴进 Claude Code / Codex / WorkBuddy。";
  } else {
    el.step3Block.dataset.step = "pending";
    el.step3Badge.textContent = "3";
    el.step3Tag.textContent = "开箱即用";
    el.step3Desc.textContent = "兼容 Claude Code、Codex、DeepSeek Harness、WorkBuddy 与 Learning OS。";
  }

  renderLogs(snap.logs || []);
  dailyQuota.update(snap);
}

function formatTokenCount(n) {
  const num = Number(n) || 0;
  if (num >= 1_000_000) return `${(num / 1_000_000).toFixed(2)}M`;
  if (num >= 10_000) return `${(num / 1_000).toFixed(1)}K`;
  return num.toLocaleString("en-US");
}

function formatDuration(ms) {
  const num = Number(ms) || 0;
  if (num >= 1000) return `${(num / 1000).toFixed(2)}s`;
  return `${num}ms`;
}

function resolveLogTone(item) {
  const fr = item.finish_reason || "";
  if (item.status >= 500 || fr === "upstream_error" || fr === "premature_eof") return "tone-err";
  if (
    item.status >= 400 ||
    fr === "truncated_repaired" ||
    fr === "length" ||
    fr === "max_tokens" ||
    fr === "incomplete" ||
    fr === "client_cancelled" ||
    (item.reasoning_chars > 0 && item.content_chars === 0 && item.tool_call_count === 0 && fr !== "streaming")
  ) {
    return "tone-warn";
  }
  if (fr === "streaming") return "tone-live";
  if (fr === "tool_calls" || fr === "tool_use") return "tone-tool";
  return "tone-ok";
}

function buildDiagnosticText(item) {
  const est = item.tokens_estimated ? "≈" : "";
  const lines = [
    `[AI4S 转发诊断 #${item.id}]`,
    `时间：${item.time}`,
    `请求：${item.method} ${item.path}${item.request_kind ? `（${item.request_kind}）` : ""}`,
    `模型：${item.model || "未指定"}`,
    `HTTP 状态：${item.status}`,
    `结束状态：${item.finish_label || item.note || "正常"}${item.finish_reason ? ` (${item.finish_reason})` : ""}`,
    `首字等待 (TTFT)：${item.ttft_ms != null ? formatDuration(item.ttft_ms) : "无"}`,
    `总耗时：${formatDuration(item.duration_ms)}`,
    `生成流速：${item.tokens_per_sec != null ? `${est}${item.tokens_per_sec.toFixed(1)} tok/s` : "无"}`,
    `本条输入：${item.input_tokens != null ? `${est}${item.input_tokens} tok` : "无"}${item.cached_tokens ? `（含缓存命中 ${item.cached_tokens}）` : ""}`,
    `本条输出：${item.output_tokens != null ? `${est}${item.output_tokens} tok` : "无"}${item.reasoning_tokens ? `（其中思考 ${est}${item.reasoning_tokens}）` : ""}`,
  ];
  if (item.reasoning_chars || item.content_chars || item.tool_call_count || item.chunk_count) {
    lines.push(
      `内容拆解：思考 ${item.reasoning_chars || 0} 字 / 正文 ${item.content_chars || 0} 字 / 工具调用 ${item.tool_call_count || 0} 次 / 流分片 ${item.chunk_count || 0} 帧`
    );
  }
  if (item.error_detail) {
    lines.push(`诊断说明：${item.error_detail}`);
  }
  return lines.join("\n");
}

function makeKpiCell(label, value, sub, valClass = "", subClass = "") {
  const box = document.createElement("div");
  box.className = "log-kpi";

  const l = document.createElement("span");
  l.className = "log-kpi-label";
  l.textContent = label;

  const v = document.createElement("span");
  v.className = `log-kpi-val ${valClass}`.trim();
  v.textContent = value;

  const s = document.createElement("span");
  s.className = `log-kpi-sub ${subClass}`.trim();
  s.textContent = sub;

  box.append(l, v, s);
  return box;
}

const logCards = new Map();
function renderLogs(logs) {
  if (!logs.length) {
    if (!logCards.size && el.logList.firstElementChild?.classList.contains("empty-log")) return;
    logCards.clear();
    el.logList.textContent = "";
    const empty = document.createElement("div");
    empty.className = "glass-card empty-log";
    empty.textContent = "还没有转发记录。在客户端发出一句话后，这里会实时展示每一条请求的流速、输入输出与结束诊断。";
    el.logList.append(empty);
    return;
  }

  if (!logCards.size) el.logList.textContent = "";
  const visibleIds = new Set(logs.map(item => item.id));
  for (const [id, entry] of logCards) {
    if (!visibleIds.has(id)) {
      entry.card.remove();
      logCards.delete(id);
    }
  }
  let cursor = el.logList.firstElementChild;
  for (const item of logs) {
    const key = JSON.stringify(item);
    const cached = logCards.get(item.id);
    if (cached?.key === key) {
      if (cached.card !== cursor) el.logList.insertBefore(cached.card, cursor);
      cursor = cached.card.nextElementSibling;
      continue;
    }
    const tone = resolveLogTone(item);
    const card = document.createElement("article");
    card.className = `glass-card log-entry ${tone}`;

    // 1. Header: ID + Time + Method/Path + Model + Status + Outcome + Copy Diagnostic
    const head = document.createElement("div");
    head.className = "log-entry-head";

    const idGroup = document.createElement("div");
    idGroup.className = "log-entry-id";

    const seq = document.createElement("span");
    seq.className = "log-seq";
    seq.textContent = `#${item.id}`;

    const time = document.createElement("span");
    time.className = "log-time";
    time.textContent = item.time;

    const method = document.createElement("span");
    method.className = "log-method";
    method.textContent = item.method;

    const path = document.createElement("span");
    path.className = "log-path";
    path.textContent = item.path;

    idGroup.append(seq, time, method, path);

    if (item.request_kind) {
      const kind = document.createElement("span");
      kind.className = "log-kind-tag";
      kind.textContent = item.request_kind;
      idGroup.append(kind);
    }

    if (item.model) {
      const modelEl = document.createElement("span");
      modelEl.className = "log-model-tag";
      modelEl.textContent = item.model;
      modelEl.title = `调用模型：${item.model}`;
      idGroup.append(modelEl);
    }

    const badges = document.createElement("div");
    badges.className = "log-entry-badges";

    const status = document.createElement("span");
    const statusClass = item.status >= 500 ? "s5xx" : item.status >= 400 ? "s4xx" : "s2xx";
    status.className = `log-status ${statusClass}`;
    status.textContent = `HTTP ${item.status}`;

    const outcome = document.createElement("span");
    outcome.className = `log-outcome ${tone}`;
    outcome.textContent = item.finish_label || item.note || "正常";

    const copyBtn = document.createElement("button");
    copyBtn.type = "button";
    copyBtn.className = "pill pill-white pill-xs";
    copyBtn.textContent = "复制诊断";
    copyBtn.title = "复制本条完整指标与诊断摘要，方便反馈排查";
    copyBtn.addEventListener("click", async () => {
      const ok = await writeClipboard(buildDiagnosticText(item));
      const old = copyBtn.textContent;
      copyBtn.textContent = ok ? "已复制 ✓" : "复制失败";
      setTimeout(() => {
        copyBtn.textContent = old;
      }, 1500);
    });

    badges.append(status, outcome, copyBtn);
    head.append(idGroup, badges);
    card.append(head);

    // 2. Per-request self-explaining KPI grid (for inference requests or requests with metrics)
    const isInference =
      item.ttft_ms != null ||
      item.tokens_per_sec != null ||
      item.input_tokens != null ||
      item.output_tokens != null ||
      item.chunk_count > 0 ||
      item.path.includes("/chat/completions") ||
      item.path.includes("/messages") ||
      item.path.includes("/responses");

    if (isInference) {
      const grid = document.createElement("div");
      grid.className = "log-kpi-grid";
      const estPrefix = item.tokens_estimated ? "≈" : "";

      // KPI 1: TTFT
      const ttftVal = item.ttft_ms != null ? formatDuration(item.ttft_ms) : "——";
      const ttftSub =
        item.ttft_ms == null
          ? "未收到首字"
          : item.ttft_ms >= 10000
          ? "等待偏慢（排队或长上下文）"
          : "发起到吐出第1字";
      grid.append(
        makeKpiCell(
          "首字等待 (TTFT)",
          ttftVal,
          ttftSub,
          item.ttft_ms != null && item.ttft_ms >= 10000 ? "is-warn" : ""
        )
      );

      // KPI 2: Generation Speed
      const speedVal =
        item.tokens_per_sec != null
          ? `${estPrefix}${item.tokens_per_sec.toFixed(1)} tok/s`
          : item.finish_reason === "streaming"
          ? "计算中…"
          : "——";
      const speedSub =
        item.tokens_per_sec == null
          ? "无有效产出"
          : item.tokens_estimated
          ? "估算每秒输出速度"
          : "实测每秒输出速度";
      grid.append(
        makeKpiCell(
          "本条生成流速",
          speedVal,
          speedSub,
          item.tokens_per_sec != null ? "is-speed" : ""
        )
      );

      // KPI 3: Total Duration
      const durVal = formatDuration(item.duration_ms);
      const durSub =
        item.chunk_count > 0 ? `共收 ${item.chunk_count} 个流片段` : "整条请求总用时";
      grid.append(makeKpiCell("总耗时", durVal, durSub));

      // KPI 4: Input Tokens (this request only)
      const inVal =
        item.input_tokens != null ? `${estPrefix}${formatTokenCount(item.input_tokens)} tok` : "——";
      let inSub = "发给模型的上下文";
      if (item.cached_tokens != null && item.cached_tokens > 0) {
        inSub = `含缓存命中 ${formatTokenCount(item.cached_tokens)} tok`;
      } else if (item.tokens_estimated && item.input_tokens != null) {
        inSub = "按请求体估算输入";
      }
      grid.append(makeKpiCell("本条输入", inVal, inSub));

      // KPI 5: Output Tokens (this request only, with reasoning / content / tool breakdown)
      const outVal =
        item.output_tokens != null ? `${estPrefix}${formatTokenCount(item.output_tokens)} tok` : "0 tok";
      let outSub = "模型产出总量";
      let outSubClass = "";
      let outValClass = "";
      const reasoningOnlyNoBody =
        item.reasoning_chars > 0 &&
        item.content_chars === 0 &&
        item.tool_call_count === 0 &&
        item.finish_reason !== "streaming";

      if (reasoningOnlyNoBody) {
        outSub = `仅思考 ${item.reasoning_chars} 字 · 正文 0 字`;
        outSubClass = "is-err";
        outValClass = "is-warn";
      } else if (item.tool_call_count > 0) {
        outSub =
          item.reasoning_tokens != null && item.reasoning_tokens > 0
            ? `含思考 ${estPrefix}${formatTokenCount(item.reasoning_tokens)} · 工具调用 ${item.tool_call_count} 次`
            : `含 ${item.tool_call_count} 次工具调用`;
      } else if (item.reasoning_tokens != null && item.reasoning_tokens > 0 && item.output_tokens != null) {
        const bodyTok = Math.max(0, item.output_tokens - item.reasoning_tokens);
        outSub = `思考 ${estPrefix}${formatTokenCount(item.reasoning_tokens)} · 正文 ${estPrefix}${formatTokenCount(bodyTok)}`;
      } else if (item.reasoning_chars > 0 || item.content_chars > 0) {
        outSub = `思考 ${item.reasoning_chars} 字 · 正文 ${item.content_chars} 字`;
      } else if (item.tokens_estimated && item.output_tokens != null) {
        outSub = "按已收字符估算";
      }
      grid.append(makeKpiCell("本条输出", outVal, outSub, outValClass, outSubClass));

      card.append(grid);
    } else {
      const foot = document.createElement("div");
      foot.className = "log-simple-foot";
      foot.textContent = `总耗时 ${formatDuration(item.duration_ms)} · ${item.note || "正常"}`;
      card.append(foot);
    }

    // 3. Diagnostic detail box (shown whenever there is an interruption, error, truncation, or reasoning-only anomaly)
    if (item.error_detail) {
      const diag = document.createElement("div");
      const diagTone = tone === "tone-err" ? "tone-err" : tone === "tone-tool" ? "tone-info" : "";
      diag.className = `log-diag-box ${diagTone}`.trim();
      diag.textContent = `诊断说明：${item.error_detail}`;
      card.append(diag);
    }

    if (cached?.card === cursor) {
      cursor.replaceWith(card);
    } else {
      cached?.card.remove();
      el.logList.insertBefore(card, cursor);
    }
    logCards.set(item.id, { key, card });
    cursor = card.nextElementSibling;
  }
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

async function writeClipboard(text) {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return legacyCopy(text);
  }
}

async function performCopy(button, target) {
  let text = target.matches("input, textarea") ? target.value : target.innerText.trim();
  if (!text) return;

  // Auto-hydrate masked API key with the real saved key when copying code snippets
  const masked = currentSnapshot?.api_key_preview;
  if (currentSnapshot?.has_api_key && masked && text.includes(masked)) {
    try {
      const realKey = await invoke("get_saved_api_key");
      if (realKey) {
        text = text.split(masked).join(realKey);
      }
    } catch (_) {}
  }

  const ok = await writeClipboard(text);
  reportCopy(button, ok);
}

// Direct "复制密钥" buttons across all client config cards
document.addEventListener("click", async (event) => {
  const btn = event.target.closest(".copy-key-btn");
  if (!btn) return;
  try {
    const realKey = await invoke("get_saved_api_key");
    if (!realKey) {
      mainNav.selectById("nav-start");
      el.testKeyInput?.focus();
      return;
    }
    const ok = await writeClipboard(realKey);
    reportCopy(btn, ok);
  } catch {
    reportCopy(btn, false);
  }
});

el.goSaveKeyBtn?.addEventListener("click", () => {
  mainNav.selectById("nav-start");
  editingApiKey = true;
  if (currentSnapshot) renderSnapshot(currentSnapshot);
  el.testKeyInput?.focus();
});

// First-launch shortcut prompt modal handlers
el.confirmFirstShortcutBtn?.addEventListener("click", async () => {
  el.confirmFirstShortcutBtn.disabled = true;
  el.confirmFirstShortcutBtn.textContent = "创建中…";
  el.firstShortcutFeedback.textContent = "";
  try {
    await invoke("create_desktop_shortcut");
    await invoke("mark_shortcut_prompted");
    el.firstShortcutFeedback.textContent = "已在桌面创建快捷方式 ✓";
    el.firstShortcutFeedback.className = "inline-feedback ok";
    setTimeout(() => el.firstShortcutDialog?.close(), 700);
  } catch (err) {
    el.firstShortcutFeedback.textContent = String(err);
    el.firstShortcutFeedback.className = "inline-feedback err";
    el.confirmFirstShortcutBtn.disabled = false;
    el.confirmFirstShortcutBtn.textContent = "重试创建";
  }
});

el.skipFirstShortcutBtn?.addEventListener("click", async () => {
  try {
    await invoke("mark_shortcut_prompted");
  } catch (_) {}
  el.firstShortcutDialog?.close();
});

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

function showUpdateBanner(info) {
  if (!info || !info.has_update) return;
  if (!pendingUpdate || pendingUpdate.latest_version !== info.latest_version) {
    pendingUpdate = info;
    downloadedUpdate = null;
    updatePhase = "idle";
    updateProgress = 0;
  } else {
    pendingUpdate = info;
  }
  el.updateTitle.textContent = `有新版本 v${info.latest_version}（当前 v${info.current_version}）`;
  renderUpdateBannerState();
  el.updateBanner.hidden = false;
}

function renderUpdateBannerState() {
  if (!pendingUpdate) return;
  const btn = el.updateDownloadBtn;
  if (updatePhase === "downloading") {
    btn.disabled = true;
    btn.textContent = updateProgress > 0 ? `下载中 ${updateProgress}%` : "下载中…";
    el.updateNotes.textContent = `正在下载 v${pendingUpdate.latest_version} 安装包，请稍候…`;
    return;
  }
  if (updatePhase === "ready" && downloadedUpdate) {
    btn.disabled = false;
    btn.textContent = "安装并重启";
    const sizeMb = (downloadedUpdate.size / 1024 / 1024).toFixed(1);
    el.updateNotes.textContent = `v${pendingUpdate.latest_version} 已下载完成（${sizeMb} MB），点击后将自动安装并重启助手。`;
    return;
  }
  if (updatePhase === "installing") {
    btn.disabled = true;
    btn.textContent = "正在安装…";
    el.updateNotes.textContent = "正在替换程序并重启助手，请稍候…";
    return;
  }
  btn.disabled = false;
  btn.textContent = "下载新版";
  el.updateNotes.textContent = pendingUpdate.notes || "点右侧即可下载最新安装包。";
}

function isDirectUpdatePackage(url) {
  return /\.(exe|dmg)(\?|#|$)/i.test(String(url || ""));
}

el.updateDownloadBtn.addEventListener("click", async () => {
  if (!pendingUpdate) return;
  if (updatePhase === "downloading" || updatePhase === "installing") return;

  if (updatePhase === "ready" && downloadedUpdate) {
    updatePhase = "installing";
    renderUpdateBannerState();
    try {
      await invoke("install_update", { path: downloadedUpdate.path });
    } catch (err) {
      updatePhase = "ready";
      renderUpdateBannerState();
      alert("自动安装失败：" + String(err));
    }
    return;
  }

  const url = pendingUpdate.download_url || pendingUpdate.release_page;
  if (!url) return;
  if (!isDirectUpdatePackage(url)) {
    // Manifest only has a release page: fall back to browser download.
    openExternal(url);
    return;
  }

  updatePhase = "downloading";
  updateProgress = 0;
  renderUpdateBannerState();
  try {
    const result = await invoke("download_update", {
      url,
      version: pendingUpdate.latest_version,
    });
    downloadedUpdate = result;
    updatePhase = "ready";
    renderUpdateBannerState();
  } catch (err) {
    updatePhase = "idle";
    updateProgress = 0;
    if (pendingUpdate) {
      pendingUpdate.notes = "自动下载失败：" + String(err) + "，可点击按钮重试。";
    }
    renderUpdateBannerState();
  }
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
      el.checkUpdateLabel.textContent = `有 v${info.latest_version}`;
    } else {
      el.checkUpdateLabel.textContent = `已是最新 v${info.current_version}`;
    }
    setTimeout(() => {
      el.checkUpdateLabel.textContent = oldText;
      el.checkUpdateBtn.disabled = false;
    }, 2400);
  } catch {
    el.checkUpdateLabel.textContent = "暂未发现新版";
    setTimeout(() => {
      el.checkUpdateLabel.textContent = oldText;
      el.checkUpdateBtn.disabled = false;
    }, 2200);
  }
});

async function handleCreateShortcut(triggerBtn, labelEl) {
  triggerBtn.disabled = true;
  const oldText = labelEl.textContent;
  labelEl.textContent = "创建中…";
  try {
    await invoke("create_desktop_shortcut");
    labelEl.textContent = "已放到桌面 ✓";
    setTimeout(() => {
      labelEl.textContent = oldText;
      triggerBtn.disabled = false;
    }, 2200);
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

el.loginBtn.addEventListener("click", async () => {
  const original = el.loginBtn.textContent;
  el.loginBtn.disabled = true;
  el.loginBtn.textContent = "连接中…";
  try {
    await invoke("open_login_window");
  } catch (err) {
    alert(String(err));
  } finally {
    el.loginBtn.disabled = false;
    if (el.loginBtn.textContent === "连接中…") el.loginBtn.textContent = original;
  }
});

el.openPlatformBtn.addEventListener("click", async () => {
  try {
    await invoke("open_platform_window");
  } catch (err) {
    alert(String(err));
  }
});

el.jumpGuidesBtn.addEventListener("click", () => mainNav.selectById("nav-guides"));
el.jumpLearningOsBtn.addEventListener("click", () => mainNav.selectById("nav-learningos"));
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
    ? `${res.message}（${res.latency_ms} ms，共 ${res.models.length} 个模型，点名称可复制）`
    : `验证未通过（HTTP ${res.status}，${res.latency_ms} ms）：${res.message}`;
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

el.rememberCasCheck?.addEventListener("change", async () => {
  try {
    renderSnapshot(await invoke("set_remember_cas", { enabled: el.rememberCasCheck.checked }));
  } catch (err) {
    alert(String(err));
  }
});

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
  el.testMsg.textContent = "正在用已存密钥测一下连通性…";
  el.modelChips.textContent = "";
  try {
    renderTestResult(await invoke("test_saved_api_key"));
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
  el.testMsg.textContent = "正在通过本机代理验证密钥…";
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
  el.settingsFeedback.textContent = "正在保存…";
  el.settingsFeedback.className = "inline-feedback";
  try {
    renderSnapshot(await invoke("update_settings", { input: { port, upstream_url: upstreamUrl } }));
    el.settingsFeedback.textContent = "已保存并生效。";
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
    el.manualCookieFeedback.textContent = "校验通过，已连接。";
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
    if (el.rememberCasLabel) {
      el.rememberCasLabel.textContent = "登录成功后用 macOS 钥匙串记住学号与密码，之后启动自动识别验证码并登录 WebVPN";
    }
    if (el.calmFootNote) {
      el.calmFootNote.textContent = "关闭窗口后会收进顶部菜单栏继续在后台工作；点 Dock 或菜单栏图标可再打开。";
    }
    if (el.claudeTermLabel) {
      el.claudeTermLabel.textContent = "方式 A · 只在当前终端临时用（zsh / bash）";
    }
    if (el.codexEnvLabel) {
      el.codexEnvLabel.textContent = "方式 A · 桌面版 Codex：把下面这行写进 ~/.zshrc（只需做一次）";
    }
    if (el.codexCliLabel) {
      el.codexCliLabel.textContent = "方式 B · 只在终端里临时运行 Codex CLI（zsh / bash）";
    }
  }
  try {
    const snap = await invoke("get_status");
    renderSnapshot(snap);
    if (!snap.shortcut_prompted && !firstShortcutModalShown && el.firstShortcutDialog) {
      firstShortcutModalShown = true;
      setTimeout(() => {
        if (!el.firstShortcutDialog.open) el.firstShortcutDialog.showModal();
      }, 650);
    }
    if (tauriEvent?.listen) {
      await tauriEvent.listen("proxy-status-updated", (event) => {
        if (event.payload) renderSnapshot(event.payload);
      });
      await tauriEvent.listen("update-available", (event) => {
        if (event.payload) showUpdateBanner(event.payload);
      });
      await tauriEvent.listen("update-download-progress", (event) => {
        const payload = event.payload || {};
        if (
          updatePhase !== "downloading" ||
          !pendingUpdate ||
          payload.version !== pendingUpdate.latest_version
        ) {
          return;
        }
        updateProgress = Number(payload.percent) || 0;
        renderUpdateBannerState();
      });
    }
  } catch (err) {
    el.sidebarStatusTitle.textContent = "预览模式";
    console.error("Bootstrap error:", err);
  }
}

bootstrap();
