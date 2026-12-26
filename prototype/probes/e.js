(() => {
  const R=[]; const log=(tag,ok,d)=>R.push({tag,ok:!!ok,detail:d===undefined?null:d});
  const $=s=>document.querySelector(s), $$=s=>Array.from(document.querySelectorAll(s));
  const click=s=>{const e=$(s); if(!e) throw new Error('missing '+s); e.click();};
  const fire=(el,t)=>el.dispatchEvent(new Event(t,{bubbles:true}));
  const setVal=(s,v)=>{const e=$(s); if(!e) throw new Error('missing '+s); e.value=v; fire(e,'input'); fire(e,'change');};
  const S=()=>window.__v6.state();
  const txt=s=>{const e=$(s); return e? e.innerText.replace(/\s+/g,' '):''};
  try{
    click('#nav-launch'); setVal('#plainInput','对账页要支持差异导出，5 万行以内 3 秒出结果'); click('#genDraft'); click('#launchBtn');

    // ---- E1 ContextPack 逐条「为什么带入」 ----
    click('#nav-knowledge'); click('#tab-business');
    click('#packPreview');
    const t1=txt('#packResult');
    const hdr=/条目.来源.适用范围.命中原因.token/.test(t1);
    const rows=$$('#packResult tbody tr').length;
    const hasSrc=/K-001/.test(t1) && /DEF-118/.test(t1) && /流程 A/.test(t1) && /\d{2,4} /.test(t1);
    log('E1 ContextPack 每条给 来源/适用范围/命中原因/token（不只是条数+content_hash）',
        hdr && rows>=1 && hasSrc && /剔除 \d+ 条/.test(t1),
        {rows:rows, header:hdr, box:t1.slice(0,190)});

    // ---- E2 改源产物 → K-001 自动 stale ----
    const k1b=JSON.parse(JSON.stringify(S().knowledge.find(k=>k.id==='K-001')));
    click('#bumpSrc');
    const k1=S().knowledge.find(k=>k.id==='K-001');
    log('E2 改源产物（验收 3→4 条）→ K-001 自动 stale 并给出原因',
        k1b.state==='approved' && k1.state==='stale' && /验收由 3 条改为 4 条/.test(k1.staleWhy||''),
        {before:k1b.state, after:k1.state, why:k1.staleWhy, srcAcc:S().srcAcc});

    // ---- E3 stale 条目从 ContextPack 自动剔除，能看到是哪条、为什么 ----
    click('#packPreview');
    const t2=txt('#packResult'), drop=txt('#packDrop');
    const brought=S().launched? S().launched.knowledgeBrought.map(k=>k.id):[];
    log('E3 stale 条目自动从上下文剔除（剔除区点名 K-001 + 原因，纳入条数 -1）',
        /剔除 \d+ 条/.test(t2) && /K-001/.test(drop) && /stale/.test(drop) && /source_hash 不匹配/.test(drop)
        && t2.indexOf('纳入 4 条')<0,
        {dropSummary:(drop||'').slice(0,160), box:t2.slice(0,150), broughtAtLaunch:brought});

    // ---- E4 复原 ----
    click('#restoreSrc');
    log('E4 复原源产物 → K-001 回到 approved（可反复演示）',
        S().knowledge.find(k=>k.id==='K-001').state==='approved' && S().srcAcc===3);

    // ---- E5 8 步演示路线可走完 ----
    click('#nav-launch'); click('[data-act=tourStart]');
    const titles=[]; const nums=[]; const pages=[];
    for(let i=0;i<8;i++){ titles.push(txt('#tourBar .tx b')); nums.push(txt('#tourBar .n')); pages.push(S().page); click('[data-act=tourNext]'); }
    const ended=!$('#tourBar');
    log('E5 演示路线 8 步依次走完（步号 1/8→8/8，跨 5 页以上，末尾收束）',
        titles.filter(Boolean).length===8 && new Set(titles).size===8 && /演示路线 1\/8/.test(nums[0]) && /演示路线 8\/8/.test(nums[7]) && new Set(pages).size>=5 && ended,
        {nums:nums, titles:titles, pages:pages, ended:ended});

    // ---- E6 导航 ≤10 条、8 页 ----
    const navIds=$$('#side .nav').map(e=>e.getAttribute('data-page'));
    log('E6 导航条目 ≤10 且与 8 页一致', navIds.length>0 && navIds.length<=10 && navIds.length===window.__v6.pages().length, {nav:navIds, pages:window.__v6.pages()});
  }catch(e){ log('EXCEPTION',false,e.message); }
  return JSON.stringify(R);
})()
