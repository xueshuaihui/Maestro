(() => {
  const R=[]; const log=(tag,ok,d)=>R.push({tag,ok:!!ok,detail:d===undefined?null:d});
  const $=s=>document.querySelector(s);
  const click=s=>{const e=$(s); if(!e) throw new Error('missing '+s); e.click();};
  const fire=(el,t)=>el.dispatchEvent(new Event(t,{bubbles:true}));
  const setVal=(s,v)=>{const e=$(s); if(!e) throw new Error('missing '+s); e.value=v; fire(e,'input'); fire(e,'change');};
  const S=()=>window.__v6.state();
  const toasts=()=>Array.from(document.querySelectorAll('#toastRoot .toast')).map(x=>x.textContent);
  try{
    // 先跑一次开工，让候选预估/带入有现场
    click('#nav-launch'); setVal('#plainInput','对账页要支持差异导出，5 万行以内 3 秒出结果'); click('#genDraft'); click('#launchBtn');

    // ---- D1 第三条候选入口：peer 会话关闭 ----
    click('#nav-sessions');
    const p21=S().sessions.find(s=>s.id==='P-021');
    click('#open-P-021');
    setVal('#closeOutcome','导出改为流式分块写出，上限提到 8 万行');
    click('#closePeer');
    click('#depositBtn');
    const cand=S().knowledge.filter(k=>k.source==='peer');
    log('D1 第三条入口：peer 会话关闭 → 候选落 source=peer（P-021 那条）',
        p21.state==='closed' && cand.length>=1 && cand.some(k=>k.srcRef.indexOf('P-021')>=0) && cand[0].state==='candidate',
        {peerClosed:p21.state, candidates:cand.map(k=>k.id+'/'+k.source+'/'+k.srcRef)});

    // ---- D2 已沉淀会话重复沉淀被拒 + 封存追加被拒 ----
    const dep=S().sessions.find(s=>s.id==='P-014');
    const before=S().knowledge.length;
    click('#open-P-014'); click('#depositBtn'); 
    const t2=toasts(); click('[data-act=closeModal]');
    log('D2 已沉淀的会话再沉淀被拒（K-002 不重复）', S().knowledge.length===before && t2.some(x=>x.indexOf('已经沉淀过')>=0), {toast:t2[t2.length-1]});
    click('#open-S-101');
    const turnBefore=S().sessions.find(s=>s.id==='S-101').turns;
    const addBtn=$('#turnAdd');
    const addDis=addBtn?addBtn.hasAttribute('disabled'):null;
    const depDis=$('#depositBtn')?$('#depositBtn').hasAttribute('disabled'):null;
    if(addBtn) addBtn.click();
    const turnAfter=S().sessions.find(s=>s.id==='S-101').turns;
    const sealTxt=$('#modal')?$('#modal').innerText.replace(/\s+/g,' '):'';
    click('[data-act=closeModal]');
    log('D3 已封存会话（S-101）追加轮次被拒（按钮禁用+轮次不变）、host 会话不能沉淀',
        turnBefore===turnAfter && addDis===true && depDis===true && /封存|只读/.test(sealTxt),
        {turns:[turnBefore,turnAfter], addDisabled:addDis, depositDisabled:depDis});

    // ---- D4 审核必须选审核人；Agent 自批被拒 ----
    click('#nav-knowledge');
    click('#tab-business');
    click('#review-K-004');
    const noWho=$('#reviewWho')?$('#reviewWho').value:null;
    const selWho=$('#reviewWho');
    const opts=selWho?Array.from(selWho.options).map(o=>o.value):[];
    click('#reviewApprove');
    const t4=toasts();
    const k4=S().knowledge.find(k=>k.id==='K-004');
    click('[data-act=closeModal]');
    const selfK=S().knowledge.find(k=>k.lib==='business'&&k.state==='candidate');
    click('#self-'+selfK.id);
    const t5=toasts();
    log('D4 未选审核人审核被拒（K-004 仍 candidate）+ Agent 自批被拒',
        noWho==='' && k4.state==='candidate' && t4.some(x=>x.indexOf('审核人')>=0) && t5.some(x=>x.indexOf('不能自批')>=0),
        {whoOptions:opts.length, approveDisabled:noWho, k4:k4.state, toast1:t4[t4.length-1], toast2:t5[t5.length-1]});
    // 选人后通过
    click('#review-K-004');
    const sel2=$('#reviewWho'); if(sel2){ sel2.value='E5'; fire(sel2,'change'); }
    click('#reviewApprove');
    log('D5 选定岗位 owner 后可通过并发布（K-004 → approved，记录审核人）',
        S().knowledge.find(k=>k.id==='K-004').state==='approved', {by:S().knowledge.find(k=>k.id==='K-004').by});
  }catch(e){ log('EXCEPTION',false,e.message); }
  return JSON.stringify(R);
})()
