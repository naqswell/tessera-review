// Opt-in: real provider + native Inbox UI, isolated fixtures and existing subscription login.
// Final-feedback checks exercise the native Rust adapter. Never invoke from installation or CI.
import { createRequire } from 'node:module';
import { execFileSync, spawn } from 'node:child_process';
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, symlinkSync, existsSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';
const binary = process.env.TESSERA_TEST_PLANNOTATOR;
const harness = process.argv[2];
const finalFeedback = process.env.TESSERA_TEST_FINAL_FEEDBACK === '1';
const launcher = path.resolve(new URL('../../bin/pln', import.meta.url).pathname);
const direct = process.env.TESSERA_TEST_DIRECT === '1';
const mobile = process.env.TESSERA_TEST_MOBILE === '1';
if (!binary || process.env.TESSERA_TEST_OPENAI !== '1' || !['codex','opencode'].includes(harness)) {
  throw new Error('Set TESSERA_TEST_OPENAI=1, TESSERA_TEST_PLANNOTATOR and TESSERA_TEST_PLAYWRIGHT_MODULE; pass codex or opencode');
}
const { chromium } = createRequire(import.meta.url)(process.env.TESSERA_TEST_PLAYWRIGHT_MODULE);
const parent = process.env.TESSERA_TEST_FIXTURE_PARENT || path.join(homedir(), 'tessera-evaluation');
mkdirSync(parent, { recursive: true });
const root = mkdtempSync(path.join(parent, 'tessera-manual-comments-'));
const repo = path.join(root, 'repo'), data = path.join(root, 'data'), profile = path.join(root, 'config');
for (const folder of [repo,data,profile]) mkdirSync(folder);
const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => !/^(CODEX_|PLANNOTATOR_|OPENCODE_|GIT_)/.test(key)));
Object.assign(env, { PLANNOTATOR_DATA_DIR: data, PLANNOTATOR_BROWSER: 'none', PLANNOTATOR_INBOX_CONNECT: '0',
  PLANNOTATOR_INBOX_NOTES: '0', PLANNOTATOR_UPDATE_CHECK: '0', PLANNOTATOR_SHARE: 'disabled', PLANNOTATOR_AI: 'disabled',
  XDG_CONFIG_HOME: profile, XDG_STATE_HOME: path.join(root,'state'), TESSERA_PLANNOTATOR: binary, PATH: `${homedir()}/.local/bin:/opt/homebrew/bin:${env.PATH}`,
  GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_SYSTEM: '/dev/null', NO_ANON_PING: '1' });
writeFileSync(path.join(data, 'config.json'), JSON.stringify({ inboxCodeReview: true }));
if (harness === 'codex') {
  const home = path.join(root, 'codex'); mkdirSync(home); env.CODEX_HOME = home;
  symlinkSync(path.join(homedir(), '.codex/auth.json'), path.join(home, 'auth.json'));
  writeFileSync(path.join(home, 'config.toml'), `approval_policy = "never"\nsandbox_mode = "workspace-write"\ncli_auth_credentials_store = "file"\n[features]\napps = false\nplugins = false\n[mcp_servers.plannotator-inbox]\ncommand = ${JSON.stringify(binary)}\nargs = ["inbox", "mcp"]\n[mcp_servers.plannotator-inbox.env]\nPLANNOTATOR_DATA_DIR = ${JSON.stringify(data)}\nPLANNOTATOR_INBOX_CONNECT = "0"\nPLANNOTATOR_INBOX_NOTES = "0"\n`);
} else {
  mkdirSync(path.join(profile, 'opencode'));
  writeFileSync(path.join(profile, 'opencode/opencode.json'), JSON.stringify({
    plugins: [{package:'@plannotator/opencode@0.29.25',options:{}}],
    policies: [{action:'provider.use',resource:'*',effect:'deny'},{action:'provider.use',resource:'openai',effect:'allow'}]
  }));
  env.PLANNOTATOR_OPENCODE_POSTINSTALL='0';
}
const git = (...args) => execFileSync('git', args, {cwd:repo,env,encoding:'utf8'}).trim();
git('init','-qb','develop'); git('config','user.name','Test'); git('config','user.email','test@example.invalid');
git('config','commit.gpgsign','false'); git('config','core.hooksPath','/dev/null');
writeFileSync(path.join(repo,'example.txt'),'before\n'); git('add','.'); git('commit','-qm','Fixture');
const head=git('rev-parse','HEAD'), index=readFileSync(path.join(repo,'.git/index'));
const native = (...args) => execFileSync(binary,args,{cwd:repo,env,encoding:'utf8',timeout:20000});
const pause = ms => new Promise(resolve=>setTimeout(resolve,ms));
let browser, origin, serverSession, launch, reviewProcess, reviewOrigin;
console.log(`Manual comments ${harness}: ${root}`);
async function api(route, body) {
  const response=await fetch(`${origin}/api/inbox${route}`,body===undefined?{}:{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({...body,serverSession})});
  const value=await response.json(); if(!response.ok) throw new Error(`${route}: ${response.status} ${JSON.stringify(value)}`); return value;
}
async function until(fn, label, timeout=150000) {
  const end=Date.now()+timeout;
  while(Date.now()<end){const value=await fn();if(value)return value;await pause(500);}
  throw new Error(`Timeout: ${label}`);
}
try {
  native('inbox','--open');
  origin=`http://127.0.0.1:${JSON.parse(native('inbox','status','--json')).port}`;
  serverSession=(await api('/threads')).serverSession;
  browser=await chromium.launch({headless:true});
  const page=await browser.newPage({viewport:mobile?{width:390,height:844}:{width:1440,height:1000},isMobile:mobile,hasTouch:mobile});
  await page.goto(origin);
  let model;
  if(harness==='opencode') {
    model=await until(async()=>{
      const choices=(await api('/sessions')).launch?.agents?.find(a=>a.agent===harness)?.choices;
      const models=(choices?.models||[]).filter(m=>m.startsWith('openai/'));
      return process.env.TESSERA_TEST_MODEL || (models.includes(choices?.default_model)?choices.default_model:models[0]);
    },'native authenticated OpenAI model choices',60000);
  }
  const started=await api('/messages',{to:{launch:{agent:harness,folder:repo,start_in:'inbox',...(harness==='opencode'?{model}:{})}},
    body:'Reply in this Inbox thread with exactly TESSERA_MANUAL_READY using the Inbox tool. Do not edit files now. Later, process the person\'s review comments in this same session, edit only example.txt as requested, and report TESSERA_MANUAL_FIXED in the review thread. Never commit, push, merge, or edit other task files.',
    thread_name:`Manual comments ${harness}`,idempotency_key:'manual-ready'});
  launch=(await api(`/threads/${started.thread_id}`)).thread.messages.find(m=>m.launch)?.launch?.id;
  const ready=await until(async()=>{
    const view=await api(`/threads/${started.thread_id}`);
    const failure=view.thread.messages.find(m=>m.author.kind==='agent'&&m.body.includes('turn ended with an error'));
    if(failure)throw new Error(failure.body);
    return view.thread.messages.find(m=>m.author.kind==='agent'&&m.body.trim()==='TESSERA_MANUAL_READY');
  },'native ready');
  const session=ready.author.session;
  launch=(await api(`/threads/${started.thread_id}`)).thread.messages.find(m=>m.launch)?.launch?.id;
  const projects=(await api('/projects')).projects;
  const project=projects.find(p=>p.root===repo);if(!project)throw new Error('No native project for fixture');
  writeFileSync(path.join(repo,'example.txt'),'after\n');
  let sent, targetSize, liveKey;
  const comment=finalFeedback?'Reply in this Inbox discussion with exactly TESSERA_FINAL_FEEDBACK_RECEIVED. Do not edit any files.': 'Replace after with reviewed in example.txt. Edit only this file, do not commit, and report TESSERA_MANUAL_FIXED in this review thread.';
  if (finalFeedback) {
    execFileSync(launcher,['agent',harness,session],{cwd:repo,env,encoding:'utf8'});
    const readyFile=path.join(root,'review-ready.jsonl');
    reviewProcess=spawn(launcher,['review','--git','--diff-type','unstaged','--no-git-remote-check'],{cwd:repo,env:{...env,PLANNOTATOR_READY_FILE:readyFile},stdio:['ignore','pipe','pipe']});
    let output='',errors='';reviewProcess.stdout.on('data',c=>{output+=c;});reviewProcess.stderr.on('data',c=>{errors+=c;});
    await until(()=>{if(reviewProcess.exitCode!==null)throw new Error(errors);return existsSync(readyFile)&&readFileSync(readyFile,'utf8').includes('"url"');},'ordinary final review',30000);
    reviewOrigin=JSON.parse(readFileSync(readyFile,'utf8').trim().split('\n')[0]).url;
    await page.goto(reviewOrigin);
    await page.locator('[data-review-panel-toggle]').click();
    await page.locator('[data-review-sidebar-tab="annotations"]').click();
    await page.locator('[data-add-general-comment]').first().click();
    await page.getByPlaceholder('Add a global comment...').fill(comment);
    await page.locator('[data-general-comment-add]').click();
    await page.screenshot({path:path.join(root,'before-send.png')});
    const finalButton=page.getByRole('button',{name:/^Send feedback$/i}).first();
    targetSize=await finalButton.boundingBox();
    if(mobile&&(!targetSize||targetSize.width<44||targetSize.height<44))throw new Error('Native final Send Feedback target below 44px');
    await finalButton.click();
    await until(()=>reviewProcess.exitCode!==null,'final feedback relay',30000);
    if(reviewProcess.exitCode!==0)throw new Error(errors+'\n'+output);
    const decision=JSON.parse(output);
    if(decision.tessera?.status!=='accepted'||decision.tessera?.to?.session!==session)throw new Error(output);
    if(!decision.message.includes(comment))throw new Error('Global comment lost from native output');
    sent={thread_id:decision.tessera.thread_id};
  } else if (direct) {
    const readyFile=path.join(root,'review-ready.jsonl');
    reviewProcess=spawn(binary,['review','--git','--diff-type','unstaged','--no-git-remote-check'],{cwd:repo,env:{...env,PLANNOTATOR_READY_FILE:readyFile},stdio:['ignore','pipe','pipe']});
    let logs='';for(const stream of [reviewProcess.stdout,reviewProcess.stderr])stream.on('data',chunk=>{logs+=chunk;});
    await until(()=>{if(reviewProcess.exitCode!==null)throw new Error(logs);return existsSync(readyFile)&&readFileSync(readyFile,'utf8').includes('"url"');},'direct review server',30000);
    reviewOrigin=JSON.parse(readFileSync(readyFile,'utf8').trim().split('\n')[0]).url;
    await page.goto(reviewOrigin);
    const state=await (await fetch(new URL('/api/live/state',reviewOrigin))).json();
    writeFileSync(path.join(root,'initial-live-state.json'),JSON.stringify(state,null,2));
    if(!state.inbox||!state.review?.key)throw new Error(`No native live context: ${JSON.stringify(state)}`);
    liveKey=state.review.key;
    if(mobile)await page.getByRole('button',{name:/Close review navigation|Hide File Tree/}).click();
    await page.locator('[data-line-type="change-addition"][data-column-number="1"]').first().click();
    if(mobile)await page.locator('[data-utility-button]').first().click();
    await page.getByPlaceholder(/^Leave feedback/).fill(comment);
    await page.getByRole('button',{name:'Add Comment',exact:true}).click();
    const unsent=await (await fetch(new URL('/api/live/state',reviewOrigin))).json();
    if(unsent.thread!==null||readFileSync(path.join(repo,'example.txt'),'utf8')!=='after\n')throw new Error('An untagged draft must not dispatch or edit code');
    const tab=page.locator('[data-review-sidebar-tab="threads"]');
    if(!await tab.isVisible())await page.locator('[data-review-panel-toggle]').click();
    await tab.click();
    const composer=page.locator('[data-live-tab] [data-live-composer]');
    await composer.locator('textarea').fill('@');
    const options=page.getByRole('option');
    await options.first().waitFor();
    if(await options.count()!==1)throw new Error('Fixture must offer exactly one explicitly chosen native agent');
    await options.first().click();
    const button=composer.getByRole('button',{name:'Send',exact:true});
    targetSize=await button.boundingBox();
    page.on('response',async response=>{
      if(response.request().method()==='POST'&&new URL(response.url()).pathname==='/api/live/send'&&response.ok())sent=await response.json();
    });
    await page.screenshot({path:path.join(root,'before-send.png')});
    await button.click();
    await until(()=>sent,'direct live send',20000);
    const after=await (await fetch(new URL('/api/live/state',reviewOrigin))).json();
    writeFileSync(path.join(root,'sent-live-state.json'),JSON.stringify(after,null,2));
    if(after.thread?.to?.session!==session)throw new Error(`Wrong native recipient: ${JSON.stringify(after.thread?.to)}`);
    sent.thread_id=after.thread.id;
  } else {
    await page.goto(`${origin}/#reviews&local=${encodeURIComponent(project.id)}`);
    const pane=page.locator('[data-local-page="uncommitted"]');
    const file=pane.locator('[data-guide-file-shell="example.txt"]');
    await file.waitFor({state:'visible',timeout:30000});
    const line=file.locator('[data-line-type="change-addition"][data-column-number="1"]').first();
    await line.click();
    await page.getByPlaceholder('Leave feedback...').fill(comment);
    await page.getByRole('button',{name:'Add Comment',exact:true}).click();
    const sendButton=pane.getByRole('button',{name:'Send to an agent',exact:true});
    if(mobile){const box=await sendButton.boundingBox();if(!box||box.width<44||box.height<44)throw new Error('Native mobile Send target is too small');}
    await sendButton.click();
    await page.locator('[data-review-yours]').waitFor({state:'visible'});
    const recipient=page.locator('[data-compose-to]').first();
    const selected=await recipient.getAttribute('data-compose-to');
    if(selected!==session)throw new Error(`Recipient must be explicit and exact: expected ${session}, got ${selected}`);
    const text=await page.locator('[data-review-yours]').innerText();if(!text.includes('1 comment'))throw new Error(text);
    page.on('response',async response=>{
      if(response.request().method()==='POST'&&new URL(response.url()).pathname==='/api/inbox/messages'&&response.ok())sent=await response.json();
    });
    await page.screenshot({path:path.join(root,'before-send.png')});
    await page.locator('[data-compose-send]').click();
    await until(()=>sent,'review submission',20000);
  }
  await until(async()=>{
    const view=await api(`/threads/${sent.thread_id}`);
    const fixed=view.thread.messages.find(m=>m.author.kind==='agent'&&m.author.session===session&&m.body.includes(finalFeedback?'TESSERA_FINAL_FEEDBACK_RECEIVED':'TESSERA_MANUAL_FIXED'));
    return fixed&&readFileSync(path.join(repo,'example.txt'),'utf8')===(finalFeedback?'after\n':'reviewed\n');
  },'same-session fix');
  if(direct){
    await fetch(new URL('/api/exit',reviewOrigin),{method:'POST',headers:{'Content-Type':'application/json'},body:'{}'});
    await until(()=>reviewProcess.exitCode!==null,'review exit',10000);
    const reopened=path.join(root,'reopened.jsonl');
    reviewProcess=spawn(binary,['review','--git','--diff-type','unstaged','--no-git-remote-check'],{cwd:repo,env:{...env,PLANNOTATOR_READY_FILE:reopened},stdio:'ignore'});
    await until(()=>existsSync(reopened)&&readFileSync(reopened,'utf8').includes('"url"'),'reopened review',30000);
    reviewOrigin=JSON.parse(readFileSync(reopened,'utf8').trim().split('\n')[0]).url;
    const remembered=await (await fetch(new URL('/api/live/state',reviewOrigin))).json();
    if(remembered.thread?.id!==sent.thread_id||remembered.thread?.to?.session!==session)throw new Error('Reopened review lost the exact recipient/thread');
    await page.goto(reviewOrigin);
  }
  const thread=await api(`/threads/${sent.thread_id}`);
  if(!JSON.stringify(thread).includes(comment))throw new Error('Review comment missing from native thread');
  if(git('rev-parse','HEAD')!==head||!readFileSync(path.join(repo,'.git/index')).equals(index))throw new Error('Git HEAD or index changed');
  await page.screenshot({path:path.join(root,'after-fix.png')});
  const result={passed:true,harness,finalFeedback,direct,mobileEmulated:mobile,targetSize,liveKey,scope:finalFeedback?'Ordinary native UI global comment and final Send Feedback; exact bound agent native Inbox acknowledgment; no Threads UI':direct?'Native Git-backed direct diff, Threads UI and explicit native agent selection; real same-session fix. No restart or physical-phone claim':'Native Inbox local-review UI and same-session fix',thread:sent.thread_id,session};
  writeFileSync(path.join(root,'result.json'),JSON.stringify(result,null,2));console.log(JSON.stringify(result));
} catch(error) {
  if(browser)for(const context of browser.contexts())for(const page of context.pages()){
    await page.screenshot({path:path.join(root,'failure.png')}).catch(()=>{});
    writeFileSync(path.join(root,'failure.txt'),`${error}\n${(await page.locator('body').innerText()).slice(0,10000)}`);
  }
  console.error(error);process.exitCode=1;
} finally {
  if(reviewOrigin)await fetch(new URL('/api/exit',reviewOrigin),{method:'POST',headers:{'Content-Type':'application/json'},body:'{}'}).catch(()=>{});
  if(reviewProcess&&reviewProcess.exitCode===null)reviewProcess.kill();
  if(launch)await api(`/launch/${launch}/stop`,{}).catch(()=>{});
  if(browser)await browser.close();
  native('inbox','stop');
}
