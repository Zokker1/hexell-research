import assert from 'node:assert/strict'
import {readFile,writeFile} from 'node:fs/promises'
import {stripTypeScriptTypes} from 'node:module'
const src=(await readFile('apps/desktop/src/time.ts','utf8')).replace("import {locale,t} from './lang'","const locale='fi-FI',t=(fi)=>fi")
const m=await import('data:text/javascript,'+encodeURIComponent(stripTypeScriptTypes(src)))
const e=(phase,at,restart)=>[0,{phase,observed_at:at,restart}]
assert.equal(m.timeOf([e('running',0)],50),undefined)
assert.deepEqual(m.timeOf([e('running',0),e('running',100),e('running',160)],170),{start:100,worked:70,breaks:false})
// a pause does not accumulate, work before and after does
assert.deepEqual(m.timeOf([e('running',100),e('paused',200),e('running',5000),e('completed',5100)],9999),{start:100,worked:200,breaks:true})
// the application closed overnight
assert.deepEqual(m.timeOf([e('running',100),e('running',200),e('paused',40000,true),e('running',40100)],40130),{start:100,worked:130,breaks:true})
assert.deepEqual([5,60,3599,3600,97300].map(m.span),['5 s','1 min','59 min','1 h 0 min','27 h 1 min'])
console.log('AIKA OK',m.began(1798433800))
