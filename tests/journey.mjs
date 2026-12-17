// End-to-end. Needs installed Chrome and Node.js 22+. All pages are local fixtures.
import assert from 'node:assert/strict';
import {spawn, spawnSync} from 'node:child_process';
import {mkdtempSync, rmSync, readFileSync, writeFileSync} from 'node:fs';
import {createServer} from 'node:http';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {createInterface} from 'node:readline';
const home=mkdtempSync(join(tmpdir(),'webpnt-browser-'));
const env={...process.env,WEBPNT_HOME:home};
const exe='target/debug/webpnt'+(process.platform==='win32'?'.exe':'');
const seen=[];
let stopOnHome=false;
const server=createServer((req,res)=>{
  seen.push([req.url,req.headers.host]);
  if(stopOnHome && req.url==='/'){
    const dir=join(home,'activity-fixture');
    const state=readFileSync(join(dir,'state'),'utf8');
    assert(state.includes('mcp:test')&&!state.includes('fixture.invalid'));
    writeFileSync(join(dir,'stop'),state.split('\n')[0]);
  }
  res.setHeader('Cache-Control','max-age=3600');
  const origin='https://fixture.invalid';
  if(req.url==='/style.css') {
    res.setHeader('Content-Type','text/css');
    return res.end('p {height:1600px}');
  }
  if(req.url==='/favicon.ico'){res.setHeader('Content-Type','image/x-icon');return res.end();}
  res.setHeader('Content-Type','text/html; charset=utf-8');
  res.end('<!doctype html><meta name="viewport" content="width=device-width"><link rel="stylesheet" href="'+origin+
    '/style.css"><a href="'+origin+(req.url==='/'?'/next/':'/')+'">Go</a><p>private fixture</p><img alt="" src="https://other.invalid/f.png">');
});
await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
const url='http://127.0.0.1:'+server.address().port+'/';
function cli(...args) {
  const r=spawnSync(exe,args,{env,encoding:'utf8'});
  assert.equal(r.status,0,r.stderr);
  return r.stdout;
}
let client;
try {
  cli('browser','install');
  cli('config','set','fixture','--url',url,'--host','fixture.invalid','--journey','/next/,/');
  cli('config','set','broken','--url',url,'--host','fixture.invalid','--journey','/missing/');
  client=spawn(exe,['mcp'],{env});
  const lines=createInterface({input:client.stdout})[Symbol.asyncIterator]();
  let seq=0;
  async function rpc(method,params){
    client.stdin.write(JSON.stringify({jsonrpc:'2.0',id:++seq,method,params})+'\n');
    const raw=(await lines.next()).value;
    for(const secret of [url,'fixture.invalid','/next/','private fixture']) assert(!raw.includes(secret));
    const reply=JSON.parse(raw);
    assert(!reply.error);
    return reply.result;
  }
  await rpc('initialize',{protocolVersion:'2025-11-25',clientInfo:{name:'test'}});
  async function run(target,device,motion){
    const r=await rpc('tools/call',{name:'run_journey',arguments:{target,device,motion,confirm:true}});
    assert.equal(r.isError,false,r.content[0].text);
    return JSON.parse(r.content[0].text);
  }
  for(const [device,motion] of [['desktop','no-preference'],['mobile','reduce']]){
    const r=await run('fixture',device,motion);
    assert.equal(r.steps.length,3);
    assert.equal(r.summary.failures,0,JSON.stringify(r));
    assert(r.summary.lcp_observed>0);
    assert(r.summary.inp_observed>0);
    for(const row of r.steps){
      assert(row.fcp_ms>0 && row.cls>=0);
      assert.equal(row.http_status,200);
      assert(row.blocked_external>0);
      assert(row.scroll_px>0);
      if(row.step>1)assert(row.click_to_fcp_ms>0);
    }
  }
  assert(seen.every(([,h])=>h==='fixture.invalid'));
  assert.equal(seen.filter(([p])=>p==='/style.css').length,2);
  stopOnHome=true;
  const before=seen.length;
  const stopped=await run('fixture','desktop','reduce');
  assert.equal(stopped.steps[1].reason,'cancelled');
  assert(!seen.slice(before).some(([path])=>path==='/next/'));
  stopOnHome=false;
  const broken=await run('broken','desktop','reduce');
  assert.equal(broken.steps[1].reason,'link');
  assert.equal(broken.summary.failures,1);
  console.log('Browser MCP journeys, isolation, cache, vitals and navigation failures passed');
} finally {
  client?.stdin.end();
  server.close();
  rmSync(home,{recursive:true,force:true});
}
