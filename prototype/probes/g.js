(() => {
  // g.js — 本轮 9 条原型补强的探针（docs/12 REQ-V2-09/12/13/14/15/17/23）
  const R=[]; const log=(tag,ok,d)=>R.push({tag,ok:!!ok,detail:d===undefined?null:d});
  const $=s=>document.querySelector(s);
  const click=s=>{const e=$(s); if(!e) throw new Error('missing '+s); e.click();};
  const fire=(el,t)=>el.dispatchEvent(new Event(t,{bubbles:true}));
  const setVal=(s,v)=>{const e=$(s); if(!e) throw new Error('missing '+s); e.value=v; fire(e,'input'); fire(e,'change');};
  const S=()=>window.__v6.state();
  const toasts=()=>Array.from(document.querySelectorAll('#toastRoot .toast')).map(x=>x.textContent);
  const txt=s=>{const e=$(s); return e? e.innerText.replace(/\s+/g,' '):null;};
  const sleep=ms=>{const t=Date.now(); while(Date.now()-t<ms){} };
  try{
    // ---------------- 准备：一句话 → 草案 → 开工 ----------------
    click('#nav-launch');
    setVal('#plainInput','对账页要支持差异导出，5 万行以内 3 秒出结果');
    click('#genDraft');
    click('#launchBtn');

    // ---- G1 耗时改为派生：started_at/finished_at，中断定格、恢复继续走 ----
    const run=()=>window.__v6.run();
    const n1=run().nodes.find(n=>n.id==='N1');
    const n4=run().nodes.find(n=>n.id==='N4');
    const g1a = n1.started_at!=null && n1.finished_at==null && typeof n1.elapsedMs!=='number';   // 不再有常量 elapsedMs
    const e1=window.__v6.facts('N1').elapsed;
    const e4=window.__v6.facts('N4').elapsed;
    click('#nav-run');
    click('[data-act=interrupt][data-id=N1]');
    const f1=run().nodes.find(n=>n.id==='N1').finished_at;
    const frozen=window.__v6.facts('N1').elapsed;
    sleep(260);
    const stillFrozen=window.__v6.facts('N1').elapsed;
    click('[data-act=resume][data-id=N1]');
    setVal('#resumeTool','cursor');
    click('#resumeConfirm');
    const restarted=run().nodes.find(n=>n.id==='N1').finished_at===null;
    sleep(260);
    const grown=window.__v6.facts('N1').elapsed;
    const grownMs=window.__v6.facts('N1').elapsedMs;
    const frozenMs=(()=>{const g=frozen.match(/(\d+)\s*分\s*(\d+)\s*秒/); return g? (+g[1]*60+ +g[2])*1000 : null;})();
    log('G1 耗时由 started_at/finished_at 派生（无常量）：未派发=—，中断定格，恢复继续累加',
        g1a && /\d/.test(e1||'') && e4==='—' && f1!=null && frozen===stillFrozen && restarted && grownMs>((frozenMs||0))
        && run().nodes.find(n=>n.id==='N4').started_at==null,
        {started_at:!!n1.started_at, hasConstant:typeof n1.elapsedMs==='number', e1, e4, frozen, stillFrozen, restarted, grown, grownMs});

    // ---- G2 宿主 session id 旧 → 新并排（不只在事件流里）----
    click('#detail-N1');
    const hs=txt('#factHostSess');
    const inModal = !!$('#modal') && $('#modal').contains(document.activeElement);
    log('G2 节点详情宿主 session 旧→新并排且弹窗打开即得焦点',
        !!hs && hs.indexOf('→')>0 && (hs.match(/HS-/g)||[]).length>=2 && inModal,
        {factHostSess:hs, focusInModal:inModal});
    // 顺手验 G9-a：Esc 关闭且焦点回触发元素
    window.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true}));
    const closed = !$('#modal');
    const backTo = document.activeElement && document.activeElement.id;
    log('G9a 弹窗 Esc 关闭、焦点回到触发按钮', closed && backTo==='detail-N1', {closed, backTo});

    // ---- G3 轮次/产物随状态机：重派后轮次清零、产物标「上一 attempt」----
    const t0=window.__v6.facts('N1').turns;
    const a0=(window.__v6.facts('N1').artifacts||[]).length;
    click('[data-act=interrupt][data-id=N1]');
    click('[data-act=reassign][data-id=N1]');
    click('#reassignConfirm');           // 默认 restart：从头执行
    const f1b=window.__v6.facts('N1');
    log('G3 重派后轮次清零重启、产物保留为「上一 attempt 产物」（restart 记已丢弃）',
        t0>0 && a0>0 && f1b.turns===0 && (f1b.artifacts||[]).length===0 && (f1b.prevArtifacts||[]).length===a0
        && f1b.started_at==null && f1b.attempt===3 && f1b.assignment_no===2,
        {beforeTurns:t0, beforeArts:a0, afterTurns:f1b.turns, afterArts:(f1b.artifacts||[]).length,
         prevArts:(f1b.prevArtifacts||[]).length, started_at:f1b.started_at, attempt:f1b.attempt, no:f1b.assignment_no});
    click('#detail-N1');
    const d3=txt('#factArtifacts');
    log('G3b 详情里能看见「上一 attempt 产物（已丢弃）」', !!d3 && d3.indexOf('上一 attempt 产物')>=0, {text:d3});
    window.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true}));

    // ---- G4 ContextPack 预算预设：默认路径就能触发截断 ----
    click('#nav-knowledge');
    const b8=$('#packBudget-8000'), b2=$('#packBudget-2000'), b10=$('#packBudget-1000');
    click('#packBudget-1000');
    const box=txt('#packBox'), drop=txt('#packDrop');
    const inc1=(box||'').match(/纳入\s*(\d+)/), drp1=(box||'').match(/剔除\s*(\d+)/);
    click('#packBudget-8000');
    const box2=txt('#packBox');
    const inc2=(box2||'').match(/纳入\s*(\d+)/);
    log('G4 预算预设 8000/2000/1000 存在，点 1000 自动出预览并截断（含超出预算原因）',
        !!b8 && !!b2 && !!b10 && !!box && inc1 && +inc1[1]===2 && drp1 && +drp1[1]>=1
        && !!drop && drop.indexOf('超出预算')>=0 && inc2 && +inc2[1]===3,
        {included1000:inc1&&inc1[1], dropped1000:drp1&&drp1[1], dropReason:(drop||'').slice(0,120), included8000:inc2&&inc2[1]});

    // ---- G5 审核通过 → 条目进入 ContextPack 预览并标「本次新批准」----
    click('#tab-business');
    click('#review-K-004');
    setVal('#reviewWho','E5');
    click('#reviewApprove');
    const k4=window.__v6.knowledge().find(k=>k.id==='K-004');
    click('#packPreview');
    const fresh=$('#packFresh-K-004'), row=$('#packRow-K-004');
    const hit=row? row.innerText.replace(/\s+/g,' '):'';
    log('G5 审核通过后进候选池，预览纳入并标「本次新批准」+ 命中原因换成本次口径',
        !!k4 && k4.state==='approved' && !!row && !!fresh && hit.indexOf('本次新批准')>=0,
        {state:k4&&k4.state, hasRow:!!row, fresh:!!fresh, hit:hit.slice(0,160)});

    // ---- G6 每次进入 #/launch 重置起算；已开工则保持定格（成功条要读用时）----
    const frozenNow=window.__v6.metrics();          // 此时已开工 → 应为定格快照
    click('#nav-draft'); click('#nav-launch');
    const kept=window.__v6.metrics();
    const keepFrozen = kept.frozen!=null && kept.clicks===frozenNow.clicks;
    click('#nav-setup'); click('#machineEmpty'); click('#machineReady');   // 经空机清掉已开工状态
    click('#nav-draft'); click('#nav-launch');
    const m=window.__v6.metrics();
    const fresh2 = (Date.now()-m.start)<1500 && m.clicks===0 && m.inputs===0 && m.frozen==null;
    log('G6 重进 #/launch 重置起算（未开工＝清零；已开工＝保持定格）', fresh2 && keepFrozen,
        {ageMs:Date.now()-m.start, clicks:m.clicks, inputs:m.inputs, frozen:m.frozen, keepFrozen});

    // ---- G7 空机接入：失败两条（错误码+修复指引）+ 成功一条 ----
    click('#nav-setup');
    click('#machineEmpty');
    click('#scanBtn');
    click('#adopt-claude');
    const t1=(toasts().slice(-1)[0]||'');
    click('#adopt-wb');
    const t2=(toasts().slice(-1)[0]||'');
    const logTxt=txt('#adoptLog');
    click('#adopt-cursor');
    const h=window.__v6.healthy();
    const logTxt2=txt('#adoptLog');
    log('G7 空机接入演失败路径：claude=CLI_AUTH_EXPIRED / wb=ADAPTER_UNSUPPORTED，各带修复指引；cursor 成功',
        t1.indexOf('CLI_AUTH_EXPIRED')>=0 && t2.indexOf('ADAPTER_UNSUPPORTED')>=0 && !!logTxt
        && logTxt.indexOf('claude login')>=0 && logTxt.indexOf('adapter')>=0 && h===1 && !!logTxt2 && logTxt2.indexOf('OK')>=0,
        {claudeToast:t1.slice(0,120), wbToast:(t2.match(/接入失败：[A-Z_]+/)||[''])[0], healthy:h, logTail:(logTxt2||'').slice(0,200)});

    // ---- G8 计时节第 5 格定性为目标标签（四读数 + 一标签）----
    click('#nav-launch');
    const goal=$('#mGoal');
    const bar=txt('#metricsBar');
    log('G8 计时条 = 四读数（必填/输入/点击/已用）+ 一个目标标签',
        !!goal && goal.textContent.indexOf('标签')>=0 && !!bar && bar.indexOf('必填')>=0 && bar.indexOf('已用')>=0,
        {goal:goal&&goal.textContent, bar:(bar||'').slice(0,90)});

    // ---- G9b 弹窗 Enter 触发主按钮 ----
    click('#nav-knowledge');
    const rv=$('[data-act=review]');  // 任一 candidate / stale 条目
    rv.click();
    window.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true}));
    const tEnter=(toasts().slice(-1)[0]||'');
    const stillOpen=!!$('#modal');
    log('G9b 弹窗 Enter 触发主按钮（未选审核人 → 被拒，弹窗不关）',
        tEnter.indexOf('审核人必选')>=0 && stillOpen, {toast:(tEnter.match(/审核人必选[^·]*/)||[''])[0], stillOpen});

    return JSON.stringify(R);
  }catch(e){
    R.push({tag:'G-EXCEPTION', ok:false, detail:String(e&&e.stack||e)});
    return JSON.stringify(R);
  }
})()
