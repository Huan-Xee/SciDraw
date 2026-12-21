// Debug-only window. The host separately verifies the test process identity.
(async()=>{
  const q=selector=>document.querySelector(selector);
  const wait=ms=>new Promise(resolve=>setTimeout(resolve,ms));
  const signal=stage=>window.post('__qa',{stage});
  const state=()=>window.snapshot;
  const check=(value,detail)=>{if(!value)throw Error(detail);};
  async function until(test,what){
    for(let n=0;n<1050;n++){
      if(test())return;
      await wait(35);
    }
    throw Error(what+' '+q('#problem')?.textContent);
  }
  async function capture(name){
    window.__scidrawCaptured=null;
    await wait(220);
    signal(name);
    await until(()=>window.__scidrawCaptured!==null,name);
    check(window.__scidrawCaptured,name);
  }
  async function pair(kind){
    await until(()=>state().pending.some(client=>client.startsWith(kind+'-')),kind+' pairing');
    const client=state().pending.find(client=>client.startsWith(kind+'-'));
    if(!q('#dialog[open]'))window.scidrawCanvas.command('agent');
    const selector='[data-action="allow"][data-client="'+client+'"]';
    await until(()=>q(selector),'pairing UI');
    const card=q(selector).closest('.card');
    const mode=card.querySelector('select');
    const choose=value=>{mode.value=value;mode.dispatchEvent(new Event('change',{bubbles:true}));};
    const option=key=>card.querySelector('[data-capability="'+key+'"]');
    check(card.querySelector('.agent-write').hidden && !card.querySelector('input:checked'),'extra grants enabled');
    choose('apply');
    option('save').click();
    choose('read');
    check(!option('save').checked && card.querySelector('.agent-write').hidden,'downgrade retained save');
    option('preview').click();
    if(kind==='MCP'){
      choose('apply');
      for(const key of ['create','save','export'])option(key).click();
      q(selector).scrollIntoView({block:'nearest'});
      await capture('capture-permissions');
      check(card.isConnected && mode.value==='apply' && option('save').checked,'polling replaced pairing form');
    }
    q(selector).click();
    await until(()=>state().access.some(a=>a.client===client && a.permissions?.preview),'local grant');
    q('#dialog[open]')?.close();
  }
  await until(()=>state()?.doc && q('#canvas .edge'),'initial demo');
  signal('view-normal');
  const current=()=>JSON.stringify([state().doc,state().selected,state().selectionVersion,
    state().undo,state().redo,state().events,state().proposals,state().pending,state().access,state().enabled]);
  const before=current();
  window.scidrawCanvas.command('agent');
  q('.drawing-guide details:last-child').open=true;
  await capture('capture-guide');
  for(const example of ['purpose','sketch']){
    q('#problem').textContent='';
    q('[data-example="'+example+'"]').click();
    await until(()=>q('#problem').textContent.includes('已复制绘图指引'),'copy guide');
    check(current()===before && !state().enabled,'guide changed the workspace');
  }
  q('#dialog').close();
  window.post('install',{demo:true});
  await until(()=>state().catalog.some(x=>x.type==='org.example.geology@1.0.0/sample-strip'),'neutral strip');
  window.post('bridge',{enabled:true});
  await until(()=>state().enabled,'bridge start');
  signal('agent-client');
  await pair('CLI');
  await pair('MCP');
  await until(()=>window.__agentDone,'agent client finish');
  await until(()=>state().doc.revision===3 && state().filename==='Trial.scidraw' && !state().dirty,'save state');
  check(state().doc.title==='Trial {0} · 試料','project title');
  check(state().doc.nodes.length===1 && state().access.length===1,'grant transfer');
  check(state().access[0].ids.length===1,'undo left a nonexistent object in the grant display');
  check(q('footer [data-action=agent]').textContent.includes('可写文件'),'missing file access indicator');
  window.scidrawCanvas.command('agent');
  await until(()=>q('.agent-granted'),'active rights');
  await capture('capture-granted');
  q('[data-action="deny"]').click();
  await until(()=>state().access.length===0,'revoke');
  window.post('bridge',{enabled:false});
  await until(()=>!state().enabled,'disconnect');
  signal('agent-ok');
})().catch(error=>window.post('__qa',{stage:'failed',error:String(error)+' '+error.stack}));
