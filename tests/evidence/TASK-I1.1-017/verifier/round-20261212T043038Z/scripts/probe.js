(() => {
  const clean = (s) => (s || "").replace(/\u00a0/g, " ").replace(/[ \t]+/g, " ").trim();
  const btns = Array.from(document.querySelectorAll("button,a,[role=menuitem],[role=tab]")).map((e) => ({
    tag: e.tagName, text: clean(e.textContent), role: e.getAttribute("role")||"", aria: e.getAttribute("aria-label")||""
  })).filter(b => b.text || b.aria);
  return { url: location.href, body: clean(document.body.innerText).slice(0,2000), buttons: btns };
})()
