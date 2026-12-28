import {locale,t} from './lang'

type Step=[number,{phase:string,observed_at:number,restart?:boolean}]
/** In these states the study has background work in progress. */
export const working=(phase:string)=>['running','reviewing','finalizing'].includes(phase)
export type Time={start:number,worked:number,breaks:boolean}|undefined
/**
 * The working time of the study in seconds from the clock times of the events. Breaks are not included. `restart` is
 * the break recorded by reopening the application: the interval before it is time when the application was closed, and it is not counted.
 */
export function timeOf(rows:Step[],now:number):Time{
 const seen=rows.map(([,r])=>r).filter(r=>r.observed_at>0),last=seen.at(-1)
 if(!last)return undefined
 let worked=working(last.phase)?Math.max(0,now-last.observed_at):0
 for(let i=1;i<seen.length;i++){
  const a=seen[i-1],b=seen[i]
  if(working(a.phase)&&!b.restart)worked+=Math.max(0,b.observed_at-a.observed_at)
 }
 const start=seen[0].observed_at,end=working(last.phase)?Math.max(now,last.observed_at):last.observed_at
 return {start,worked:Math.floor(worked),breaks:end-start-worked>60}
}
export function span(s:number){
 const h=Math.floor(s/3600),m=Math.floor(s/60)%60
 return h?h+' h '+m+' min':m?m+' min':s+' s'
}
export const began=(s:number)=>new Date(s*1000).toLocaleString(locale,{day:'numeric',month:'numeric',hour:'numeric',minute:'2-digit'})
export const pauses=()=>t('tauot eivät mukana','breaks not included')
