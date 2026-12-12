(() => {
  const clean=(s)=>(s||"").replace(/\u00a0/g," ").replace(/[ \t]+/g," ").trim();
  const rows=Array.from(document.querySelectorAll("section[aria-label='Database (diagnostics)'] table tbody tr")).map(tr=>{
    const radios=Array.from(tr.querySelectorAll("input")).map(i=>({type:i.type,checked:i.checked,disabled:i.disabled,aria:i.getAttribute('aria-label')||""}));
    return {text:clean(tr.textContent), html:tr.innerHTML.slice(0,900), radios};
  });
  const radios=Array.from(document.querySelectorAll("section[aria-label='Database (diagnostics)'] input")).map(i=>({type:i.type,checked:i.checked,disabled:i.disabled,aria:i.getAttribute('aria-label')||""}));
  return {rows, radios};
})()
