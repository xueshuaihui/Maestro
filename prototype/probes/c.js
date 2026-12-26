(() => {
  const R=[]; const log=(tag,ok,d)=>R.push({tag,ok:!!ok,detail:d===undefined?null:d});
  const $=s=>document.querySelector(s);
  const click=s=>{const e=$(s); if(!e) throw new Error('missing '+s); e.click();};
  const fire=(el,t)=>el.dispatchEvent(new Event(t,{bubbles:true}));
  const setVal=(s,v)=>{const e=$(s); if(!e) throw new Error('missing '+s); e.value=v; fire(e,'input'); fire(e,'change');};
  const S=()=>window.__v6.state();
  const toasts=()=>Array.from(document.querySelectorAll('#toastRoot .toast')).map(x=>x.textContent);
  try{
    click('#nav-launch'); setVal('#plainInput','对账页要支持差异导出，5 万行以内 3 秒出结果'); click('#genDraft'); click('#launchBtn');
    click('#nav-run');
    const run=S().run;
    const rn=$('#runNodes')?$('#runNodes').innerText.replace(/\s+/g,' '):'';
    log('C1 运行现场：9 节点、前 3 个已 dispatched、行内含 员工会话/宿主会话/耗时',
        run.nodes.length===9 && run.nodes[0].dispatched===true && run.nodes[3].dispatched===false
        && /S-\d+/.test(rn) && /HS-/.test(rn) && /(\d+ 分|\d+ 秒|\d+ 时)/.test(rn),
        {dispatched:run.nodes.filter(x=>x.dispatched).map(x=>x.id), sample:rn.slice(0,110)});

    // ---- 换 CLI 恢复（先做，避免被重派干扰） ----
    const i2=JSON.parse(JSON.stringify(S().run.nodes[1]));
    click('#interrupt-N2');
    const st2=S().run.nodes[1].state;
    click('#resume-N2');
    const sel=$('#resumeTool'); const opts=sel?Array.from(sel.options).map(o=>o.value):[];
    const other=opts.find(v=>v!==i2.tool)||null;
    if(sel&&other){ sel.value=other; fire(sel,'change'); }
    click('#resumeConfirm');
    const r2=S().run.nodes[1];
    log('C4 换 CLI 恢复：员工会话 ID 不变、host session 变了、attempt+1、assignment_no 不变',
        st2==='interrupted' && opts.length>=2 && !!other && r2.sessionId===i2.sessionId && r2.hostSessionId!==i2.hostSessionId
        && r2.attempt===i2.attempt+1 && r2.assignment_no===i2.assignment_no && r2.tool===other,
        {toolFrom:i2.tool, toolTo:r2.tool, empSession:[i2.sessionId,r2.sessionId], host:[i2.hostSessionId,r2.hostSessionId], attempt:[i2.attempt,r2.attempt], no:[i2.assignment_no,r2.assignment_no]});

    // ---- 重派②：已 dispatched → 先中止再建 ----
    const n0=JSON.parse(JSON.stringify(S().run.nodes[0]));
    click('#reassign-N1');
    const blocked=$('#reassignConfirm')?$('#reassignConfirm').hasAttribute('disabled'):null;
    const why=$('#modal')?$('#modal').innerText.replace(/\s+/g,' '):'';
    click('[data-act=closeModal]');
    click('#interrupt-N1');
    const st1=S().run.nodes[0].state;
    click('#reassign-N1'); click('#reassignConfirm');
    const a1=S().run.nodes[0];
    log('C2 重派②：已 dispatched 直改被拦，先中止（interrupted）再建 → assignment_no+1',
        n0.assignment_no===1 && blocked===true && why.indexOf('中止')>=0 && st1==='interrupted' && a1.assignment_no===2,
        {before:n0.assignment_no, blockedConfirm:blocked, modal:why.slice(0,80), stateAfterInterrupt:st1, after:a1.assignment_no});

    // ---- 重派①：未 dispatched → 原地 ----
    const n3=JSON.parse(JSON.stringify(S().run.nodes[3]));
    click('#reassign-N4');
    const blocked2=$('#reassignConfirm')?$('#reassignConfirm').hasAttribute('disabled'):null;
    click('#reassignConfirm');
    const a3=S().run.nodes[3];
    log('C3 重派①：未 dispatched → 原地改，assignment_no 不变、无新 assignment',
        n3.assignment_no===1 && blocked2===false && a3.assignment_no===1 && a3.reassigned===true && a3.reassignInPlace===1 && a3.attempt===n3.attempt,
        {before:n3.assignment_no, after:a3.assignment_no, inPlace:a3.reassignInPlace, attempt:[n3.attempt,a3.attempt]});

    // ---- 三条候选入口 ----
    const k0=S().knowledge.length;
    click('#depositHandoff'); const kh=S().knowledge.filter(k=>k.source==='handoff');
    click('#depositDefect');  const kd=S().knowledge.filter(k=>k.source==='defect');
    click('#depositHandoff'); const th2=toasts();
    log('C5 三入口：交接完成/缺陷关闭 各出 1 条候选、source 互异、重复沉淀被拒',
        kh.length===1 && kd.length===1 && kh[0].id!==kd[0].id && S().knowledge.length===k0+2
        && th2.filter(x=>x.indexOf('已经沉淀过了')>=0).length>=1,
        {handoff:kh.map(k=>k.id+'/'+k.source+'/'+k.srcRef), defect:kd.map(k=>k.id+'/'+k.source+'/'+k.srcRef), dup:th2[th2.length-1]});
  }catch(e){ log('EXCEPTION',false,e.message); }
  return JSON.stringify(R);
})()
