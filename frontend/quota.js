const dailyQuota = (() => {
  const byId = id => document.getElementById(id);
  const fmt = n => n.toLocaleString("zh-CN");
  const sync = byId("quotaSync"), bar = byId("quotaBar");
  const day = 86400000, hour = 3600000;
  let bill, connected = false, busy = false, generation = 0;
  let next = 0, last = 0, error = "", offset = null;
  let awaitingLogin = false, loginUntil = 0, confirmation = "";
  let startLogin = false;
  let pending = new Map(), settled = 0, watermark = 0, highest = 0;
  let observedMinute = null;
  try {
    const saved = JSON.parse(localStorage.getItem("quotaResetMinute"));
    if (Number.isInteger(saved) && saved >= 0 && saved < 1440) observedMinute = saved;
  } catch {}
  const visible = () => !document.hidden && byId("nav-logs").getAttribute("aria-selected") === "true";

  // The service reports a calendar day, not a reset timestamp. A sample
  // between 00:00 and 08:00 Beijing time distinguishes local and UTC days.
  function resetAt(q) {
    const start = Date.parse(q.usage_day + "T00:00:00Z");
    const elapsed = q.server_ms - start;
    if (bill && Date.parse(bill.usage_day) + day === start &&
        q.server_ms > bill.server_ms && q.server_ms - bill.server_ms <= 75000) {
      // Keep only the observed Beijing minute, never account or billing data.
      const minute = Math.floor(((q.server_ms + 8 * hour) % day) / 60000);
      observedMinute = minute % 60 <= 1 ? minute - minute % 60 : minute;
      try { localStorage.setItem("quotaResetMinute", JSON.stringify(observedMinute)); } catch {}
    }
    if (observedMinute != null) return start + day - 8 * hour + observedMinute * 60000;
    if (elapsed < 0 && elapsed >= -8 * hour) offset = 8;
    if (elapsed >= 16 * hour && elapsed < day) offset = 0;
    return start + day - (offset ?? 8) * hour;
  }

  function render() {
    sync.disabled = busy || !connected;
    sync.textContent = busy ? "校准中…" : awaitingLogin ? "登录并校准" : "立即校准";
    const local = settled + [...pending.values()].reduce((a, b) => a + b, 0);
    const note = byId("quotaNote");
    note.dataset.state = busy ? "busy" : error ? "error" : "ready";
    bar.hidden = true;
    if (!bill) {
      byId("quotaLeft").textContent = "—";
      byId("quotaUsed").textContent = byId("quotaClock").textContent = "";
      note.textContent = !connected ? "请先连接 WebVPN" : busy ? "正在读取 AI4S 个人账单…" : error || "等待校准";
      return;
    }
    const limit = bill.daily_token_limit;
    const used = bill.daily_token_used + local;
    const capped = !bill.unlimited && limit != null;
    const left = Math.max(0, limit - used);
    byId("quotaLeft").textContent = capped ? (local || error ? "≈ " : "") + fmt(left) : "无日限额";
    const percent = limit > 0 ? Math.min(100, used / limit * 100) : 100;
    bar.hidden = !capped;
    bar.max = 100;
    bar.value = percent;
    bar.classList.toggle("low", percent >= 90);
    byId("quotaUsed").textContent = "已用 " + fmt(used) + (capped ? " / " + fmt(limit) + " · " + percent.toFixed(2) + "%" : "");
    const remaining = Math.ceil((bill.reset - bill.server_ms - (Date.now() - last)) / 1000);
    const clock = [Math.floor(remaining / 3600), Math.floor(remaining / 60) % 60, remaining % 60]
      .map(n => String(n).padStart(2, "0")).join(":");
    const resetLabel = new Date(bill.reset + 8 * hour).toISOString().slice(11, 16);
    byId("quotaClock").textContent = remaining > 0
      ? "预计北京时间 " + resetLabel + " 刷新 · " + clock
      : "等待官网确认换日";
    note.textContent = (busy ? "正在核对官网用量 · " : confirmation) + bill.usage_day + " · " + new Date(last).toLocaleTimeString("zh-CN") + " 官网校准"
      + (local ? " · 本地待核对 +" + fmt(local) : "")
      + (error ? " · " + error : observedMinute != null ? " · 依据官网换日观测" : " · 刷新时间按账单日期推算，以官网为准");
  }

  async function openPlatform() {
    const epoch = generation;
    try {
      await invoke("open_platform_window");
      if (epoch !== generation) return;
      loginUntil = Date.now() + 180000;
      next = Date.now() + 5000;
      if (awaitingLogin) error = "请在平台窗口完成统一身份认证，返回后自动校准。";
    } catch (e) {
      if (epoch === generation) error = "平台打开失败 · " + String(e);
    }
    render();
  }

  async function refresh(manual = false) {
    if (busy || !connected) return;
    busy = true;
    const autoLogin = startLogin || manual;
    startLogin = false;
    const epoch = generation;
    const through = highest;
    const inFlight = new Set(active);
    render();
    try {
      const q = await invoke("get_daily_quota", { autoLogin });
      if (epoch !== generation) return;
      const same = bill && q.usage_day === bill.usage_day && q.daily_token_used === bill.daily_token_used;
      confirmation = manual || awaitingLogin ? (same ? "校准成功，用量未变 · " : "校准成功 · ") : "";
      awaitingLogin = false;
      loginUntil = 0;
      last = Date.now();
      bill = { ...q, reset: resetAt(q) };
      error = "";
      // Replace completed requests with the server total. Keep active streams
      // and requests started during this read until their next reconciliation.
      settled = 0;
      watermark = through;
      for (const id of pending.keys()) {
        if (id <= through && !active.has(id) && !inFlight.has(id)) pending.delete(id);
      }
      next = last + (pending.size ? 15000 : 60000);
      const boundary = last + bill.reset - q.server_ms;
      if (boundary > last) next = Math.min(next, boundary + 1500);
    } catch (e) {
      if (epoch !== generation) return;
      error = String(e);
      confirmation = "";
      awaitingLogin = error.includes("请打开 AI4S 平台完成登录");
      if (/登录|会话|自定义/.test(error)) bill = null;
      next = Date.now() + (awaitingLogin && Date.now() < loginUntil ? 8000 : 60000);
      if (manual && awaitingLogin) await openPlatform();
    } finally {
      busy = false;
      render();
      if (startLogin && connected) void refresh();
    }
  }

  let active = new Set();
  function update(snap) {
    const online = snap.session_state === "connected";
    if (online !== connected) {
      connected = online;
      startLogin = online;
      generation++;
      bill = null;
      pending.clear();
      active.clear();
      settled = next = 0;
      awaitingLogin = false;
      loginUntil = 0;
      confirmation = "";
      error = "";
    }
    if (connected) {
      const ids = new Set();
      const running = new Set();
      for (const row of snap.logs || []) {
        highest = Math.max(highest, row.id);
        if (row.status < 200 || row.status >= 300 || !/\/(messages|responses|completions)$/.test(row.path)) continue;
        ids.add(row.id);
        if (row.finish_reason === "streaming" || !row.finish_reason) running.add(row.id);
        if ((!bill && !busy && !running.has(row.id)) ||
            (row.id <= watermark && !pending.has(row.id) && !active.has(row.id))) continue;
        pending.set(row.id, (row.input_tokens || 0) + (row.output_tokens || 0));
        if (!running.has(row.id)) next = Math.min(next, Math.max(last + 5000, Date.now() + 1800));
      }
      for (const [id, cost] of pending) {
        if (!ids.has(id)) {
          settled += cost;
          pending.delete(id);
        }
      }
      active = running;
    }
    render();
    if (startLogin) queueMicrotask(() => {
      if (startLogin) void refresh();
    });
  }
  sync.onclick = () => refresh(true);
  byId("quotaLogin").onclick = openPlatform;
  window.addEventListener("focus", () => {
    if (visible() && (awaitingLogin || loginUntil)) refresh();
  });
  setInterval(() => {
    if (!visible()) {
      // Once enabled, keep sampling near both possible day boundaries even
      // when another tab is open. Do not poll an unauthenticated platform.
      if (!bill || error) return;
      const now = bill.server_ms + Date.now() - last;
      const nearMidnight = t => Math.abs(t - Math.round(t / day) * day) < 120000;
      if (!nearMidnight(now) && !nearMidnight(now + 8 * hour) && Math.abs(now - bill.reset) > 120000) return;
    }
    if (connected && Date.now() >= next) refresh();
    else render();
  }, 1000);
  return { update };
})();
