export function materialKey(name){
    const raw=String(name??'');
    const text=/[^\x00-\xff]/.test(raw)?raw:new TextDecoder('euc-kr').decode(Uint8Array.from(raw,c=>c.charCodeAt(0)));
    return text.replace(/\\/g,'/').replace(/^data\/texture\//i,'').toLowerCase();
}

export function materialDepthScale(role){
    switch(role){
        case 'paving': return 1;
        case 'rock':
        case 'building': return .85;
        case 'prop': return .6;
        case 'ground': return .30;
        case 'flora': return .20;
        default: return .55;
    }
}

const HEIGHT_ROOT='/data/texture/ragnarok-materials/';
async function loadCatalog(name){
    try {
        const result=await fetch(HEIGHT_ROOT+name);
        if(result.ok)return await result.json();
    }catch{}
    return {};
}

let catalogRequest;
export function materialCatalog(){
    catalogRequest??=Promise.all([loadCatalog('index.json'),loadCatalog('packed-hd.json'),loadCatalog('stock-world.json'),loadCatalog('stock-buildings.json')])
        .then(([packed,hd,stock,authored])=>({...packed,...hd,...stock,...authored}));
    return catalogRequest;
}

export function heightImage(entry){
    if(!entry || !/^[0-9a-f]{28}-(?:flora|rock|building|paving|prop|ground)\.png$/.test(entry[1]))return Promise.resolve(null);
    return new Promise(resolve=>{
        const image=new Image();
        image.onload=()=>resolve(image);
        image.onerror=()=>resolve(null);
        image.src=HEIGHT_ROOT+entry[1];
    });
}
