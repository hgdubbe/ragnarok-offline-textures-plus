import { readRsw,OBJECT } from './rsw.js';
import { readRsm,compileModel,instanceMatrix } from './rsm.js';

const material=/(brick|stone|rock|plank|roof|tile|wall|wood|mortar|castle|벽돌|벽|돌|바위|기와|지붕|판자)/i;
const structure=/(집|가옥|건물|성벽|성당|성_|성문|지붕|다리|헛간|건축|house|building|wall|bridge|roof|castle|tower|arch|barn|cottage|hut)/i;
const exclude=/(glass|window|leaf|water|fence|cloth|flag|banner|유리|천막|깃발|나무잎)/i;
const korean=new TextDecoder('euc-kr');
const nameOf=s=>korean.decode(Uint8Array.from(String(s||''),c=>c.charCodeAt(0)&255));
const url=(root,name)=>'/'+root+'/'+String(name).replace(/\\/g,'/').split('/').map(part=>Array.from(part,ch=>{
    const code=ch.charCodeAt(0)&255;
    return /[a-zA-Z.0-9_-]/.test(ch)&&code<128?ch:'%'+code.toString(16).padStart(2,'0').toUpperCase();
}).join('')).join('/');

const VERTEX=`#version 300 es
precision highp float;
in vec3 aPosition;
in vec3 aNormal;
in vec2 aUv;
in float aEdge;
uniform mat4 uView;
uniform mat4 uProjection;
uniform sampler2D uImage;
uniform float uRelief;
out vec2 vUv;
out vec3 vSurface;
out vec3 vNormal;
out float vEdge;
void main(){
    vUv=aUv;vNormal=aNormal;vEdge=aEdge;
    vec4 paint=textureLod(uImage,aUv,0.0);
    float height=smoothstep(.20,.76,dot(paint.rgb,vec3(.2126,.7152,.0722)))*paint.a;
    vSurface=aPosition+aNormal*(.010+uRelief*height*aEdge);
    gl_Position=uProjection*uView*vec4(vSurface,1.0);
}`;

const FRAGMENT=`#version 300 es
precision highp float;
in vec2 vUv;
in vec3 vSurface;
in vec3 vNormal;
in float vEdge;
uniform sampler2D uImage;
uniform vec3 uSun;
uniform vec3 uLight;
uniform float uStrength;
uniform bool uFog;
uniform vec2 uFogRange;
uniform vec3 uFogColor;
out vec4 fragColor;
void main(){
    vec4 paint=texture(uImage,vUv);
    if(paint.a<.98||vEdge<.008)discard;
    vec3 base=normalize(vNormal);
    vec3 n=normalize(cross(dFdx(vSurface),dFdy(vSurface)));
    if(dot(n,base)<0.) n=-n;
    float shade=max(dot(n,uSun),0.0);
    float original=max(dot(base,uSun),0.0);
    float bump=clamp((shade-original)*.62,-.27,.28);
    vec3 color=paint.rgb*(uLight+bump);
    if(uFog)color=mix(color,uFogColor,smoothstep(uFogRange.x,uFogRange.y,gl_FragCoord.z/gl_FragCoord.w));
    fragColor=vec4(color,uStrength*smoothstep(.0,.44,vEdge));
}`;

async function fetchBytes(path) {
    const r=await fetch(path);
    if(!r.ok)throw Error('Asset unavailable');
    return new Uint8Array(await r.arrayBuffer());
}

export async function placements(map) {
    const id=String(map.name||'').replace(/\.(gat|rsw)$/i,'');
    if(!/^[a-zA-Z0-9_@-]+$/.test(id))return [];
    try {
        const r=readRsw(await fetchBytes('/data/'+encodeURIComponent(id)+'.rsw'));
        return r.objects.filter(o=>o.type===OBJECT.MODEL&&structure.test(nameOf(o.file))).map(o=>({
            object:o,x:o.position[0]/5+map.width,z:o.position[2]/5+map.height
        }));
    } catch {return [];}
}

export function geometry(compiled,matrix) {
    const result=[];
    const transform=offset=>[
        matrix[0]*offset[0]+matrix[4]*offset[1]+matrix[8]*offset[2]+matrix[12],
        matrix[1]*offset[0]+matrix[5]*offset[1]+matrix[9]*offset[2]+matrix[13],
        matrix[2]*offset[0]+matrix[6]*offset[1]+matrix[10]*offset[2]+matrix[14],
    ];
    for(let i=0;i+26<compiled.length && result.length<180000;i+=27){
        const a=transform(compiled.subarray(i,i+3)),b=transform(compiled.subarray(i+9,i+12)),c=transform(compiled.subarray(i+18,i+21));
        const v=b.map((n,k)=>n-a[k]),w=c.map((n,k)=>n-a[k]);
        const n=[v[1]*w[2]-v[2]*w[1],v[2]*w[0]-v[0]*w[2],v[0]*w[1]-v[1]*w[0]];
        const area=Math.hypot(...n);
        if(area<0.40||compiled[i+8]<.99) continue;
        for(let j=0;j<3;j++)n[j]/=area;
        const uv=[0,9,18].map(j=>[compiled[i+j+6],compiled[i+j+7]]);
        const divisions=Math.min(8,Math.max(3,Math.ceil(Math.sqrt(area)*2.2)));
        const vertex=(x,y)=>{
            const f=x/divisions,g=y/divisions,h=1-f-g;
            return [a[0]*h+b[0]*f+c[0]*g,a[1]*h+b[1]*f+c[1]*g,a[2]*h+b[2]*f+c[2]*g,...n,
                uv[0][0]*h+uv[1][0]*f+uv[2][0]*g,uv[0][1]*h+uv[1][1]*f+uv[2][1]*g,Math.min(1,8*Math.min(f,g,h))];
        };
        for(let y=0;y<divisions;y++)for(let x=0;x<divisions-y;x++){
            const p=vertex(x,y),q=vertex(x+1,y),r=vertex(x,y+1);
            result.push(...p,...q,...r);
            if(x+y<divisions-1)result.push(...q,...vertex(x+1,y+1),...r);
        }
    }
    return result;
}

export function buildingLayer(strength) {
    let map,models=[],chunks=[],request=0,lastSector='',pending=null,glProgram,vao;
    const modelCache=new Map(), images=new Map(), gpuTextures=new Map();
    const loadModel=name=>{
        if(!modelCache.has(name))modelCache.set(name,fetchBytes(url('data/model',name)).then(data=>{
            const model=readRsm(data);
            if(model.nodes.some(n=>n.rotKeyframes.length>1||n.posKeyframes.length>1||n.scaleKeyFrames.length>1))return null;
            return {model,compiled:compileModel(model)};
        }).catch(()=>null));
        return modelCache.get(name);
    };
    const loadImage=name=>{
        if(!images.has(name)){
            const waiting=new Promise(resolve=>{
                const img=new Image();
                img.onload=()=>resolve(img);img.onerror=()=>resolve(null);img.src=url('data/texture',name);
            });
            images.set(name,waiting);
        }
        return images.get(name);
    };
    async function assemble(current,list,token){
        const batches=new Map();
        const resolved=await Promise.all(list.map(async({object})=>{
            const entry=await loadModel(object.file);
            if(!entry)return null;
            return {entry,matrix:instanceMatrix(entry.model,object,current.width,current.height)};
        }));
        if(token!==request)return;
        for(const pair of resolved){
            if(!pair)continue;
            const {entry,matrix}=pair;
            for(const mesh of entry.compiled.meshes){
                const texture=entry.model.textures[mesh.texture];
                if(!texture||!material.test(nameOf(texture))||exclude.test(nameOf(texture)))continue;
                let target=batches.get(texture);
                if(!target){target=[];batches.set(texture,target);}
                if(target.length>=360000)continue;
                for(const num of geometry(mesh.data,matrix))target.push(num);
            }
        }
        const ready=await Promise.all([...batches].map(async([name,vertices])=>({name,vertices,img:await loadImage(name)})));
        if(token===request)pending=ready.filter(c=>c.img&&c.vertices.length);
    }
    function clearBuffers(gl){for(const c of chunks)gl.deleteBuffer(c.buffer);chunks=[];}
    return {
        init(current){
            map=current;lastSector='';pending=null;
            const token=++request;
            placements(current).then(found=>{if(token===request)models=found;});
        },
        render(ctx){
            if(!map||!models.length||!ctx.player||!ctx.gl.createVertexArray)return;
            const {gl,modelView,projection,fog,light}=ctx;
            const [px,pz]=ctx.player;
            const sector=Math.floor(px/12)+':'+Math.floor(pz/12);
            if(sector!==lastSector){
                lastSector=sector;
                const near=models.map(m=>[Math.hypot(m.x-px,m.z-pz),m]).filter(([distance])=>distance<30)
                    .sort((a,b)=>a[0]-b[0]).slice(0,12).map(([,m])=>m);
                void assemble(map,near,++request);
            }
            if(!chunks.length&&!pending?.length)return;
            glProgram??=ctx.createProgram(VERTEX,FRAGMENT);
            if(!glProgram)return;
            vao??=gl.createVertexArray();
            const oldVao=gl.getParameter(gl.VERTEX_ARRAY_BINDING),oldBuffer=gl.getParameter(gl.ARRAY_BUFFER_BINDING);
            const oldProgram=gl.getParameter(gl.CURRENT_PROGRAM),oldUnit=gl.getParameter(gl.ACTIVE_TEXTURE);
            const cull=gl.isEnabled(gl.CULL_FACE),blend=gl.isEnabled(gl.BLEND),depth=gl.isEnabled(gl.DEPTH_TEST);
            const blendModes=[gl.BLEND_SRC_RGB,gl.BLEND_DST_RGB,gl.BLEND_SRC_ALPHA,gl.BLEND_DST_ALPHA].map(k=>gl.getParameter(k));
            const depthMask=gl.getParameter(gl.DEPTH_WRITEMASK);
            gl.activeTexture(gl.TEXTURE0);
            const oldTexture=gl.getParameter(gl.TEXTURE_BINDING_2D);
            if(pending){
                clearBuffers(gl);
                for(const {name,vertices,img} of pending){
                    if(!gpuTextures.has(name)){
                        const texture=gl.createTexture();
                        gpuTextures.set(name,texture);
                        const flip=gl.getParameter(gl.UNPACK_FLIP_Y_WEBGL);
                        gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,false);
                        gl.bindTexture(gl.TEXTURE_2D,texture);
                        gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,img);
                        gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR_MIPMAP_LINEAR);
                        gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
                        gl.generateMipmap(gl.TEXTURE_2D);
                        gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,flip);
                    }
                    const buffer=gl.createBuffer();
                    gl.bindBuffer(gl.ARRAY_BUFFER,buffer);
                    gl.bufferData(gl.ARRAY_BUFFER,new Float32Array(vertices),gl.STATIC_DRAW);
                    chunks.push({buffer,size:vertices.length/9,texture:gpuTextures.get(name)});
                }
                pending=null;
            }
            gl.bindVertexArray(vao);
            gl.useProgram(glProgram);
            gl.enable(gl.BLEND);gl.blendFunc(gl.SRC_ALPHA,gl.ONE_MINUS_SRC_ALPHA);
            gl.enable(gl.DEPTH_TEST);gl.depthMask(true);
            gl.enable(gl.CULL_FACE);
            const u=glProgram.uniform;
            gl.uniformMatrix4fv(u.uView,false,modelView);
            gl.uniformMatrix4fv(u.uProjection,false,projection);
            gl.uniform1i(u.uImage,0);
            gl.uniform1f(u.uRelief,.28*strength);
            gl.uniform1f(u.uStrength,.31+.44*strength);
            gl.uniform3fv(u.uSun,light?.direction||[0,-1,0]);
            gl.uniform3fv(u.uLight,[0,1,2].map(i=>Math.min(1.05,(light?.ambient?.[i]??.35)+.61*(light?.diffuse?.[i]??.8))));
            gl.uniform1i(u.uFog,Boolean(fog?.use&&fog.exist));
            gl.uniform2f(u.uFogRange,fog?.near??0,fog?.far??1);
            gl.uniform3fv(u.uFogColor,fog?.color||[1,1,1]);
            for(const c of chunks){
                gl.bindTexture(gl.TEXTURE_2D,c.texture);gl.bindBuffer(gl.ARRAY_BUFFER,c.buffer);
                for(const [name,n,offset] of [['aPosition',3,0],['aNormal',3,12],['aUv',2,24],['aEdge',1,32]]){
                    const a=glProgram.attribute[name];gl.enableVertexAttribArray(a);gl.vertexAttribPointer(a,n,gl.FLOAT,false,36,offset);
                }
                gl.drawArrays(gl.TRIANGLES,0,c.size);
            }
            gl.bindTexture(gl.TEXTURE_2D,oldTexture);gl.activeTexture(oldUnit);
            if(!cull)gl.disable(gl.CULL_FACE);
            if(!blend)gl.disable(gl.BLEND);
            if(!depth)gl.disable(gl.DEPTH_TEST);
            gl.blendFuncSeparate(...blendModes);gl.depthMask(depthMask);
            gl.bindVertexArray(oldVao);gl.bindBuffer(gl.ARRAY_BUFFER,oldBuffer);gl.useProgram(oldProgram);
        },
        free(gl){
            request++;map=null;models=[];pending=null;lastSector='';
            clearBuffers(gl);
            if(glProgram)gl.deleteProgram(glProgram);
            if(vao)gl.deleteVertexArray(vao);
            for(const texture of gpuTextures.values())gl.deleteTexture(texture);
            gpuTextures.clear();images.clear();modelCache.clear();glProgram=vao=null;
        }
    };
}
