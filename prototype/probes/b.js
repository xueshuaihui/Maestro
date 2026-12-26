(() => {
  const R=[]; const log=(tag,ok,d)=>R.push({tag,ok:!!ok,detail:d===undefined?null:d});
  const $=s=>document.querySelector(s);
  const click=s=>{const e=$(s); if(!e) throw new Error('missing '+s); e.click();};
  const fire=(el,t)=>el.dispatchEvent(new Event(t,{bubbles:true}));
  const setVal=(s,v)=>{const e=$(s); if(!e) throw new Error('missing '+s); e.value=v; fire(e,'input'); fire(e,'change');};
  const S=()=>window.__v6.state();
  const toasts=()=>Array.from(document.querySelectorAll('#toastRoot .toast')).map(x=>x.textContent);
  try{
    // ---- 空机：0 CLI → env 红 → 禁用 → 无 Run ----
    click('#nav-setup');
    click('#machineEmpty');
    const n0=S().executors.length, healthy0=window.__v6.healthy();
    click('#nav-launch');
    setVal('#plainInput','对账页要支持差异导出，5 万行以内 3 秒出结果');
    click('#genDraft');
    const cm0=window.__v6.checksMap();
    click('#nav-launch');
    const lcEnv=$('#lc-env')?{cls:$('#lc-env').className, txt:$('#lc-env').textContent}:null;
    log('B1 空机初始态：0 CLI → 开工页 env 红（可见 chip）、空机引导条、无 Run',
        n0===0 && healthy0===0 && cm0.env===false && !!$('#emptyMachine') && !!lcEnv && lcEnv.cls.indexOf('r')>=0 && lcEnv.txt.indexOf('0 个健康 CLI')>=0 && S().run===null,
        {execs:n0, healthy:healthy0, env:cm0.env, why:window.__v6.checkReason().env, chip:lcEnv, emptyBanner:!!$('#emptyMachine')});
    // ---- 扫描 + 接入 1 个 → 回开工可开工 ----
    click('#nav-setup'); click('#scanBtn');
    const cands=S().scanned?S().scanned.length:0;
    click('#adopt-cursor');
    const h1=window.__v6.healthy(), n1=S().executors.length;
    click('#backToLaunch');
    const cm1=window.__v6.checksMap();
    const mStart=window.__v6.metrics();
    const lcAfter=$('#lc-env')?{cls:$('#lc-env').className, txt:$('#lc-env').textContent}:null;
    click('#genDraft');
    const btnDis=$('#launchBtn')?$('#launchBtn').hasAttribute('disabled'):null;
    const green=!!lcAfter && lcAfter.cls.split(/\s+/).indexOf('g')>=0;
    log('B2 接入 1 个 CLI 后回开工：env 绿（chip）、计时从头走、草案页按钮可点',
        cands===5 && n1===1 && h1===1 && cm1.env===true && green && mStart.frozen===null && mStart.inputs===0 && btnDis===false,
        {candidates:cands, execs:n1, healthy:h1, env:cm1.env, chip:lcAfter, metrics:{inputs:mStart.inputs, clicks:mStart.clicks}, btnDisabled:btnDis});
    click('#launchBtn');
    log('B3 空机接 1 个 CLI 后能开工（≤90s 口径可读）',
        !!S().run && S().run.nodes.length===9 && typeof S().metrics.frozen.elapsed==='number',
        {run:S().run&&S().run.id, elapsed:S().metrics.frozen.elapsed});

    // ---- 恢复演示机 + 表单式一屏 ----
    click('#nav-setup'); click('#machineReady');
    log('B4 恢复演示机：5 CLI / 健康 3', S().executors.length===5 && window.__v6.healthy()===3);
    click('#nav-wizard');
    const wizTxt=$('#view').innerText.replace(/\s+/g,' ');
    const steps=document.querySelectorAll('[data-act=wizStep]').length;
    const hasAll=['标题','验收清单','流程与执行器策略','节点映射','一次提交并开工'].every(k=>wizTxt.indexOf(k)>=0);
    log('B5 表单式是一屏：无步骤条（0 个 wizStep），标题/描述/验收/流程/映射/策略/一次提交同屏',
        steps===0 && hasAll && !!$('#wizSubmit'),
        {stepButtons:steps, fields:{title:!!$('#wizTitle'), acc:!!$('#wizAcc'), map:!!$('[data-model=map]'), policy:!!$('[data-model=policy]'), submit:!!$('#wizSubmit')}});
    // 共用同一份草案对象
    setVal('#wizTitle','对账页差异导出（表单式）');
    const shared=S().draft.title;
    click('#nav-draft');
    const onDraft=$('#draftTitle')?$('#draftTitle').value:null;
    log('B6 两式共用同一份草案对象（表单改标题→草案页同值）', shared==='对账页差异导出（表单式）' && onDraft===shared, {shared:shared, draftPage:onDraft});
    // 表单式提交
    click('#nav-wizard');
    const okW=window.__v6.ready();
    click('#wizSubmit');
    log('B7 表单式底部一次提交即开工（四检全绿时）', okW===true && !!S().run && S().page==='draft', {ready:okW, run:S().run&&S().run.id, page:S().page});
  }catch(e){ log('EXCEPTION',false,e.message); }
  return JSON.stringify(R);
})()
