export function merge(previous, page){
 const result=previous.slice()
 for(const item of page){
 const next=(result.at(-1)?.[0]??0)+1
 if(item[0]>next)break
 if(item[0]===next)result.push(item)
 }
 return result
}
