// Embedded in the Rust binary. Only the operator can configure paths and origins.
const { chromium } = require('playwright-core');
const fs = require('node:fs');
const http = require('node:http');
const { once } = require('node:events');
const { dirname, join } = require('node:path');
const input = JSON.parse(fs.readFileSync(0, 'utf8'));
const vitals = fs.readFileSync(join(dirname(require.resolve('web-vitals')), 'web-vitals.iife.js'), 'utf8');
const pause = ms => new Promise(resolve => setTimeout(resolve, ms));
const watchdog = setTimeout(() => process.exit(124), 120000);
const round = n => Math.round(n * 10) / 10;

// Preserve Chrome's HTTP cache. Forward only to the configured loopback socket,
// substituting this temporary origin for canonical absolute links in text assets.
async function bridge(base, host) {
  const server = http.createServer((req, res) => {
    const fail = () => { if (!res.headersSent) res.writeHead(502); res.end(); };
    if (req.headers.host !== server.address().address + ':' + server.address().port ||
        req.method !== 'GET' || !req.url.startsWith('/') || req.url.startsWith('//')) {
      res.writeHead(403).end(); return;
    }
    const upstream = http.request({
      hostname: base.hostname.replace(/^\[|\]$/g, ''), port: base.port || 80, path: req.url,
      headers: { host, 'accept-encoding': 'identity', ...Object.fromEntries(['if-none-match','if-modified-since'].filter(k=>req.headers[k]).map(k=>[k,req.headers[k]])) }, timeout: 10000
    }, reply => {
      if (reply.statusCode === 304) { reply.resume(); res.writeHead(304).end(); return; }
      if (reply.statusCode !== 200) { reply.resume(); fail(); return; }
      const headers = {};
      for (const h of ['content-type','cache-control','etag','last-modified','expires','content-security-policy','x-content-type-options','referrer-policy']) {
        if (reply.headers[h]) headers[h] = reply.headers[h];
      }
      const chunks = [];
      let size = 0;
      reply.on('data', chunk => {
        size += chunk.length;
        if (size > 8388608) reply.destroy(new Error('oversize'));
        else chunks.push(chunk);
      });
      reply.on('error', fail);
      reply.on('end', () => {
        let data = Buffer.concat(chunks);
        if (/^text\/(html|css)/i.test(headers['content-type'])) {
          const local = 'http://' + req.headers.host;
          data = Buffer.from(data.toString().replaceAll('https://' + host, local).replaceAll('http://' + host, local));
        }
        res.writeHead(200, {...headers,'content-length':data.length});res.end(data);
      });
    });
    upstream.on('timeout', () => upstream.destroy());
    upstream.on('error', fail);
    upstream.end();
  });
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  return server;
}

// Runs before application code. Emit only numeric observations.
function observe() {
  const state = { long_tasks:0, blocking_ms:0 };
  for (const [name,key] of [['LCP','lcp_ms'],['INP','inp_ms'],['CLS','cls'],['FCP','fcp_ms'],['TTFB','ttfb_ms']]) {
    webVitals['on'+name](m => {
      state[key] = m.value;
      if (name === 'INP' || name === 'CLS') window.webpntMetric(performance.timeOrigin,key,m.value);
    }, { reportAllChanges:true, durationThreshold:16 });
  }
  new PerformanceObserver(list => {
    for (const e of list.getEntries()) {
      state.long_tasks++; state.blocking_ms += Math.max(0,e.duration - 50);
    }
  }).observe({type:'longtask',buffered:true});
  addEventListener('click',e => {
    if (e.isTrusted && e.target.closest?.('a[href]')) sessionStorage.setItem('__webpnt_transition',String(performance.timeOrigin+e.timeStamp));
  },true);
  window.webpntSnapshot = () => {
    const nav = performance.getEntriesByType('navigation')[0];
    const assets = performance.getEntriesByType('resource');
    return {...state,click:Number(sessionStorage.getItem('__webpnt_transition')),load_ms:nav.loadEventEnd,dom_ms:nav.domContentLoadedEventEnd,
      interactions:performance.interactionCount,resources:assets.length,
      cached:assets.filter(r => !r.transferSize && r.decodedBodySize>0).length,
      bytes:assets.reduce((n,r)=>n+r.transferSize,nav.transferSize),
      overflow_px:Math.max(0,document.documentElement.scrollWidth-innerWidth),
      scroll_px:Math.max(0,document.documentElement.scrollHeight-innerHeight)};
  };
}
const numeric = ['lcp_ms','inp_ms','cls','fcp_ms','ttfb_ms','load_ms','dom_ms','long_tasks','blocking_ms','interactions','resources','cached','bytes','overflow_px','scroll_px'];
const good = n => Number.isFinite(n) && n>=0 && n<1e12;
async function journey() {
  const base = new URL(input.url);
  const mobile = input.device === 'mobile';
  const viewport = mobile ? {width:390,height:844} : {width:1440,height:900};
  const output = {steps:[], viewport, started_at:new Date().toISOString(), forwarded:!!input.host};
  let server, browser, phase='browser', failedAssets=0, errors=0, blocked=0;
  try {
    if (input.host) {
      server = await bridge(new URL(base),input.host);
      base.host = '127.0.0.1:' + server.address().port;
    }
    const paths = [base.pathname,...input.links];
    browser = await chromium.launch({channel:'chrome',headless:true,chromiumSandbox:true,
      args:input.host ? ['--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1'] : []});
    output.chrome = browser.version();
    const context = await browser.newContext({viewport, isMobile:mobile,hasTouch:mobile,deviceScaleFactor:mobile?2:1,
      reducedMotion:input.motion,serviceWorkers:'block',acceptDownloads:false});
    const page = await context.newPage();
    page.setDefaultTimeout(10000);
    const session = await context.newCDPSession(page);
    await session.send('Network.enable');
    await session.send('Network.setBlockedURLs',{urlPatterns:[{urlPattern:base.origin+'/*',block:false}],urls:['*']});
    const updates = new Map();
    await page.exposeBinding('webpntMetric',({frame},id,key,value)=>{
      if(frame!==page.mainFrame() || !good(value) || !['inp_ms','cls'].includes(key))return;
      const entry=updates.get(id);
      if(entry)entry[key]=value;
    });
    await context.addInitScript({content:vitals+'\n;('+observe.toString()+')();'});
    page.on('pageerror',()=>errors++);
    let requests=0, code=0;
    page.on('request',r=>{
      if(++requests>200) {
        failedAssets++; void page.close().catch(()=>{});
      }
    });
    page.on('response',r=>{
      if(r.request().isNavigationRequest() && r.frame()===page.mainFrame())code=r.status();
      if(r.status()>=400)failedAssets++;
    });
    page.on('requestfailed',r=>{if(new URL(r.url()).origin!==base.origin && r.failure()?.errorText==='inspector')blocked++;else failedAssets++;});
    context.on('page',other=>{if(other!==page)void other.close().catch(()=>{});});
    for(let i=0;i<paths.length;i++) {
      if(input.activity){
        phase='cancelled';
        const marker=join(input.activity,'stop');
        if(fs.existsSync(marker)&&fs.readFileSync(marker,'utf8')===fs.readFileSync(join(input.activity,'state'),'utf8').split('\n')[0]) throw Error('cancelled');
        fs.writeFileSync(join(input.activity,'step'),String(i+1));
      }
      const expected=new URL(paths[i],base).href;
      phase='navigation';
      code=0;
      if(i===0)await page.goto(expected,{waitUntil:'load'});
      else {
        phase='link';
        const index=await page.locator('a[href]').evaluateAll((links,to)=>links.findIndex(a=>a.href===to&&!a.download&&!a.hasAttribute('download')&&(!a.target||a.target==='_self')&&a.getClientRects().length),expected);
        if(index<0)throw Error();
        const link=page.locator('a[href]').nth(index);
        await link.scrollIntoViewIfNeeded();
        phase='transition';
        await Promise.all([page.waitForURL(expected,{waitUntil:'load'}), mobile?link.tap():link.click()]);
      }
      if(page.url()!==expected || code!==200)throw Error();
      phase='paint';
      await page.waitForFunction(()=>performance.getEntriesByName('first-contentful-paint').length>0,null,{timeout:5000}).catch(()=>{});
      await page.evaluate(()=>document.fonts.ready.then(()=>true));
      // Wait through transient entrance animations before testing input.
      await pause(800);

      const origin=await page.evaluate(()=>performance.timeOrigin);
      const pending={};
      updates.set(origin,pending);
      phase='input';
      await page.keyboard.press('Tab');
      await pause(120);
      await page.keyboard.press('Shift+Tab');
      const scroll=await page.evaluate(()=>Math.max(0,document.documentElement.scrollHeight-innerHeight));
      let scrollStats={};
      if(scroll>0) {
        await page.evaluate(()=>{
          const samples=[];
          const start=performance.now();
          window.webpntScroll=samples;
          requestAnimationFrame(function frame(t){
            samples.push(t);
            if(t-start<375)requestAnimationFrame(frame);
          });
        });
        await page.mouse.wheel(0,Math.min(scroll,viewport.height));
        await pause(200);
        const moved=await page.evaluate(()=>scrollY);
        await page.mouse.wheel(0,-Math.min(scroll,viewport.height));
        await pause(220);
        const frames=await page.evaluate(()=>window.webpntScroll);
        if(frames.length>1)scrollStats={scrolled_px:Math.round(moved),frame_gap_ms:round(Math.max(...frames.slice(1).map((v,i)=>v-frames[i])))};

      }
      await pause(400);
      phase='metrics';
      const snap=await page.evaluate(()=>window.webpntSnapshot());
      if(page.url()!==expected)throw Error();
      const step={...scrollStats,step:i+1,http_status:code,failed_assets:failedAssets,blocked_external:blocked,script_errors:errors,status:'ok'};
      for(const k of numeric)if(good(snap[k]))step[k]=snap[k];
      if(i && Number.isFinite(snap.click) && snap.click>0 && good(step.fcp_ms)) {
        const t=origin+step.fcp_ms-snap.click;
        if(t>=0)step.click_to_fcp_ms=round(t);
      }
      step._pending=pending;
      output.steps.push(step);
      failedAssets=errors=blocked=0;
    }
    await page.goto('about:blank');await pause(100);
  } catch {
    output.steps.push({step:output.steps.length+1,status:'failed',reason:phase,failed_assets:failedAssets});
  } finally {
    if(browser)await browser.close();
    if(server){server.close();server.closeAllConnections();}
  }
  for(const step of output.steps){
    if(!step._pending)continue;
    for(const k of ['inp_ms','cls'])if(good(step._pending[k]))step[k]=step._pending[k];
    delete step._pending;
    for(const k of numeric)if(good(step[k]))step[k]= k==='cls'? Number(step[k].toFixed(6)):round(step[k]);
    if(step.failed_assets || step.script_errors){
      step.status='failed';step.reason=step.failed_assets?'resource':'script';
    }
  }
  output.summary={failures:output.steps.filter(s=>s.status==='failed').length,completed:output.steps.filter(s=>s.status==='ok').length,lcp_observed:output.steps.filter(s=>s.lcp_ms!==undefined).length,inp_observed:output.steps.filter(s=>s.inp_ms!==undefined).length};
  return output;
}
journey().then(result=>{clearTimeout(watchdog);console.log(JSON.stringify(result));},()=>process.exit(1));
