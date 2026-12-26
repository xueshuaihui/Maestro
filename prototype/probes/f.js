(() => {
  const R=[]; const log=(tag,ok,d)=>R.push({tag,ok:!!ok,detail:d===undefined?null:d});
  const $=s=>document.querySelector(s), $$=s=>Array.from(document.querySelectorAll(s));
  const click=s=>{const e=$(s); if(!e) throw new Error('missing '+s); e.click();};
  const fire=(el,t)=>el.dispatchEvent(new Event(t,{bubbles:true}));
  const setVal=(s,v)=>{const e=$(s); if(!e) throw new Error('missing '+s); e.value=v; fire(e,'input'); fire(e,'change');};
  const S=()=>window.__v6.state();
  try{
    // F1 执行器页：5 条 · 四列状态分开 · 健康 3
    click('#nav-executors');
    const t=$('#view').innerText.replace(/\s+/g,' ');
    const rows=$$('#execTable tbody tr').length || $$('#view table tbody tr').length;
    log('F1 执行器页：5 条 CLI、discovery/health/auth/adapter 四列分开、健康 3、权重可解释',
        window.__v6.healthy()===3 && S().executors.length===5 && rows===5
        && /ide/.test(t) && /terminal/.test(t) && /resume/.test(t) && /unhealthy|不健康/.test(t),
        {healthy:window.__v6.healthy(), rows:rows});

    // F2 会话页：逐轮转录可展开、预算显示
    click('#nav-sessions'); click('#open-S-103');
    const mt=$('#modal')?$('#modal').innerText.replace(/\s+/g,' '):'';
    log('F2 会话详情：逐轮转录 + token 预算（used/budget）可见',
        /\d+ 轮/.test(mt) && /\d+(\.\d+)?k?\s*\/\s*\d+k/.test(mt),
        {modal:mt.slice(0,160)});
    click('[data-act=closeModal]');

    // F3 cite 芯片都指向 docs/（不许自造来源）
    const cites=[];
    window.__v6.pages().forEach(p=>{ window.__v6.go(p); $$('.cite').forEach(e=>cites.push(e.textContent.trim())); });
    const okDoc=cites.every(c=>/^docs\/(0\d|1\d)(\s|$|§| ·)/.test(c));
    log('F3 每条口径都有 cite，且全部以 docs/NN 开头（无自造来源）',
        cites.length>=15 && okDoc,
        {count:cites.length, uniq:[...new Set(cites)].slice(0,10)});

    // F4 ≤90s：超过 90 s 时计时条变红（over）
    click('#nav-launch');
    S().metrics.start=Date.now()-95000;
    if(typeof tickMetrics==='function') tickMetrics();
    const bar=$('#metricsBar');
    const used=$('#mUsed')?$('#mUsed').textContent:'';
    log('F4 计时器 >90 s 变红告警（目标口径可被判违规）',
        !!bar && /over/.test(bar.className) && /9[0-9]\.\d/.test(used),
        {cls:bar&&bar.className, used:used});

    // F5 一次提交：草案页四检全绿时按钮文案与提示一致
    setVal('#plainInput','对账页要支持差异导出，5 万行以内 3 秒出结果'); click('#genDraft');
    const hint=$('#launchBtn')?$('#launchBtn').parentElement.innerText.replace(/\s+/g,' '):'';
    log('F5 开工按钮提示写明「一次提交（需求+方案+映射+执行器计划）」',
        /一次提交/.test(hint) && $('#launchBtn').hasAttribute('disabled')===false,
        {hint:hint.slice(0,110)});
  }catch(e){ log('EXCEPTION',false,e.message); }
  return JSON.stringify(R);
})()
