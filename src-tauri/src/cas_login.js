(function () {
  try {
    const host = (window.location.hostname || '').toLowerCase();
    const path = (window.location.pathname || '').toLowerCase();
    const search = (window.location.search || '').toLowerCase();
    const isHfutLogin =
      window.location.protocol === 'https:' &&
      host.endsWith('.hfut.edu.cn') &&
      (host.startsWith('cas.') || path.includes('login') || path.includes('cas'));
    if (!isHfutLogin) return;

    // WebVPN replaces fetch after document initialization. Keep local requests
    // out of its URL rewriting, including the fetch made inside Tauri invoke.
    const originalFetch = window.fetch;
    const localFetch = originalFetch.bind(window);
    const SAVED_USER = __USER_JSON__;
    const SAVED_PASS = __PASS_JSON__;
    const CAPTURE_ENABLED = __CAPTURE_FLAG__;
    const CAPTURE_NONCE = __NONCE_JSON__;
    const AUTO_LOGIN =
      __AUTO_FLAG__ && CAPTURE_ENABLED && !!CAPTURE_NONCE && !!SAVED_USER && !!SAVED_PASS;
    const PORT = __PORT__;
    const CAPTURE_URL = 'http://127.0.0.1:' + PORT + '/local/remember-cas';
    const OCR_URL = 'http://127.0.0.1:' + PORT + '/local/ocr-captcha';
    const REPORT_URL = 'http://127.0.0.1:' + PORT + '/local/login-report';
    const AUTO_KEY = 'hfut_ai4s_auto_' + CAPTURE_NONCE;
    const PAUSE_KEY = 'hfut_ai4s_paused_' + CAPTURE_NONCE;
    const REDIRECT_KEY = 'hfut_ai4s_cas_redirected_' + CAPTURE_NONCE;
    const MAX_OCR_ATTEMPTS = 3; // Local recognition only. Never retry a submission.
    const nativeSetter = Object.getOwnPropertyDescriptor(
      window.HTMLInputElement.prototype,
      'value'
    )?.set;

    function storageGet(key) {
      try {
        return window.sessionStorage.getItem(key) || '';
      } catch (_) {
        return '';
      }
    }

    function storageSet(key, value) {
      try {
        window.sessionStorage.setItem(key, String(value));
      } catch (_) {}
    }

    function isPaused() {
      return storageGet(PAUSE_KEY) === '1';
    }

    function pauseAuto() {
      storageSet(PAUSE_KEY, '1');
    }

    function getAttempts() {
      const n = parseInt(storageGet(AUTO_KEY), 10);
      return Number.isFinite(n) ? n : 0;
    }

    function reserveSubmission() {
      if (getAttempts() > 0) return false;
      storageSet(AUTO_KEY, 1);
      return getAttempts() === 1;
    }

    function wait(ms) {
      return new Promise((resolve) => setTimeout(resolve, ms));
    }

    async function waitFor(predicate, timeoutMs, intervalMs) {
      const started = Date.now();
      while (Date.now() - started < timeoutMs) {
        try {
          if (predicate()) return true;
        } catch (_) {}
        await wait(intervalMs || 200);
      }
      try {
        return !!predicate();
      } catch (_) {
        return false;
      }
    }

    function tauriInvoke(cmd, args) {
      const pageFetch = window.fetch;
      try {
        // Tauri starts its request synchronously. Restore the page function
        // before returning the promise, even if invoke throws.
        if (pageFetch !== originalFetch) {
          window.fetch = originalFetch;
          if (window.fetch !== originalFetch) return null;
        }
        const core = window.__TAURI__ && window.__TAURI__.core;
        if (core && typeof core.invoke === 'function') return core.invoke(cmd, args);
        const internals = window.__TAURI_INTERNALS__;
        if (internals && typeof internals.invoke === 'function') {
          return internals.invoke(cmd, args);
        }
      } catch (_) {
        return null;
      } finally {
        if (pageFetch !== originalFetch) window.fetch = pageFetch;
      }
      return null;
    }

    function invokeQuietly(cmd, args) {
      try {
        const pending = tauriInvoke(cmd, args);
        if (pending && typeof pending.then === 'function') pending.catch(() => {});
        return !!(pending && typeof pending.then === 'function');
      } catch (_) {
        return false;
      }
    }

    function isVisible(el) {
      if (!el) return false;
      const rect = el.getBoundingClientRect();
      if (rect.width <= 0 || rect.height <= 0) return false;
      const style = window.getComputedStyle(el);
      return style.display !== 'none' && style.visibility !== 'hidden';
    }

    function findInputs() {
      const passEl =
        document.querySelector('input[type="password"]:not([disabled])') ||
        document.querySelector('#password') ||
        document.querySelector('input[name="password"]');
      const userEl =
        document.querySelector('#username:not([disabled])') ||
        document.querySelector('input[name="username"]:not([disabled])') ||
        document.querySelector('input[placeholder*="学号"]:not([disabled])') ||
        document.querySelector('input[placeholder*="工号"]:not([disabled])') ||
        document.querySelector('input[placeholder*="账号"]:not([disabled])') ||
        document.querySelector('input[type="text"]:not([disabled])');
      return { userEl, passEl };
    }

    function findCaptchaImg() {
      return (
        document.getElementById('code-page') ||
        document.querySelector('#required-code img') ||
        document.querySelector('img[src*="vercode"]')
      );
    }

    function findCaptchaInput() {
      return (
        document.getElementById('capcha') ||
        document.querySelector('input[name="capcha"]') ||
        document.querySelector(
          'input[name*="captcha"], input[id*="captcha"], input[placeholder*="验证码"]'
        )
      );
    }

    function captchaVisible() {
      const wrapper = document.getElementById('required-code') || findCaptchaInput();
      return isVisible(wrapper) && !!findCaptchaInput();
    }

    function smsVisible() {
      return isVisible(document.getElementById('dynamic-code'));
    }

    function fillInput(el, value, overwrite) {
      if (!el || !value) return false;
      if (!overwrite && el.value) return false;
      if (el.value === value) return false;
      if (nativeSetter) {
        nativeSetter.call(el, value);
      } else {
        el.value = value;
      }
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.dispatchEvent(new Event('change', { bubbles: true }));
      return true;
    }

    function showBanner(text, sticky) {
      if (!document.body) return;
      const existing = document.getElementById('hfut-ai4s-prefill-tip');
      if (existing) existing.remove();
      const bar = document.createElement('div');
      bar.id = 'hfut-ai4s-prefill-tip';
      bar.textContent = text;
      bar.style.cssText =
        'position:fixed;top:12px;left:50%;transform:translateX(-50%);z-index:2147483647;padding:8px 16px;border-radius:99px;background:#13396a;color:#fff;font-size:12.5px;font-family:"Microsoft YaHei UI",system-ui,sans-serif;box-shadow:0 8px 24px rgba(19,57,106,0.28);pointer-events:none;';
      document.body.appendChild(bar);
      if (!sticky) {
        setTimeout(() => {
          if (bar.parentNode) bar.remove();
        }, 6000);
      }
    }

    let lastSent = '';
    let lastOcrInfo = '';

    function reportCredentials() {
      if (!CAPTURE_ENABLED) return;
      const { userEl, passEl } = findInputs();
      const u = (userEl?.value || '').trim();
      const p = passEl?.value || '';
      if (!u || !p) return;
      const sig = u + '\0' + p;
      if (sig === lastSent) return;
      lastSent = sig;
      if (
        invokeQuietly('remember_cas_credentials', {
          nonce: CAPTURE_NONCE,
          username: u,
          password: p,
        })
      ) {
        return;
      }
      const body = JSON.stringify({ nonce: CAPTURE_NONCE, username: u, password: p });
      try {
        localFetch(CAPTURE_URL, {
          method: 'POST',
          mode: 'cors',
          keepalive: true,
          headers: { 'Content-Type': 'text/plain' },
          body,
        }).catch(() => {});
      } catch (_) {}
    }

    function reportNeedManual(reason) {
      if (!CAPTURE_ENABLED) return;
      if (
        invokeQuietly('report_login_state', {
          nonce: CAPTURE_NONCE,
          state: 'need_manual',
          reason: reason || 'unknown',
        })
      ) {
        return;
      }
      try {
        localFetch(REPORT_URL, {
          method: 'POST',
          mode: 'cors',
          keepalive: true,
          headers: { 'Content-Type': 'text/plain' },
          body: JSON.stringify({
            nonce: CAPTURE_NONCE,
            state: 'need_manual',
            reason: reason || 'unknown',
          }),
        }).catch(() => {});
      } catch (_) {}
    }

    function handOver(reason) {
      if (isPaused()) return;
      pauseAuto();
      const messages = {
        credentials: '自动登录未完成：保存的学号或密码可能已变更，请在下方手动登录。',
        max_attempts: '本次已尝试自动登录，请手动完成后续验证。',
        captcha_missing: '未能获取验证码图片，请手动完成登录。',
        ocr_failed: '验证码识别失败，请手动输入验证码完成登录。',
        sms: '学校要求短信验证码，请手动完成登录。',
        no_form: '未能自动进入统一认证登录页，请手动完成登录。',
        timeout: '自动登录超时，请手动完成登录。',
        redirect_loop: '自动跳转统一认证未成功，请点击页面上的统一认证登录。',
        error: '自动登录出现异常，请手动完成登录。',
      };
      const detail =
        reason === 'ocr_failed' && lastOcrInfo ? '（' + lastOcrInfo + '）' : '';
      showBanner((messages[reason] || messages.error) + detail, true);
      reportNeedManual(reason);
    }

    function errorText() {
      const selectors = [
        '#errorusername',
        '#errorpassword',
        '#errorcode',
        '#msg_cont',
        '#error',
        '.errMessage',
      ];
      let text = '';
      for (const selector of selectors) {
        let nodes = [];
        try {
          nodes = document.querySelectorAll(selector);
        } catch (_) {}
        for (const node of nodes) {
          text += ' ' + (node.textContent || '');
        }
      }
      return text.replace(/\s+/g, ' ').trim();
    }

    function clearErrors() {
      for (const selector of ['#errorusername', '#errorpassword', '#errorcode', '.errMessage']) {
        try {
          document.querySelectorAll(selector).forEach((node) => {
            node.textContent = '';
          });
        } catch (_) {}
      }
    }

    function isCaptchaError(text) {
      return /验证码|校验码|captcha|vercode/i.test(text);
    }

    function isCredentialError(text) {
      return /密码|账号|用户名|用户不存在|锁定|冻结/i.test(text);
    }

    let listenersAttached = false;

    function attachCaptureListeners() {
      if (!CAPTURE_ENABLED || listenersAttached) return;
      listenersAttached = true;
      // A manual submission takes priority even while OCR is still pending.
      const markSubmitted = () => storageSet(AUTO_KEY, 1);
      document.addEventListener('submit', markSubmitted, true);
      document.addEventListener('submit', reportCredentials, true);
      document.addEventListener(
        'click',
        (event) => {
          const btn =
            event.target && event.target.closest
              ? event.target.closest(
                  'button, input[type="submit"], input[type="button"], a'
                )
              : null;
          if (btn) {
            if (btn.matches('#sb2, input[type="submit"], button[type="submit"]')) markSubmitted();
            reportCredentials();
          }
        },
        true
      );
      document.addEventListener(
        'keydown',
        (event) => {
          if (event.key === 'Enter') {
            markSubmitted();
            reportCredentials();
          }
        },
        true
      );
      document.addEventListener('change', reportCredentials, true);
      window.addEventListener('beforeunload', reportCredentials);
    }

    async function waitForCaptchaReady() {
      const started = Date.now();
      let lastSrc = '';
      let stable = 0;
      while (Date.now() - started < 6000) {
        const img = findCaptchaImg();
        if (img && img.complete && img.naturalWidth > 0) {
          const src = img.currentSrc || img.src || '';
          if (src === lastSrc) {
            stable += 1;
          } else {
            lastSrc = src;
            stable = 0;
          }
          if (stable >= 2 && (src.includes('time=') || Date.now() - started > 1200)) {
            return img;
          }
        }
        await wait(200);
      }
      return null;
    }

    async function refreshCaptcha(oldSrc) {
      const img = findCaptchaImg();
      if (!img) return null;
      const before = oldSrc || img.currentSrc || img.src || '';
      try {
        img.click();
      } catch (_) {}
      await wait(250);
      const current = findCaptchaImg();
      if (!current) return null;
      if ((current.currentSrc || current.src || '') === before) {
        try {
          current.src = 'vercode?time=' + Date.now();
        } catch (_) {}
      }
      const started = Date.now();
      while (Date.now() - started < 4000) {
        const src = current.currentSrc || current.src || '';
        if (current.complete && current.naturalWidth > 0 && src !== before) return current;
        await wait(150);
      }
      if (current.complete && current.naturalWidth > 0) return current;
      return null;
    }

    function acceptOcrData(data, source) {
      if (!data || typeof data.text !== 'string') {
        lastOcrInfo = source + ': 响应无效';
        return null;
      }
      if (data.ok === false) {
        lastOcrInfo = source + ': ' + (data.error || 'OCR 失败');
        return null;
      }
      const text = data.text.trim().toLowerCase();
      const confidence = Number(data.confidence) || 0;
      lastOcrInfo = source + ': 长度 ' + text.length + '，置信度 ' + confidence.toFixed(2);
      if (!/^[a-z0-9]{4}$/.test(text)) return null;
      if (confidence < 0.5) return null;
      return text;
    }

    async function solveCaptcha(img) {
      if (!img || !img.complete || img.naturalWidth <= 0) {
        lastOcrInfo = '验证码图片未加载';
        return null;
      }
      lastOcrInfo = '';
      let dataUrl = '';
      try {
        const canvas = document.createElement('canvas');
        canvas.width = img.naturalWidth;
        canvas.height = img.naturalHeight;
        const ctx = canvas.getContext('2d');
        if (!ctx) {
          lastOcrInfo = '无法创建画布';
          return null;
        }
        ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
        dataUrl = canvas.toDataURL('image/png');
      } catch (err) {
        lastOcrInfo = '读取图片失败: ' + String(err);
        return null;
      }
      const base64 = (dataUrl.split(',', 2)[1] || '').trim();
      if (!base64) {
        lastOcrInfo = '图片编码为空';
        return null;
      }
      const pending = tauriInvoke('ocr_captcha', { nonce: CAPTURE_NONCE, image: base64 });
      if (pending && typeof pending.then === 'function') {
        try {
          const data = await pending;
          const code = acceptOcrData(data, 'ipc');
          if (code) return code;
        } catch (err) {
          lastOcrInfo = 'ipc: ' + String(err);
        }
      }
      const ipcInfo = lastOcrInfo || 'ipc: 调用接口不可用';
      try {
        const response = await localFetch(OCR_URL, {
          method: 'POST',
          mode: 'cors',
          headers: { 'Content-Type': 'text/plain' },
          body: JSON.stringify({ nonce: CAPTURE_NONCE, image: base64 }),
        });
        const data = await response.json().catch(() => null);
        if (!response.ok && data && data.error) {
          lastOcrInfo = 'http ' + response.status + ': ' + data.error;
          return null;
        }
        return acceptOcrData(data, 'http');
      } catch (err) {
        lastOcrInfo = 'http: ' + String(err);
        return null;
      } finally {
        lastOcrInfo = ipcInfo + '；' + lastOcrInfo;
      }
    }

    async function clickLoginAndWait() {
      const btn =
        document.getElementById('sb2') ||
        document.querySelector('input.button-submit:not(.display-none)') ||
        document.querySelector('input[type="submit"]');
      if (!btn || btn.disabled || !reserveSubmission()) return 'no_form';
      btn.click();
      // If the page starts navigating, this document is replaced and this
      // function never returns. Otherwise look for server/AJAX error messages.
      for (let i = 0; i < 30; i++) {
        await wait(300);
        const err = errorText();
        if (err) {
          if (isCaptchaError(err)) return 'captcha_error';
          if (isCredentialError(err)) return 'credential_error';
          return 'other_error';
        }
      }
      return 'timeout';
    }

    async function autoLogin() {
      if (!AUTO_LOGIN || isPaused()) return false;
      const ready = await waitFor(
        () => {
          const { userEl, passEl } = findInputs();
          return !!(userEl && passEl && document.getElementById('fm1'));
        },
        10000,
        250
      );
      if (!ready) {
        handOver('no_form');
        return true;
      }

      // Some variants open on QR login; switch to the password form.
      const inputLogin = document.getElementById('InputLogin');
      if (inputLogin && !isVisible(inputLogin)) {
        const staticTab = document.getElementById('Quick2Static');
        if (staticTab) {
          staticTab.click();
          await wait(300);
        }
      }

      // A server-side failure returns to this page with an error message.
      const startupError = errorText();
      if (startupError) {
        if (isCaptchaError(startupError)) {
          if (getAttempts() > 0) {
            handOver('max_attempts');
            return true;
          }
        } else if (isCredentialError(startupError)) {
          handOver('credentials');
          return true;
        } else {
          handOver('error');
          return true;
        }
      }
      if (getAttempts() > 0) {
        handOver('max_attempts');
        return true;
      }

      const { userEl, passEl } = findInputs();
      if (!userEl || !passEl) {
        handOver('no_form');
        return true;
      }
      fillInput(userEl, SAVED_USER, true);
      fillInput(passEl, SAVED_PASS, true);
      reportCredentials();
      showBanner('正在自动识别验证码并登录 WebVPN…');

      let needRefresh = false;
      let rounds = 0;
      while (rounds < MAX_OCR_ATTEMPTS) {
        rounds += 1;
        const currentError = errorText();
        if (currentError && isCredentialError(currentError)) {
          handOver('credentials');
          return true;
        }

        let captchaInput = findCaptchaInput();
        let captchaRequired = !!(captchaInput && isVisible(captchaInput));
        if (!captchaRequired) {
          // The site's init AJAX may still be toggling the captcha block.
          await waitFor(() => captchaVisible() || smsVisible(), 5000, 200);
          captchaInput = findCaptchaInput();
          captchaRequired = captchaVisible();
        }
        if (smsVisible()) {
          handOver('sms');
          return true;
        }
        if (captchaRequired) {
          let img = null;
          if (needRefresh) {
            img = await refreshCaptcha('');
          } else {
            img = await waitForCaptchaReady();
          }
          if (!img) {
            needRefresh = true;
            await wait(200);
            continue;
          }
          const src = img.currentSrc || img.src;
          const code = await solveCaptcha(img);
          if (getAttempts() > 0) {
            handOver('max_attempts');
            return true;
          }
          if (img !== findCaptchaImg() || src !== (img.currentSrc || img.src) ||
              captchaInput !== findCaptchaInput() || !captchaInput || captchaInput.disabled) {
            handOver('captcha_missing');
            return true;
          }
          if (!code) {
            needRefresh = true;
            await wait(200);
            continue;
          }
          fillInput(captchaInput, code, true);
          if (captchaInput.value !== code) {
            handOver('captcha_missing');
            return true;
          }
        }

        if (getAttempts() > 0) {
          handOver('max_attempts');
          return true;
        }
        clearErrors();
        const outcome = await clickLoginAndWait();
        if (outcome === 'captcha_error') {
          handOver('max_attempts');
          return true;
        }
        if (outcome === 'credential_error') {
          handOver('credentials');
          return true;
        }
        if (outcome === 'other_error') {
          handOver('error');
          return true;
        }
        if (outcome === 'no_form') {
          handOver('no_form');
          return true;
        }
        if (outcome === 'timeout') {
          handOver('timeout');
          return true;
        }
        return true;
      }
      handOver('ocr_failed');
      return true;
    }

    function prefillSavedCredentials() {
      const { userEl, passEl } = findInputs();
      if (!userEl || !passEl) return false;
      if (SAVED_USER && SAVED_PASS) {
        const filledUser = fillInput(userEl, SAVED_USER, false);
        const filledPass = fillInput(passEl, SAVED_PASS, false);
        if (filledUser || filledPass) {
          const captchaEl = findCaptchaInput();
          const needsCode =
            captchaEl && !captchaEl.disabled && captchaEl.getClientRects().length;
          showBanner(
            needsCode
              ? '已预填学号和密码，请填写学校验证码后登录'
              : '已预填学号和密码，请核对后按学校提示登录'
          );
          if (needsCode) captchaEl.focus();
        }
      }
      return true;
    }

    function boot() {
      attachCaptureListeners();

      if (
        host === 'webvpn.hfut.edu.cn' &&
        path.replace(/\/+$/, '') === '/login' &&
        search.indexOf('cas_login=true') === -1
      ) {
        if (storageGet(REDIRECT_KEY) === '1') {
          if (AUTO_LOGIN) handOver('redirect_loop');
          return;
        }
        storageSet(REDIRECT_KEY, '1');
        const link = document.querySelector('#cas-login, a[href*="cas_login=true"]');
        const target = link && link.href ? link.href : '/login?cas_login=true';
        window.location.href = target;
        return;
      }

      if (AUTO_LOGIN) {
        if (
          document.getElementById('fm1') ||
          path.includes('/cas/') ||
          host.startsWith('cas.')
        ) {
          autoLogin().catch(() => handOver('error'));
        }
        return;
      }

      // First-time manual login (no saved credentials): keep the old behaviour
      // of pre-filling if the form appears a little late.
      let prefillTries = 0;
      const prefillTimer = setInterval(() => {
        prefillTries += 1;
        const form = document.getElementById('fm1');
        if (form && prefillSavedCredentials()) {
          clearInterval(prefillTimer);
        } else if (prefillTries >= 30) {
          clearInterval(prefillTimer);
        }
      }, 250);
    }

    if (document.readyState === 'loading') {
      window.addEventListener('DOMContentLoaded', boot, { once: true });
    } else {
      boot();
    }
  } catch (_) {}
})();
