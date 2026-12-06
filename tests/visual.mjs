// Browser-only UI checks with a mocked Tauri bridge; does not replace native tray acceptance.
import {spawn} from 'node:child_process';
import {mkdir,writeFile,mkdtemp} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
const output=new URL('../qa/',import.meta.url);await mkdir(output,{recursive:true});
const profile=await mkdtemp(join(tmpdir(),'prismml-browser-'));
const browser=spawn('C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',['--headless=new','--disable-gpu','--no-first-run','--no-default-browser-check','--remote-debugging-port=9228',`--user-data-dir=${profile}`,'about:blank'],{windowsHide:true,stdio:'ignore'});
let ws;
try{
 let list;for(let i=0;i<100;i++){try{list=await(await fetch('http://127.0.0.1:9228/json')).json();break}catch{await new Promise(r=>setTimeout(r,100))}}
 if(!list)throw Error('Edge did not start');
 ws=new WebSocket(list.find(t=>t.type==='page').webSocketDebuggerUrl);await new Promise((r,j)=>{ws.onopen=r;ws.onerror=j});
 let serial=0;const pending=new Map();ws.onmessage=e=>{const m=JSON.parse(e.data);if(m.id){const p=pending.get(m.id);pending.delete(m.id);if(m.error)p.reject(m.error);else p.resolve(m.result)}};
 const send=(method,params={})=>new Promise((resolve,reject)=>{const id=++serial;pending.set(id,{resolve,reject});ws.send(JSON.stringify({id,method,params}))});
 const evaluate=async expression=>{const r=await send('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true});if(r.exceptionDetails)throw Error(JSON.stringify(r.exceptionDetails));return r.result.value};
 await send('Page.enable');await send('Emulation.setDeviceMetricsOverride',{width:380,height:440,deviceScaleFactor:1,mobile:false});
 await send('Page.addScriptToEvaluateOnNewDocument',{source:`window.mockStatus='stopped';window.mockCalls=[];window.mockSavedPort=8080;const files=['D:/models/Ternary-Bonsai-2.5-27B-PTQ1_0-mtp.gguf','D:/models/mmproj-BF16.gguf'];window.__TAURI_INTERNALS__={metadata:{currentWindow:{label:'main'},currentWebview:{label:'main'}},invoke:async(command,args)=>{window.mockCalls.push(command);if(command==='snapshot')return {status:window.mockStatus,error:window.mockStatus==='failed'?'语言模型文件不存在，请检查模型目录配置':null,pid:window.mockStatus==='running'?123:null,api_base:'http://127.0.0.1:'+(['running','loading'].includes(window.mockStatus)?8080:window.mockSavedPort),model_name:'Ternary-Bonsai-2.5-27B-PTQ1_0-mtp.gguf',pending_restart:window.mockStatus==='running'&&window.mockSavedPort!==8080,gpu:[{name:'NVIDIA GeForce RTX 4070 Ti SUPER',used:2504,total:16376}]};if(command==='read_settings')return {directory:'D:/models',model:files[0],mmproj:files[1],port:window.mockSavedPort,files,auto_port:window.mockAuto??true,parameters:window.mockSavedParameters};if(command==='scan_models')return files;if(command==='choose_model_directory')return 'D:/models';if(command==='save_settings'){window.mockSavedPort=args.port;if(!window.mockDiscardParameters){window.mockSavedParameters=args.parameters;window.mockAuto=args.autoPort;}}if(command==='start_service')window.mockStatus='loading';if(command==='stop_service')window.mockStatus='stopped';if(command==='restart_service')window.mockStatus='loading';}};`});
 await send('Page.navigate',{url:'http://127.0.0.1:1421'});for(let i=0;i<100;i++){if(await evaluate(`!!document.querySelector('footer')`))break;await new Promise(r=>setTimeout(r,100))}
 const report=[];
 for(const status of ['stopped','loading','running','stopping','failed']){
  await evaluate(`window.mockStatus=${JSON.stringify(status)}`);await new Promise(r=>setTimeout(r,2150));
  const layout=await evaluate(`({status:document.querySelector('h1').textContent,scrollHeight:document.documentElement.scrollHeight,footerBottom:document.querySelector('footer').getBoundingClientRect().bottom,buttons:[...document.querySelectorAll('.actions button')].map(b=>({text:b.textContent,disabled:b.disabled}))})`);report.push({state:status,...layout});
  if(layout.scrollHeight>440 || layout.footerBottom>440)throw Error(`Panel overflow in ${status}`);
  if(layout.buttons[0].disabled!==(status==='stopping'))throw Error(`Incorrect action availability in ${status}`);
  const shot=await send('Page.captureScreenshot',{format:'png'});await writeFile(new URL(`${status}.png`,output),Buffer.from(shot.data,'base64'));
 }
 await evaluate(`document.querySelector('[aria-label="切换夜间模式"]').click()`);await new Promise(r=>setTimeout(r,100));
 if(await evaluate(`document.documentElement.dataset.theme`)!=='dark')throw Error('Theme switch failed');
 await writeFile(new URL('dark.png',output),Buffer.from((await send('Page.captureScreenshot',{format:'png'})).data,'base64'));
 await evaluate(`window.mockStatus='running'`);await new Promise(r=>setTimeout(r,2150));
 await evaluate(`document.querySelector('.quick-actions button').click()`);await new Promise(r=>setTimeout(r,100));
 await evaluate(`document.querySelectorAll('.quick-actions button')[1].click()`);await new Promise(r=>setTimeout(r,100));
 if(!await evaluate(`window.mockCalls.includes('copy_api')&&window.mockCalls.includes('open_webui')`))throw Error('Shortcut wiring failed');
 await evaluate(`document.querySelector('[aria-label="模型与端口设置"]').click()`);await new Promise(r=>setTimeout(r,150));
 if(await evaluate(`document.querySelector('.save-settings').getBoundingClientRect().bottom`)>440)throw Error('Settings overflow');
 await writeFile(new URL('settings-dark.png',output),Buffer.from((await send('Page.captureScreenshot',{format:'png'})).data,'base64'));
 await evaluate(`document.querySelector('[aria-label="切换浅色主题"]').click()`);await new Promise(r=>setTimeout(r,100));
 await writeFile(new URL('settings.png',output),Buffer.from((await send('Page.captureScreenshot',{format:'png'})).data,'base64'));
 await evaluate(`document.querySelectorAll('.settings-tabs button')[1].click()`);await new Promise(r=>setTimeout(r,100));
 if(await evaluate(`document.querySelector('.save-settings').getBoundingClientRect().bottom`)>440)throw Error('Compute settings overflow');
 await evaluate(`{const input=document.querySelector('#context');Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(input,'65536');input.dispatchEvent(new Event('input',{bubbles:true}));}`);await new Promise(r=>setTimeout(r,80));
 await writeFile(new URL('parameters.png',output),Buffer.from((await send('Page.captureScreenshot',{format:'png'})).data,'base64'));
 await evaluate(`document.querySelectorAll('.settings-tabs button')[2].click()`);await new Promise(r=>setTimeout(r,80));
 await writeFile(new URL('sampling.png',output),Buffer.from((await send('Page.captureScreenshot',{format:'png'})).data,'base64'));
 await evaluate(`document.querySelectorAll('.settings-tabs button')[0].click()`);await new Promise(r=>setTimeout(r,80));
 const changePort=async port=>{await evaluate(`{const input=document.querySelector('#port');Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(input,'${port}');input.dispatchEvent(new Event('input',{bubbles:true}));}`);await new Promise(r=>setTimeout(r,60));};
 await changePort(0);await evaluate(`document.querySelector('.save-settings').click()`);await new Promise(r=>setTimeout(r,100));
 if(!await evaluate(`document.querySelector('.form-error').textContent.includes('65535')`))throw Error('Port validation failed');
 await changePort(9090);await evaluate(`document.querySelector('.save-settings').click()`);await new Promise(r=>setTimeout(r,150));
 if(!await evaluate(`window.mockSavedPort===9090&&!document.querySelector('.settings-panel')&&document.querySelector('.endpoint').textContent.includes('8080')`))throw Error('Save/running endpoint handling failed');
 await writeFile(new URL('visual-results.json',output),JSON.stringify(report,null,2));console.log(JSON.stringify(report,null,2));
 await evaluate(`document.querySelector('[aria-label="模型与端口设置"]').click()`);await new Promise(r=>setTimeout(r,100));
 await evaluate(`document.querySelectorAll('.settings-tabs button')[1].click()`);await new Promise(r=>setTimeout(r,80));
 if(await evaluate(`document.querySelector('#context').value`)!=='65536')throw Error('Saved context lost on reopen');
 await evaluate(`window.mockDiscardParameters=true;{const input=document.querySelector('#context');Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(input,'98304');input.dispatchEvent(new Event('input',{bubbles:true}));}`);await new Promise(r=>setTimeout(r,80));
 await evaluate(`document.querySelector('.save-settings').click()`);await new Promise(r=>setTimeout(r,150));
 if(!await evaluate(`document.querySelector('.form-error')?.textContent.includes('未正确保存')`))throw Error('False success was not detected');
 await Promise.race([send('Browser.close'),new Promise(r=>setTimeout(r,200))]);
}finally{ws?.close();browser.kill();}
