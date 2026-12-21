const fs=require('fs'),path=require('path');const {chromium}=require('playwright');
const root=process.argv[2], out=process.argv[3];
const t=JSON.parse(fs.readFileSync(root+'/project/tokens.json'));
let css=':root{';
for(const c of t.color.tokens){let v=c.value.stage; if(v.startsWith('{'))v=`var(--${v.slice(1,-1)})`; css+=`--${c.name}:${v};`}
for(const fam of ['spacing','radius','size','shadow'])for(const x of t[fam].tokens)css+=`--${x.name}:${x.value};`;
for(const[k,v]of Object.entries(t.type.families))css+=`--font-${k}:${v};`;
css+='}';
const bundle=fs.readFileSync(root+'/project/components/bundle.css','utf8');
(async()=>{const b=await chromium.launch();
for(const comp of fs.readdirSync(root+'/project/components')){
 const f=`${root}/project/components/${comp}/preview.html`; if(!fs.existsSync(f))continue;
 let h=fs.readFileSync(f,'utf8'); const w=/width=(\d+)/.exec(h.split('\n')[0]);
 h=h.replace('<head>',`<head><style>${bundle}</style><style>${css}</style>`).replace('<html>','<html data-theme="stage">');
 const p=await b.newPage({viewport:{width:w?+w[1]+40:960,height:400},deviceScaleFactor:1});
 await p.setContent(h,{waitUntil:'networkidle'}).catch(()=>{});
 await p.screenshot({path:`${out}/${comp}.png`,fullPage:true}); await p.close();}
await b.close();})();
