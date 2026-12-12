(() => {
  const clean = (s) => (s || "").replace(/\u00a0/g, " ").replace(/[ \t]+/g, " ").trim();
  const rowsOf = (dl) => {
    const rows = [];
    const kids = Array.from(dl.children);
    for (let i = 0; i + 1 < kids.length; i += 2) {
      rows.push([clean(kids[i].textContent), clean(kids[i + 1].textContent)]);
    }
    return rows;
  };
  const cbInfo = (input) => {
    const label = input.closest("label");
    return {
      checked: !!input.checked,
      disabled: !!input.disabled,
      text: clean(label ? label.textContent : ""),
      aria: input.getAttribute("aria-label") || "",
    };
  };
  const sections = {};
  document.querySelectorAll("section[aria-label]").forEach((s) => {
    const name = s.getAttribute("aria-label");
    const rows = [];
    s.querySelectorAll("dl").forEach((dl) => rows.push(...rowsOf(dl)));
    const ps = Array.from(s.querySelectorAll("p")).map((p) => clean(p.textContent));
    const pres = Array.from(s.querySelectorAll("pre")).map((p) => p.textContent);
    const buttons = Array.from(s.querySelectorAll("button")).map((b) => ({
      text: clean(b.textContent),
      disabled: !!b.disabled,
      aria: b.getAttribute("aria-label") || "",
    }));
    const checkboxes = Array.from(s.querySelectorAll('input[type="checkbox"]')).map(cbInfo);
    const radios = Array.from(s.querySelectorAll('input[type="radio"]')).map((r) => ({
      checked: !!r.checked,
      disabled: !!r.disabled,
      aria: r.getAttribute("aria-label") || "",
    }));
    const table = [];
    s.querySelectorAll("table tbody tr").forEach((tr) => {
      table.push(Array.from(tr.querySelectorAll("td")).map((td) => clean(td.textContent)));
    });
    sections[name] = { rows, ps, pres, buttons, checkboxes, radios, table };
  });
  const modal = document.querySelector(".ant-modal");
  let modalInfo = null;
  const modalVisible = (() => {
    if (!modal) return false;
    const wrap = modal.closest(".ant-modal-wrap") || modal.parentElement;
    if (!wrap) return false;
    if (getComputedStyle(wrap).display === "none") return false;
    const r = modal.getBoundingClientRect();
    return r.height > 0 && r.width > 0;
  })();
  if (modal && modalVisible) {
    const rows = [];
    modal.querySelectorAll("dl").forEach((dl) => rows.push(...rowsOf(dl)));
    modalInfo = {
      title: clean((modal.querySelector(".ant-modal-title") || {}).textContent || ""),
      rows,
      paragraphs: Array.from(modal.querySelectorAll("p")).map((p) => clean(p.textContent)),
      checkboxes: Array.from(modal.querySelectorAll('input[type="checkbox"]')).map(cbInfo),
      buttons: Array.from(modal.querySelectorAll("button")).map((b) => ({
        text: clean(b.textContent),
        disabled: !!b.disabled,
      })),
    };
  }
  const kw = Array.from(document.querySelectorAll("p, code")).map((e) => clean(e.textContent));
  return {
    captured_at_utc: new Date().toISOString(),
    url: location.href,
    title: document.title,
    viewport: { w: window.innerWidth, h: window.innerHeight, dpr: window.devicePixelRatio },
    scrollY: window.scrollY,
    sections,
    modal: modalInfo,
    idempotency_line: kw.filter((t) => t.startsWith("Idempotency Key"))[0] || null,
    body_text: clean(document.body.innerText),
  };
})()
