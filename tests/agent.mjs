import assert from "node:assert/strict";
import {spawn,spawnSync} from "node:child_process";
import {mkdtempSync,readFileSync,rmSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";
import {createServer} from "node:http";
import {createInterface} from "node:readline";
const home=mkdtempSync(join(tmpdir(),"webpnt-"));
const env={...process.env,WEBPNT_HOME:home};
const exe="target/debug/webpnt"+(process.platform==="win32"?".exe":"");
function cli(...args){
 const r=spawnSync(exe,args,{env,encoding:"utf8"});
 assert.equal(r.status,0,r.stderr); return r.stdout;
}
let count=0;
const server=createServer((req,res)=>{
 count++;
 if(req.url==="/move"){res.writeHead(302,{Location:"/private"});}
 if(req.url==="/bad"){res.writeHead(500);}
 res.end("secret payload");
});
await new Promise(r=>server.listen(0,"127.0.0.1",r));
const url="http://127.0.0.1:"+server.address().port;
const proc=spawn(exe,["mcp"],{env});
const lines=createInterface({input:proc.stdout})[Symbol.asyncIterator]();
let id=0;
async function rpc(method,params={}){
 proc.stdin.write(JSON.stringify({id:++id,jsonrpc:"2.0",method,params})+"\n");
 const {value}=await lines.next();
 assert(!value.includes("secret payload")&&!value.includes(url));
 const r=JSON.parse(value);assert.equal(r.id,id);return r;
}
const call=async(name,a)=>(await rpc("tools/call",{name,arguments:a})).result;
const get=async(name,a)=>{const r=await call(name,a);assert.equal(r.isError,false,r.content[0].text);return JSON.parse(r.content[0].text)};
try{
 for(const version of ["2024-11-05","2025-03-26","2025-06-18","2025-11-25"]){
 const init=await rpc("initialize",{protocolVersion:version,clientInfo:{name:"test"}});
 assert.equal(init.result.protocolVersion,version);
 }
 assert.equal((await rpc("server/discover")).result.resultType,"complete");
 const tools=(await rpc("tools/list")).result;
 assert.deepEqual(tools,JSON.parse(cli("tools","--json")));
 assert(JSON.stringify(tools).length<5000);
 for(const t of tools.tools){
 const cmd=t.name.split("_").reverse();
 const help=cli(...cmd,"--help");
 assert(readFileSync("docs/operations.md","utf8").includes(t.name));
 assert.equal(t.annotations.openWorldHint,t.name.startsWith("run_"));
 assert.equal(t.inputSchema.additionalProperties,false);
 for(const key in t.inputSchema.properties)assert(help.includes(key==="confirm"?"--yes":key.replaceAll("_","-")));
 }
 assert.equal((await get("status",{})).count,0);
 for(const [name,path] of [["fixture","/"],["redirect","/move"],["broken","/bad"]]) cli("config","set",name,"--url",url+path);
 for(const [n,args] of [["status",[]],["check",[]],["plan_benchmark",["fixture"]]]){
 const a=await get(n,args.length?{target:args[0]}:{});
 assert.deepEqual(a,JSON.parse(cli("--json",...n.split("_").reverse(),...args)));
 }
 assert.equal((await rpc("tools/call",{name:"unknown"})).error.code,-32602);
 const base={target:"fixture",samples:3,confirm:true,ip_family:"ipv4"};
 for(const change of [{samples:31},{samples:0},{samples:"5"},{target:url},{confirm:false},{url},{mode:"wrong"},{ip_family:"wrong"}]){
 assert((await call("run_benchmark",{...base,...change})).isError);
 }
 assert((await call("plan_journey",{target:"fixture"})).isError);
 cli("config","set","fixture","--journey","/next/,/");
 const plan=await get("plan_journey",{target:"fixture",device:"mobile"});
 assert.equal(plan.pages,3);
 assert.deepEqual(plan,JSON.parse(cli("journey","plan","fixture","--device","mobile","--json")));
 for(const arg of [{},{confirm:false},{device:"tablet"},{motion:"off"},{url},{links:["/"]}]){
  assert((await call("run_journey",{target:"fixture",...arg})).isError);
 }
 assert.equal(count,0);
 const warm=await get("run_benchmark",{...base,mode:"reuse"});
 assert.equal(warm.summary.reused,3);assert.equal(warm.summary.failures,0);
 const cold=await get("run_benchmark",base);
 assert.equal(cold.summary.reused,0);assert.equal(cold.summary.successes,3);
 for(const target of ["redirect","broken"])assert.equal((await get("run_benchmark",{...base,target,samples:1})).summary.failures,1);
 assert.equal(count,9);
 const log=readFileSync(join(home,"audit.jsonl"),"utf8");assert(log.includes("mcp:test")&&!log.includes(url));
 console.log("CLI, MCP, local HTTP, audit and privacy checks passed");
}finally{proc.stdin.end();server.close();rmSync(home,{recursive:true,force:true})}
