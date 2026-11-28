import { parallaxRoles } from './parallax-control.js';
import { createSurfaceCapture, bindSurfaceCapture } from './surface-capture.js';
import { materialKey, materialCatalog, heightImage, materialDepthScale } from './height-library.js';
import { decodeTga } from './tga.js';
import { readRsw,OBJECT } from './rsw.js';
import { readRsm,compileModel,instanceMatrix } from './rsm.js';
import { MATERIAL_DETAIL, materialEye, materialLight } from './lighting.js';

const material=/(brick|stone|rock|plank|roof|tile|wall|wood|mortar|castle|벽돌|벽|돌|바위|기와|지붕|판자)/i;
const structure=/(집|가옥|건물|성벽|성당|성_|성문|지붕|다리|헛간|건축|house|building|wall|bridge|roof|castle|tower|arch|barn|cottage|hut|warehouse|창고|민가|상점|여관)/i;
const hardProp=/(바위|암석|돌덩|석상|돌상|상자|나무통|wooden.?box|crate|barrel|statue|boulder|rock)/i;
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
in vec2 aUv;
uniform mat4 uView, uProjection;
out vec2 vUv;
out vec3 vPosition;
void main(){
    vUv=aUv;
    vPosition=aPosition;
    gl_Position=uProjection*uView*vec4(aPosition,1.0);
    gl_Position.z-=gl_Position.w*.000015;
}`;

const FRAGMENT=`#version 300 es
precision highp float;
in vec2 vUv;
in vec3 vPosition;
uniform sampler2D uImage,uHeightMap;
uniform bool uHasHeight,uHardSurface;
uniform float uRelief;
uniform vec3 uLightDir, uEye;
uniform float uDepth;
uniform bool uFog;
uniform vec2 uFogRange;
out vec4 fragColor;
#define MODEL_MATERIAL
${MATERIAL_DETAIL}
bool opaqueModelPixel(vec4 pixel){
    return pixel.a>=.98 && !(pixel.r>.95 && pixel.g<.05 && pixel.b>.95);
}
void main(){
    if(!opaqueModelPixel(texture(uImage,vUv)))discard;
    float fogFade=uFog?1.0-smoothstep(uFogRange.x,uFogRange.y,gl_FragCoord.z/gl_FragCoord.w):1.0;
    vec4 bounds=vec4(-1e4,-1e4,1e4,1e4);
    vec2 shifted=materialParallax(uImage,vUv,bounds,vPosition,uEye,uDepth);
    float change=materialDetail(uImage,vUv,shifted,bounds,vPosition,uLightDir)*uRelief*fogFade;
    if(!opaqueModelPixel(texture(uImage,shifted)))discard;
    fragColor=reliefComposite(uImage,vUv,mix(vUv,shifted,fogFade),bounds,change);
}`;

async function fetchBytes(path) {
    const r=await fetch(path);
    if(!r.ok)throw Error('Asset unavailable');
    return new Uint8Array(await r.arrayBuffer());
}

export async function placements(map,hasCatalog=false) {
    const id=String(map.name||'').replace(/\.(gat|rsw)$/i,'');
    if(!/^[a-zA-Z0-9_@-]+$/.test(id))return [];
    try {
        const r=readRsw(await fetchBytes('/data/'+encodeURIComponent(id)+'.rsw'));
        return r.objects.filter(o=>o.type===OBJECT.MODEL&&(hasCatalog||structure.test(nameOf(o.file))||hardProp.test(nameOf(o.file)))).map(o=>({
            object:o,kind:structure.test(nameOf(o.file))?'building':'prop',x:o.position[0]/5+map.width,z:o.position[2]/5+map.height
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
        if(compiled[i+8]<.99) continue;
        for(const offset of [i,i+9,i+18]){
            result.push(...transform(compiled.subarray(offset,offset+3)),compiled[offset+6],compiled[offset+7]);
        }
    }
    return result;
}

export function buildingLayer(buildingStrength,propStrength,depths) {
    let map,models=[],chunks=[],request=0,lastSector='',pending=null,glProgram,vao;
    const modelCache=new Map(), images=new Map(), gpuTextures=new Map(), gpuHeights=new Map();
    let materials={};
    const capture=createSurfaceCapture();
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
            const path=url('data/texture',name);
            const waiting=/\.tga$/i.test(name)?fetchBytes(path).then(bytes=>{
                const {data,width,height}=decodeTga(bytes);
                return new ImageData(data,width,height);
            }).catch(()=>null):new Promise(resolve=>{
                const img=new Image();
                img.onload=()=>resolve(img);img.onerror=()=>resolve(null);img.src=path;
            });
            images.set(name,waiting);
        }
        return images.get(name);
    };
    async function assemble(current,list,token){
        const batches=new Map();
        const resolved=await Promise.all(list.map(async({object,kind})=>{
            const strength=kind==='building'?buildingStrength:propStrength;
            if(!strength&&!Object.keys(materials).length)return null;
            const entry=await loadModel(object.file);
            if(!entry)return null;
            return {entry,strength,kind,modelName:nameOf(object.file),matrix:instanceMatrix(entry.model,object,current.width,current.height)};
        }));
        if(token!==request)return;
        for(const pair of resolved){
            if(!pair)continue;
            const {entry,matrix,strength,kind,modelName}=pair;
            for(const mesh of entry.compiled.meshes){
                const texture=entry.model.textures[mesh.texture];
                if(!texture)continue;
                const entryMaterial=materials[materialKey(texture)];
                if(entryMaterial?.[0]==='flat')continue;
                const label=nameOf(texture);
                if(!entryMaterial&&(!strength||exclude.test(label)||(kind!=='building'&&!material.test(label))))continue;
                const role=entryMaterial?.[0];
                const level=role==='flora'?Math.min(propStrength,.30)
                    :role==='building'?buildingStrength:entryMaterial?propStrength:strength;
                if(!level)continue;
                const kindForDepth=parallaxRoles.includes(role)?role:kind==='building'?kind
                    :/(rock|boulder|바위|암석|돌덩)/i.test(label+' '+modelName)?'rock':'prop';
                const materialIndex=parallaxRoles.indexOf(kindForDepth);
                const key=texture+'\u0001'+level+'\u0001'+materialIndex;
                let record=batches.get(key);
                if(!record){record={name:texture,vertices:[],strength:level,entryMaterial,materialIndex};batches.set(key,record);}
                const target=record.vertices;
                if(target.length>=360000)continue;
                for(const num of geometry(mesh.data,matrix))target.push(num);
            }
        }
        const ready=await Promise.all([...batches.values()].map(async record=>({...record,img:await loadImage(record.name),height:await heightImage(record.entryMaterial)})));
        if(token===request)pending=ready.filter(c=>c.img&&c.vertices.length);
    }
    function clearBuffers(gl){for(const c of chunks)gl.deleteBuffer(c.buffer);chunks=[];}
    return {
        init(current){
            map=current;lastSector='';pending=null;
            const token=++request;
            materialCatalog().then(async index=>{
                if(token!==request)return;
                materials=index;
                const found=await placements(current,Object.keys(index).length>0);
                if(token===request){models=found;lastSector='';}
            });
        },
        render(ctx,skyDirection){
            if(!map||!models.length||!ctx.player||!ctx.gl.createVertexArray)return;
            const {gl,modelView,projection,fog}=ctx;
            const [px,pz]=ctx.player;
            const sector=Math.floor(px/12)+':'+Math.floor(pz/12);
            if(sector!==lastSector){
                lastSector=sector;
                const near=models.map(m=>[Math.hypot(m.x-px,m.z-pz),m]).filter(([distance])=>distance<30)
                    .sort((a,b)=>a[0]-b[0]).slice(0,36).map(([,m])=>m);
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
            gl.activeTexture(gl.TEXTURE1);
            const oldHeight=gl.getParameter(gl.TEXTURE_BINDING_2D);
            gl.activeTexture(gl.TEXTURE0);
            if(pending){
                clearBuffers(gl);
                for(const {name,vertices,img,strength,height,entryMaterial,materialIndex} of pending){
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
                    if(height&&!gpuHeights.has(name)){
                        const texture=gl.createTexture();
                        gl.activeTexture(gl.TEXTURE1);
                        gl.bindTexture(gl.TEXTURE_2D,texture);
                        const flip=gl.getParameter(gl.UNPACK_FLIP_Y_WEBGL);
                        gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,false);
                        gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,height);
                        gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);
                        gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
                        gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL,flip);
                        gl.activeTexture(gl.TEXTURE0);
                        gpuHeights.set(name,texture);
                    }
                    const buffer=gl.createBuffer();
                    gl.bindBuffer(gl.ARRAY_BUFFER,buffer);
                    gl.bufferData(gl.ARRAY_BUFFER,new Float32Array(vertices),gl.STATIC_DRAW);
                    const role=entryMaterial?.[0];
                    const hardSurface=Boolean(height)&&['building','rock','paving'].includes(role);
                    chunks.push({buffer,size:vertices.length/5,strength,hardSurface,materialIndex,
                        depthScale:materialDepthScale(role)*(hardSurface?2:1)*(entryMaterial?.[2]??1),
                        texture:gpuTextures.get(name),height:gpuHeights.get(name)});
                }
                pending=null;
            }
            const scene=chunks.some(c=>depths[c.materialIndex]>0&&c.depthScale>0)?capture.take(gl):null;
            gl.bindVertexArray(vao);
            gl.useProgram(glProgram);
            if(scene)gl.disable(gl.BLEND);else gl.enable(gl.BLEND);
            gl.blendFuncSeparate(gl.DST_COLOR,gl.ONE_MINUS_SRC_ALPHA,gl.ZERO,gl.ONE);
            gl.enable(gl.DEPTH_TEST);gl.depthMask(false);
            gl.enable(gl.CULL_FACE);
            const u=glProgram.uniform;
            gl.uniformMatrix4fv(u.uView,false,modelView);
            gl.uniformMatrix4fv(u.uProjection,false,projection);
            gl.uniform1i(u.uImage,0);
            gl.uniform1i(u.uHeightMap,1);
            gl.uniform3fv(u.uLightDir,materialLight(skyDirection,ctx.light?.direction));
            gl.uniform3fv(u.uEye,materialEye(modelView));
            gl.uniform1i(u.uFog,Boolean(fog?.use&&fog.exist));
            gl.uniform2f(u.uFogRange,fog?.near??0,fog?.far??1);
            const restoreScene=bindSurfaceCapture(gl,glProgram,u,scene,chunks[0]?.texture??null);
            for(const c of chunks){
                gl.uniform1f(u.uRelief,Math.sqrt(c.strength));
                gl.uniform1f(u.uDepth,depths[c.materialIndex]*c.depthScale*Math.sqrt(c.strength));
                gl.activeTexture(gl.TEXTURE1);
                gl.bindTexture(gl.TEXTURE_2D,c.height??c.texture);
                gl.uniform1i(u.uHasHeight,Boolean(c.height));
                gl.uniform1i(u.uHardSurface,c.hardSurface);
                gl.activeTexture(gl.TEXTURE0);
                gl.bindTexture(gl.TEXTURE_2D,c.texture);gl.bindBuffer(gl.ARRAY_BUFFER,c.buffer);
                for(const [name,n,offset] of [['aPosition',3,0],['aUv',2,12]]){
                    const a=glProgram.attribute[name];gl.enableVertexAttribArray(a);gl.vertexAttribPointer(a,n,gl.FLOAT,false,20,offset);
                }
                gl.drawArrays(gl.TRIANGLES,0,c.size);
            }
            restoreScene();
            gl.activeTexture(gl.TEXTURE1);gl.bindTexture(gl.TEXTURE_2D,oldHeight);
            gl.activeTexture(gl.TEXTURE0);gl.bindTexture(gl.TEXTURE_2D,oldTexture);gl.activeTexture(oldUnit);
            if(!cull)gl.disable(gl.CULL_FACE);
            if(!blend)gl.disable(gl.BLEND);else gl.enable(gl.BLEND);
            if(!depth)gl.disable(gl.DEPTH_TEST);
            gl.blendFuncSeparate(...blendModes);gl.depthMask(depthMask);
            gl.bindVertexArray(oldVao);gl.bindBuffer(gl.ARRAY_BUFFER,oldBuffer);gl.useProgram(oldProgram);
        },
        free(gl){
            request++;map=null;models=[];pending=null;lastSector='';
            clearBuffers(gl);
            capture.free(gl);
            if(glProgram)gl.deleteProgram(glProgram);
            if(vao)gl.deleteVertexArray(vao);
            for(const texture of gpuTextures.values())gl.deleteTexture(texture);
            for(const texture of gpuHeights.values())gl.deleteTexture(texture);
            gpuHeights.clear();materials={};
            gpuTextures.clear();images.clear();modelCache.clear();glProgram=vao=null;
        }
    };
}
