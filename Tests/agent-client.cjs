// Private QA workspace. The parent host verifies this process and its MCP
// child before accepting any pairing. No real user files, clients or models.
const assert = require('node:assert/strict');
const { spawn, spawnSync } = require('node:child_process');
const { createInterface } = require('node:readline');
const { join } = require('node:path');
const { writeFileSync } = require('node:fs');
const { setTimeout: wait } = require('node:timers/promises');
const [cli, out] = process.argv.slice(2);
const { version } = require('../apps/desktop/package.json');
const protocol = '2025-11-25';
const args = ['mcp','--stdio','--lang','en'];
const used = new Set();
function command(tool, flags = []) {
  const r = spawnSync(cli, [tool,'--lang','es','--json', ...flags], { encoding:'utf8', maxBuffer: 8<<20 });
  const reply=JSON.parse(r.stdout);
  assert.equal(r.status, reply.status==='rejected'?3:0);
  return reply;
}

async function connect(){
  if (process.env.SCIDRAW_QA_SDK) {
    const from=require('node:module').createRequire(join(process.env.SCIDRAW_QA_SDK,'package.json'));
    const {Client}=from('@modelcontextprotocol/sdk/client/index.js');
    const {StdioClientTransport}=from('@modelcontextprotocol/sdk/client/stdio.js');
    const client=new Client({name:'SciDraw SDK acceptance',version});
    await client.connect(new StdioClientTransport({command:cli,args,env:{
      SCIDRAW_BRIDGE_INSTANCE:process.env.SCIDRAW_BRIDGE_INSTANCE,
      HOME: process.env.HOME, TMPDIR: process.env.TMPDIR,
    }}));
    assert.equal(client.getServerVersion().version,version);
    return {list:()=>client.listTools(), call:x=>client.callTool(x), close:()=>client.close()};
  }
  const child=spawn(cli,args,{stdio:['pipe','pipe','inherit']});
  const lines=createInterface({input:child.stdout})[Symbol.asyncIterator]();
  let id=0;
  async function rpc(method,params,notify=false){
    child.stdin.write(JSON.stringify({jsonrpc:'2.0',id:notify?undefined:++id,method,params})+'\n');
    if(notify)return;
    const reply=JSON.parse((await lines.next()).value);
    assert.equal(reply.id,id);
    assert.ok(!reply.error,JSON.stringify(reply.error));
    return reply.result;
  }
  const init=await rpc('initialize',{protocolVersion:protocol,capabilities:{},clientInfo:{name:'SciDraw QA',version}});
  assert.equal(init.protocolVersion,protocol);
  assert.equal(init.serverInfo.version,version);
  assert.equal(init.instructions, JSON.parse(spawnSync(cli,['help','--lang','en','--json']).stdout).instructions);
  await rpc('notifications/initialized',{},true);
  return {list:()=>rpc('tools/list',{}),call:x=>rpc('tools/call',x),close:()=>child.stdin.end()};
}

function binding({documentId,revision,selectionVersion}){return {documentId,revision,selectionVersion};}
async function pair(context){
  for(let i=0;i<350;i++){
    const result=await context();
    if(result.status==='ok')return result;
    assert.equal(result.code,'PAIRING_REQUIRED',JSON.stringify(result));
    await wait(100);
  }
  throw Error('Timed out while pairing');
}
// A scripted continuation after the user asks for an editable version.
// The initial in-chat question and sketch require no canvas operation.
async function drawAndMoveLegend(call, context) {
  const sample = require('../resources/examples/structure.json');
  const doc = await call('create', { ...binding(context), requestId:'new-structure',
    title:'双路特征拼接 · Feature fusion', widthMm:200, heightMm:72 }, 'committed');
  const empty = await call('context');
  assert.equal(empty.documentId,doc.documentId);
  const drawing = await call('change', { ...sample, documentId:doc.documentId, scope:empty.scope,
    baseRevision:empty.revision, mode:'apply' }, 'committed');
  const before = await call('context');
  assert.equal(before.selection.filter(item=>item.points).length,5);
  const id = drawing.idMap.$legend;
  const legend = before.selection.find(item=>item.id===id);
  assert.equal(legend.type,'core.text');
  assert.deepEqual(legend.frameMm,{x:10,y:57,w:36,h:7});
  const band = before.selection.find(item=>item.id===drawing.idMap.$band);
  assert.equal(band.params.count,25);
  assert.equal(band.params.highlight,12);
  const preview = await call('preview',binding(before));
  assert.equal(preview.mimeType,'image/png');
  const plan = {apiVersion:1, requestId:'legend-only', documentId:before.documentId,
    baseRevision:before.revision, mode:'apply',
    scope:{...before.scope,nodeIds:[id],edgeIds:[],edgePolicy:'created-only',allowCreate:false},
    ops:[{op:'node.move',id,atMm:[156,4]}]};
  const moved = await call('change', plan, 'committed');
  assert.equal(moved.undoable,true);
  assert.deepEqual(moved.diff.updated,[id]);
  for(const field of ['created','deleted','rerouted'])assert.deepEqual(moved.diff[field],[]);
  assert.deepEqual(await call('result',{requestId:plan.requestId},'committed'),moved);
  const after = await call('context');
  const expected = before.selection.map(item=>item.id===id
    ? {...item, frameMm:{...item.frameMm,x:156,y:4}} : item);
  assert.deepEqual(after.selection,expected);
  await call('preview',binding(after));
  await call('undo',{transactionId:moved.transactionId,documentId:doc.documentId,
    baseRevision:after.revision,selectionVersion:after.selectionVersion},'committed');
  const restored = await call('context');
  assert.deepEqual(restored.selection,before.selection);
  assert.equal((await call('check')).checks.errors.length,0);
  await call('save',{...binding(restored),directoryHandle:restored.permissions.directoryHandle,
    requestId:'save-structure',fileName:'Structure.scidraw'},'committed');
  console.error('Verified editable branches, legend-only movement, unchanged routes, undo and save');
}
async function main(){
  const cliContext=await pair(async()=>command('context'));
  assert.equal(cliContext.permissions.preview,true);
  assert.equal(cliContext.permissions.save,false);
  const docFlags=['--document',cliContext.documentId,'--revision',String(cliContext.revision),'--selection-version',String(cliContext.selectionVersion)];
  const cliPreview=command('preview',[...docFlags,'--format','svg']);
  assert.equal(cliPreview.mimeType,'image/svg+xml');
  assert.equal(cliPreview.objects.length,1);
  const denied=command('save',[...docFlags,'--request-id','denied-save']);
  assert.equal(denied.code,'SCOPE_DENIED');
  assert.doesNotMatch(denied.message,/\p{Script=Han}/u);

  const mcp=await connect();
  try {
    const tools=(await mcp.list()).tools;
    assert.equal(tools.length,13);
    for(const item of tools)assert.doesNotMatch(item.description,/\p{Script=Han}/u);
    async function call(name,fields={},status='ok'){
      used.add(name);
      const r=await mcp.call({name:'scidraw_'+name,arguments:fields});
      const body=r.structuredContent;
      assert.deepEqual(JSON.parse(r.content[0].text),body);
      assert.equal(r.isError,body.status==='rejected');
      if(status)assert.equal(body.status,status,JSON.stringify(body).slice(0,340));
      if(body.mimeType==='image/png'){
        assert.equal(r.content[1].type,'image');
        assert.equal(r.content[1].mimeType,'image/png');
        const image=Buffer.from(r.content[1].data,'base64');
        assert.equal(image.readUInt32BE(16),body.widthPx);
        assert.ok(body.widthPx<=960);
        const file=fields.proposalId?'agent-preview.png':'structure-'+fields.revision+'.png';
        writeFileSync(join(out,file),image);
      }
      return body;
    }
    let ctx=await pair(()=>call('context',{},null));
    for (const k of ['create','save','export','preview'])assert.equal(ctx.permissions[k],true);
    assert.ok((await call('catalog',{query:'Diamond'})).items.some(item=>item.type==='core.lib-diamond'&&item.label==='Diamond'));
    await drawAndMoveLegend(call,ctx);
    ctx=await call('context');
    const created={...binding(ctx),requestId:'make',title:'Trial {0} · 試料',widthMm:156,heightMm:96};
    const doc=await call('create',created,'committed');
    assert.deepEqual(await call('create',created,'committed'),doc);
    ctx=await call('context');
    assert.equal(ctx.documentId,doc.documentId);
    assert.equal(ctx.scope.allowCreate,true);
    const plan={apiVersion:1,requestId:'dry',baseRevision:0,documentId:doc.documentId,mode:'preview',scope:ctx.scope,
      ops:[{op:'node.create',type:'core.strip',bind:'$band',atMm:[25,40],params:{count:25,highlight:9}}]};
    await call('change',plan,'pending');
    const preview=await call('preview',{...binding(ctx),proposalId:'dry'});
    assert.equal(preview.objects.length,1);
    await call('cancel',{requestId:'dry',documentId:doc.documentId},'cancelled');
    const commit=await call('change',{...plan,mode:'apply',requestId:'put'},'committed');
    const after=await call('context');
    assert.equal((await call('read')).objects[0].params.highlight,9);
    assert.equal((await call('changes',{since:0})).changes.length,1);
    assert.deepEqual(await call('result',{requestId:'put'} ,'committed'),commit);
    await call('undo',{transactionId:commit.transactionId,documentId:doc.documentId,baseRevision:after.revision,selectionVersion:after.selectionVersion},'committed');
    ctx=await call('context');
    assert.equal(ctx.selection.length,0);
    await call('change',{...plan,baseRevision:ctx.revision,scope:ctx.scope,mode:'apply',requestId:'put-again'},'committed');
    assert.equal((await call('check')).checks.errors.length,0);
    ctx=await call('context');
    const directoryHandle=ctx.permissions.directoryHandle;
    const save={...binding(ctx),directoryHandle,requestId:'save-1',fileName:'Trial.scidraw'};
    const persisted=await call('save',save,'committed');
    assert.deepEqual(await call('save',save,'committed'),persisted);
    assert.equal((await call('context')).permissions.saveTarget,'bound');
    const invalid=await call('export',{...binding(ctx),directoryHandle,format:'pdf',requestId:'bad-path',fileName:'../bad.pdf'},'rejected');
    assert.equal(invalid.code,'INVALID_INPUT');
    assert.doesNotMatch(invalid.message,/\p{Script=Han}/u);
    for(const format of ['pdf','svg','png']){
      const data={...binding(ctx),directoryHandle,format,requestId:'write-'+format,fileName:'Trial.'+format};
      const file=await call('export',data,'committed');
      assert.ok(file.bytes>128);
      assert.equal(file.widthMm,156);
      assert.deepEqual(await call('export',data,'committed'),file);
      assert.equal((await call('export',{...data,requestId:'again-'+format},'rejected')).code,'EXPORT_EXISTS');
    }
    assert.equal(used.size,13);
    console.error('Verified all 13 tools via '+(process.env.SCIDRAW_QA_SDK?'MCP SDK':'stdio')+' and scoped CLI access');
  } finally { await mcp.close(); }
}
main().catch(err=>{console.error(err);process.exit(1);});
