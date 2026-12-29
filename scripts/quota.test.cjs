const test = require("node:test");
const assert = require("node:assert/strict");
const vm = require("node:vm");
const fs = require("node:fs");
const source = fs.readFileSync(__dirname + "/../frontend/quota.js", "utf8");
function setup() {
  const els = {};
  const get = id => els[id] ??= {classList:{toggle(){}}, getAttribute:()=>"true"};
  const ctx = {
    queueMicrotask(fn) { ctx.onConnect = fn; },
    document: {getElementById:get}, setInterval(fn) { ctx.tick = fn; },
    window: {addEventListener(name, fn) { ctx[name] = fn; }},
    invoke: async () => ctx.response
  };
  get("quotaNote").dataset = {};
  const quota = vm.runInNewContext(source + "\ndailyQuota", ctx);
  const update = (...logs) => quota.update({session_state:"connected", logs});
  update();
  async function read(used, time="2026-12-29T07:33:00Z", day="2026-12-29") {
    ctx.response = {usage_day:day, daily_token_used:used, daily_token_limit:100000000, server_ms:Date.parse(time)};
    await get("quotaSync").onclick();
  }
  return { get, update, read, quota, ctx, left:()=>get("quotaLeft").textContent };
}
const row = (id, output_tokens, finish_reason="streaming") => ({
  id, status:200, path:"/v1/chat/completions", input_tokens:31, output_tokens, finish_reason
});
test("replace progress per request, reconcile completed calls and keep active ones", async () => {
  const {read,left,update} = setup();
  await read(117947);
  assert.equal(left(),"99,882,053");
  update(row(1,10));
  update(row(1,37,"stop"),row(2,1));
  assert.equal(left(),"≈ 99,881,953");
  await read(118015);
  assert.equal(left(),"≈ 99,881,953");
  update(row(1,37,"stop"),row(2,5,"stop"));
  update();
  assert.equal(left(),"≈ 99,881,949");
  await read(118236);
  assert.equal(left(),"99,881,764");
});
test("rollover follows billing day and logout drops balance", async () => {
  const {read,left,get,quota} = setup();
  await read(99999999,"2026-12-29T15:59:52Z");
  await read(0,"2026-12-29T16:00:10Z","2026-12-30");
  assert.equal(left(),"100,000,000");
  assert.match(get("quotaClock").textContent,/00:00/);
  assert.match(get("quotaNote").textContent,/换日观测/);
  quota.update({session_state:"disconnected"});
  assert.equal(left(),"—");
});
test("server still on previous day at Beijing midnight",async()=>{
  const {read,get,left} = setup();
  await read(101000000,"2026-12-29T16:01:20Z");
  assert.match(get("quotaClock").textContent,/08:00/);
  assert.equal(left(),"0");
});
test("expired platform session hides stale data", async()=>{
  const {read,get,left,ctx} = setup();
  await read(100);
  ctx.invoke = async()=>{throw "请登录"};
  await get("quotaSync").onclick();
  assert.equal(left(),"—");
});
test("manual calibration opens platform once and retries on focus", async () => {
  const {ctx,get,read,left} = setup();
  await read(100);
  let login = false, opens = 0;
  ctx.invoke = async cmd => {
    if (cmd === "open_platform_window") { opens++; return; }
    if (!login) throw "请打开 AI4S 平台完成登录，再校准额度";
    return ctx.response;
  };
  await get("quotaSync").onclick();
  assert.equal(opens,1);
  assert.match(get("quotaNote").textContent,/统一身份认证/);
  login = true;
  ctx.focus();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(left(),"99,999,900");
  assert.match(get("quotaNote").textContent,/校准成功/);
  await get("quotaSync").onclick();
  assert.match(get("quotaNote").textContent,/用量未变/);
  assert.equal(opens,1);
});
test("background checks never open login windows",async()=>{
  const {ctx,get} = setup();
  const calls = [];
  ctx.invoke = async cmd => {calls.push(cmd);throw "请打开 AI4S 平台完成登录，再校准额度";};
  ctx.tick();
  await new Promise(resolve=>setImmediate(resolve));
  assert.deepEqual(calls,["get_daily_quota"]);
  assert.equal(get("quotaSync").textContent,"登录并校准");
});
test("connect triggers SSO once outside the logs tab, reconnect triggers it again", async () => {
  const {ctx,quota,update} = setup();
  ctx.document.hidden = true;
  const calls = [];
  ctx.invoke = async (cmd,args) => {
    calls.push([cmd,args.autoLogin]);
    return {usage_day:"2026-12-29",daily_token_used:1,daily_token_limit:100,server_ms:Date.parse("2026-12-29T01:00Z")};
  };
  ctx.onConnect();
  await new Promise(resolve=>setImmediate(resolve));
  update();
  ctx.onConnect();
  assert.deepEqual(calls,[["get_daily_quota",true]]);
  quota.update({session_state:"disconnected"});
  update();
  ctx.onConnect();
  await new Promise(resolve=>setImmediate(resolve));
  assert.deepEqual(calls,[["get_daily_quota",true],["get_daily_quota",true]]);
});
test("platform login clicks only the official SSO button once per window", () => {
  const js = fs.readFileSync(__dirname + "/../src-tauri/src/platform_login.js","utf8");
  const store = new Map();
  let clicks = 0, wrong = 0;
  const window = {};
  window.top = window;
  const ctx = {
    window, location: {origin:"https://webvpn.hfut.edu.cn", pathname:"/http/77726476706e69737468656265737421a1a013d2746126022a5bc7fec802/",hash:"#/login"},
    sessionStorage: {getItem:k=>store.get(k),setItem:(k,v)=>store.set(k,v)},
    document:{querySelectorAll:()=>[
      {innerText:"登录", getClientRects:()=>[1],click(){wrong++}},
      {innerText:"统一身份认证",getClientRects:()=>[1],click(){clicks++}}
    ]},
    setInterval(fn){ctx.tick=fn},clearInterval(){ctx.tick=null}
  };
  vm.runInNewContext(js,ctx);
  ctx.tick();
  vm.runInNewContext(js,ctx);
  assert.equal(ctx.tick,null);
  assert.equal(clicks,1);
  assert.equal(wrong,0);
  store.clear();
  ctx.location.origin="https://example.invalid";
  vm.runInNewContext(js,ctx);
  assert.equal(ctx.tick,null);
});
