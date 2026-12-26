(() => {
  const R=[]; const log=(tag,ok,d)=>R.push({tag,ok:!!ok,detail:d===undefined?null:d});
  const $=s=>document.querySelector(s);
  const click=s=>{const e=$(s); if(!e) throw new Error('missing '+s); e.click();};
  const fire=(el,t)=>el.dispatchEvent(new Event(t,{bubbles:true}));
  const setVal=(s,v)=>{const e=$(s); if(!e) throw new Error('missing '+s); e.value=v; fire(e,'input'); fire(e,'change');};
  const S=()=>window.__v6.state();
  const toasts=()=>Array.from(document.querySelectorAll('#toastRoot .toast')).map(x=>x.textContent);
  try{
    // ---- A1 计时器：开工页可见 + 随操作递增 + 提交定格 ----
    click('#nav-launch');
    const m0=window.__v6.metrics();
    const bar0=$('#metricsBar')?$('#metricsBar').innerText.replace(/\s+/g,' '):null;
    setVal('#plainInput','对账页要支持差异导出，5 万行以内 3 秒出结果');
    const m1=window.__v6.metrics();
    click('#genDraft');
    const m2=window.__v6.metrics();
    log('A1 计时器可见且随操作递增（必填0/输入/点击/已用）',
        !!bar0 && bar0.indexOf('必填')>=0 && bar0.indexOf('点击')>=0 && m1.inputs===1 && m2.clicks>=1 && m2.inputs===1,
        {bar:bar0, inputs:m1.inputs, clicks:m2.clicks});
    const d=S().draft;
    const cm=window.__v6.checksMap();
    log('A2 草案：四检键名 + 9 节点 8Agent/1人工 7 人',
        JSON.stringify(Object.keys(cm).sort())==='["crew","env","goal","route"]' && Object.values(cm).every(Boolean)
        && d.nodes.length===9 && d.nodes.filter(n=>n.type==='agent').length===8 && new Set(Object.values(d.mapping)).size===7,
        {checks:cm, nodes:d.nodes.length, emps:new Set(Object.values(d.mapping)).size});

    // ---- A3 四种红各构造一次 ----
    const reds={};
    click('[data-act=red][data-id=goal]');
    reds.goal={ok:window.__v6.checksMap().goal, why:window.__v6.checkReason().goal, dis:$('#launchBtn').hasAttribute('disabled')};
    click('[data-act=red][data-id=reset]');
    click('[data-act=red][data-id=acc]');
    reds.acc={ok:window.__v6.checksMap().goal, why:window.__v6.checkReason().goal, dis:$('#launchBtn').hasAttribute('disabled')};
    click('[data-act=red][data-id=reset]');
    click('[data-act=red][data-id=crew]');
    reds.crew={ok:window.__v6.checksMap().crew, why:window.__v6.checkReason().crew, dis:$('#launchBtn').hasAttribute('disabled'), noMatch:!!$('#emp-N4')&&$('#emp-N4').className.indexOf('badge')>=0, gap:S().teamGap};
    click('[data-act=red][data-id=reset]');
    click('[data-act=red][data-id=crewAll]');
    reds.crewAll={ok:window.__v6.checksMap().crew, why:window.__v6.checkReason().crew, dis:$('#launchBtn').hasAttribute('disabled'), gap:S().teamGap};
    click('[data-act=red][data-id=reset]');
    click('[data-act=red][data-id=env]');
    reds.env={ok:window.__v6.checksMap().env, why:window.__v6.checkReason().env, dis:$('#launchBtn').hasAttribute('disabled'), banner:!!$('#envFail')};
    const singleOnly=/^缺 前端实现与自测$/.test(reds.crew.why||'');
    log('A3 四检四种红都能构造（goal×2 / crew 单岗位无人 / env）+ 压力态 7 节点缺岗',
        reds.goal.ok===false && reds.goal.dis && reds.acc.ok===false && reds.acc.dis
        && reds.crew.ok===false && reds.crew.dis && singleOnly && reds.crewAll.ok===false
        && (reds.crewAll.why||'').split('、').length>=6 && reds.env.ok===false && reds.env.dis, reds);
    click('[data-act=red][data-id=reset]');
    log('A4 复原后四检全绿、按钮可点', window.__v6.ready()===true && !$('#launchBtn').hasAttribute('disabled'));

    // ---- A5 改一处 + 节点详情六项事实 ----
    setVal('#reviseInput','再加一条验收：导出要带时间戳'); click('#reviseApply');
    const rv=S().draft.revises;
    log('A5 改一处真命中原句并留痕', rv.length===1 && rv[0].raw==='再加一条验收：导出要带时间戳', {raw:rv[0]&&rv[0].raw, effect:rv[0]&&rv[0].effect});
    click('#detail-N4');
    const f=window.__v6.facts('N4');
    const dtxt=$('#modal')?$('#modal').innerText.replace(/\s+/g,' '):'';
    const six=[f.emp,f.cli,f.empSession,f.hostSession,f.turns,f.elapsed,(f.artifacts||[]).length,(f.events||[]).length];
    // 耗时改为派生（docs/08 §6.4）：开工前未起算 → 「—」+ 说明；开工后必须能读出数
    const elOk = (f.started_at==null && f.elapsed==='—' && dtxt.indexOf('未起算')>=0)
              || (f.started_at!=null && /\d/.test(f.elapsed));
    log('A6 节点详情含员工/CLI/会话/轮次/耗时/产物/事件',
        !!f && !!f.emp && !!f.cli && /^S-/.test(f.empSession) && /^HS-/.test(f.hostSession) && f.turns>0 && elOk
        && (f.artifacts||[]).length>0 && (f.events||[]).length>=3 && dtxt.indexOf('耗时')>=0,
        {emp:f.emp, cli:f.cli, empSession:f.empSession, hostSession:f.hostSession, turns:f.turns, elapsed:f.elapsed, arts:f.artifacts, ev:f.events.length});
    click('[data-act=closeModal]');

    // ---- A7 开工 + 10s 边界 ----
    click('#launchBtn');
    const L=S().launched, fm=S().metrics.frozen;
    const strip=$('#launchStrip')?$('#launchStrip').innerText.replace(/\s+/g,' '):null;
    log('A7 提交定格：用时写进成功条', !!L && !!fm && fm.elapsed>0 && strip.indexOf('用时')>0 && strip.indexOf('≤ 90 s')>0,
        {frozen:fm, strip:(strip||'').slice(0,120)});
    click('[data-act=ff][data-id="9.9"]');
    const before99=$('#undoCount')?$('#undoCount').textContent:null;
    click('#undoBtn');
    const t99=toasts();
    log('A8 快进 9.9s → 撤回成功（Run cancelled，草案保留）',
        S().launched.undone===true && S().run.state==='cancelled' && !!S().draft && t99.some(x=>x.indexOf('撤回成功')>=0),
        {before:before99, toast:t99[t99.length-1], run:S().run.state});
    click('#launchBtn');
    click('[data-act=ff][data-id="10.1"]');
    click('#undoBtn');
    const t101=toasts();
    log('A9 快进 10.1s → 撤回失败（提示只能取消 Run，状态未变）',
        S().launched.undone===false && S().run.state!=='cancelled' && t101.some(x=>x.indexOf('撤回失败')>=0),
        {toast:t101[t101.length-1], run:S().run.state, undone:S().launched.undone});
    click('#undoBtn');
    const t3=toasts();
    log('A10 已过窗口时重复撤回仍失败（幂等），草案验收未受影响',
        S().launched.undone===false && t3.filter(x=>x.indexOf('撤回失败')>=0).length>=2 && S().draft.acc.length>=2,
        {fails:t3.filter(x=>x.indexOf('撤回失败')>=0).length, acc:S().draft.acc.length});
  }catch(e){ log('EXCEPTION',false,e.message); }
  return JSON.stringify(R);
})()
