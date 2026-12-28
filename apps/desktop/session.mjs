import {chromium} from 'playwright-core'
import {spawn} from 'node:child_process'
import {once} from 'node:events'
import {readFile, mkdir} from 'node:fs/promises'
import path from 'node:path'
import {setTimeout as wait} from 'node:timers/promises'
const home=process.env.HEXEL_TEST_HOME
if(!home)throw Error('test profile required')
const log=[]
async function session(index,work){
 const dir=path.join(home,'wv'+index)
 await mkdir(dir)
 const child=spawn(path.resolve('target/debug/hexel-research.exe'),[],{env:{...process.env, WEBVIEW2_USER_DATA_FOLDER:dir, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port=0 --disable-background-networking'},stdio:'ignore'})
 const closed=once(child,'exit')
 let browser
 try{
 let port
 for(let i=0;i<180&&!port;i++){
 await wait(200)
 for(const segment of ['EBWebView','']){
 try {port=parseInt(await readFile(path.join(dir,segment,'DevToolsActivePort'),'utf8'));break}catch{}
 }
 }
 if(!port)throw Error('WebView2 port not ready')
 browser=await chromium.connectOverCDP('http://127.0.0.1:'+port,{timeout:10000})
 const ctx=browser.contexts()[0]
 const page=ctx.pages()[0]??await ctx.waitForEvent('page',{timeout:8000})
 await page.bringToFront()
 page.setDefaultTimeout(15000)
 const see=async text=>{await page.getByText(text,{exact:false}).first().waitFor();log.push(text)}
 const press=async name=>{const b=page.getByRole('button',{name,exact:typeof name==='string'});await b.focus();await b.evaluate(el=>{if(document.activeElement!==el)throw Error('Focus lost')});await b.press('Enter');log.push(String(name))}
 // The tests are run in Finnish regardless of the language of the computer. English has a test of its own.
 // The first load of the window is allowed to finish first, otherwise the setting hits a page that is on its way out.
 await page.locator('.sidebar-foot').waitFor()
 await page.evaluate(()=>localStorage.setItem('hexel.lang','fi'));await page.reload()
 await see('Versio 0.1.0')
 // WebView2 drops keys before the first paint even though the DOM is already ready.
 await page.waitForFunction(()=>performance.getEntriesByName('first-contentful-paint').length>0)
 await page.evaluate(()=>new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(done))))
 try{await work({page,see,press})}catch(e){console.error(await page.locator("body").innerText());throw e}
 }finally{
 if(browser)await browser.close()
 if(child.exitCode===null)child.kill()
 await closed
 await wait(1800)
 }
}
export {home,session,log}
