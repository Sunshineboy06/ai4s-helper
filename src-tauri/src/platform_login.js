(() => {
  if (window.top !== window || location.origin + location.pathname !==
    "https://webvpn.hfut.edu.cn/http/77726476706e69737468656265737421a1a013d2746126022a5bc7fec802/") return;
  const key = "hfut-helper-sso-clicked";
  if (sessionStorage.getItem(key)) return;
  let attempts = 0;
  const timer = setInterval(() => {
    if (++attempts >= 60) clearInterval(timer);
    if (location.hash.split("?")[0] !== "#/login") return;
    const button = [...document.querySelectorAll("button")].find(b =>
      !b.disabled && b.getClientRects().length &&
      /^(CAS)?统一(身份)?认证(登录)?$/i.test(b.innerText.replace(/\s/g, "")));
    if (!button) return;
    clearInterval(timer);
    sessionStorage.setItem(key, "1");
    button.click();
  }, 250);
})();
