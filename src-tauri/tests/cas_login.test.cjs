const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const path = require('node:path');

const script = fs.readFileSync(path.join(__dirname, '../src/cas_login.js'), 'utf8');
function setup() {
  const calls = [];
  const original = async (url) => {
    calls.push(url);
    throw new Error('offline');
  };
  const page = () => assert.fail('local request went through WebVPN');
  const window = {
    location: new URL('https://webvpn.hfut.edu.cn/cas/login'),
    fetch: original,
    HTMLInputElement: class {},
  };
  const document = {
    createElement: () => ({
      getContext: () => ({ drawImage() {} }),
      toDataURL: () => 'data:image/png;base64,AA==',
    }),
  };
  vm.runInNewContext(script.replace('function boot() {',
    'window.api = { tauriInvoke, solveCaptcha, info: () => lastOcrInfo }; return; function boot() {'), {
    window, document, __USER_JSON__: '', __PASS_JSON__: '', __NONCE_JSON__: 'test',
    __CAPTURE_FLAG__: true, __AUTO_FLAG__: false, __PORT__: 8787,
  });
  window.fetch = page;
  return { window, page, original, calls };
}

test('IPC uses the initial fetch and restores WebVPN before awaiting', async () => {
  const { window, original, page } = setup();
  window.__TAURI__ = { core: { invoke: () => Promise.resolve(window.fetch) } };
  const pending = window.api.tauriInvoke('test', {});
  assert.equal(window.fetch, page);
  assert.equal(await pending, original);
  window.__TAURI__.core.invoke = () => { throw new Error('sync'); };
  assert.equal(window.api.tauriInvoke('test', {}), null);
  assert.equal(window.fetch, page);
});

test('fallback stays local and reports both failures', async () => {
  const { window, page, calls } = setup();
  window.__TAURI_INTERNALS__ = { invoke: async () => { throw new Error('ipc error'); } };
  const result = await window.api.solveCaptcha({ complete: true, naturalWidth: 1, naturalHeight: 1 });
  assert.equal(result, null);
  assert.deepEqual(calls, ['http://127.0.0.1:8787/local/ocr-captcha']);
  assert.match(window.api.info(), /ipc error.*offline/);
  assert.equal(window.fetch, page);
});

test('offline form gets the mock result, clicks once and stops on rejection or reload', async () => {
  const storage = new Map();
  let clicks = 0;
  let onRecognize = () => {};
  const listeners = {};
  const events = [];
  const input = () => ({ value: '', dispatchEvent() {}, getBoundingClientRect: () => ({width: 1, height: 1}) });
  const user = input(), pass = input(), code = input();
  code.dispatchEvent = e => events.push(e.type);
  const error = { textContent: '' };
  const elements = {
    fm1: {}, capcha: code,
    'code-page': { complete: true, naturalWidth: 100, naturalHeight: 32, src: 'test?time=1' },
    sb2: { click() {
      assert.equal(code.value, 'abcd');
      clicks++;
      error.textContent = '验证码错误';
    }},
  };
  const window = {
    location: new URL('https://webvpn.hfut.edu.cn/cas/login'),
    fetch: () => { throw new Error('unexpected network'); },
    HTMLInputElement: class {},
    sessionStorage: {getItem: key => storage.get(key), setItem: (k,v) => storage.set(k,v)},
    getComputedStyle: () => ({display: 'block', visibility: 'visible'}),
    addEventListener() {},
    __TAURI__: {core: {invoke: async cmd => {
      if (cmd !== 'ocr_captcha') return true;
      onRecognize();
      return {text:'ABCD', confidence:0.99};
    }}},
  };
  const document = {
    body: {appendChild() {}},
    addEventListener(type, listener) { listeners[type] = listener; },
    getElementById: id => elements[id],
    querySelector: sel => sel.startsWith('#username') ? user : sel.includes('password') ? pass : null,
    querySelectorAll: sel => sel === '#errorcode' ? [error] : [],
    createElement: () => ({style: {}, getContext: () => ({drawImage() {}}), toDataURL: () => 'data:image/png;base64,AA=='}),
  };
  const run = async () => {
    vm.runInNewContext(script.replace('function boot() {',
      'attachCaptureListeners(); window.start = autoLogin; return; function boot() {'), {
      window, document, Event, __USER_JSON__: 'mock', __PASS_JSON__: 'mock',
      __NONCE_JSON__: 'offline', __CAPTURE_FLAG__: true, __AUTO_FLAG__: true,
      __PORT__: 8787, setTimeout: cb => cb(),
    });
    await window.start();
  };
  await run();
  assert.equal(clicks, 1);
  assert.deepEqual(events, ['input', 'change']);
  storage.delete('hfut_ai4s_paused_offline');
  error.textContent = '';
  await run();
  assert.equal(clicks, 1);
  storage.clear();
  code.value = '';
  onRecognize = () => listeners.click({target: {closest: () => ({matches: () => true})}});
  await run();
  assert.equal(code.value, '');
  assert.equal(clicks, 1);
  storage.clear();
  onRecognize = () => { elements['code-page'].src = 'test?time=2'; };
  await run();
  assert.equal(code.value, '');
  assert.equal(clicks, 1);
  storage.clear();
  onRecognize = () => {};
  delete elements.sb2;
  elements.fm1.submit = () => { clicks++; };
  window.formSubmit = elements.fm1.submit;
  await run();
  assert.equal(clicks, 1);
});
