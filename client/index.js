import legacyLauncher from './launcher-migration.js';
import inGameDefaults from './ingame-defaults.js';
import { textureControls, parallaxRoles } from './parallax-control.js';
import { createSurfaceCapture, bindSurfaceCapture } from './surface-capture.js';
import { materialKey, materialCatalog, heightImage, materialDepthScale } from './height-library.js';
import { buildingLayer } from './buildings.js';
import { LIGHT_EVENT, MATERIAL_DETAIL, materialEye, materialLight } from './lighting.js';

const VERTEX = `#version 300 es
precision highp float;
in vec3 aPosition;
in vec2 aUv;
in float aStrength;
in vec4 aBounds;
in float aHeightLayer;
in float aDepthScale;
in float aMaterial;
uniform mat4 uView, uProjection;
out vec2 vUv;
out vec3 vPosition;
out float vStrength;
flat out vec4 vBounds;
flat out float vHeightLayer;
flat out float vDepthScale;
flat out int vMaterial;
void main() {
    vUv=aUv;
    vPosition=aPosition;
    vStrength=aStrength;
    vBounds=aBounds;
    vHeightLayer=aHeightLayer;
    vDepthScale=aDepthScale;
    vMaterial=int(aMaterial);
    gl_Position=uProjection*uView*vec4(aPosition,1.0);
    gl_Position.z-=gl_Position.w*.000015;
}`;

const FRAGMENT = `#version 300 es
precision highp float;
in vec2 vUv;
in vec3 vPosition;
in float vStrength;
flat in vec4 vBounds;
flat in float vHeightLayer;
flat in float vDepthScale;
flat in int vMaterial;
uniform highp sampler2DArray uHeightAtlas;
uniform sampler2D uTerrain;
uniform vec2 uReliefStrength;
uniform vec3 uLightDir, uEye;
uniform vec3 uDepthHard, uDepthSoft;
uniform bool uFog;
uniform vec2 uFogRange;
out vec4 fragColor;
#define GROUND_HEIGHTS
${MATERIAL_DETAIL}

void main() {
    float fogFade=uFog?1.0-smoothstep(uFogRange.x,uFogRange.y,gl_FragCoord.z/gl_FragCoord.w):1.0;
    float strength=vStrength*uReliefStrength[vMaterial==1?1:0];
    if(strength<=0.0)discard;
    float depth=vMaterial<3?uDepthHard[vMaterial]:uDepthSoft[vMaterial-3];
    vec2 shifted=materialParallax(uTerrain,vUv,vBounds,vPosition,uEye,depth*vDepthScale*sqrt(strength));
    float change=materialDetail(uTerrain,vUv,shifted,vBounds,vPosition,uLightDir)*sqrt(strength)*fogFade;
    // The artwork already carries highlights and shadows. Soften the added
    // shading without changing the displacement calculation.
    change*=.45;
    fragColor=reliefComposite(uTerrain,vUv,mix(vUv,shifted,fogFade),vBounds,change);
}`;

const materials=/(벽돌|바위|암석|절벽|자갈|돌길|돌바닥|판자|brick|cobble|stone|rock|gravel|slate|plank)/i;
const roads=/(벽돌|돌길|돌바닥|포도|도로|길바닥|prt_도시|brick|cobble|road|path|street|pavement|plank)/i;
const excluded=/(용암|lava|water|aquatic|snow|벽지|carpet)/i;
const decoder=new TextDecoder('euc-kr');
const clamp=(a,b,v)=>Math.max(a,Math.min(b,v));
function textureName(raw) {
    const name=String(raw||'');
    return /[^\x00-\xff]/.test(name)?name:decoder.decode(Uint8Array.from(name,c=>c.charCodeAt(0)));
}

function matches(raw) {
    const name=textureName(raw);
    return (materials.test(name)||roads.test(name))&&!excluded.test(name);
}

export function nearbySurfaces(map,centerX,centerZ,natural=1,road=1,catalog={},layers=new Map(),usedMaterials=new Set()) {
    const {width,height,cellTexture,cellHeights,cellAtlas,textureNames}=map;
    if (!cellTexture||!cellHeights||!cellAtlas||!textureNames) return [];
    const eligible=textureNames.map(name=>{
        const role=catalog[materialKey(name)]?.[0];
        if(role==='flat'||(!role&&!matches(name)))return null;
        const label=textureName(name);
        const kind=parallaxRoles.includes(role)?role
            :roads.test(label)?'paving':/(rock|boulder|바위|암석|절벽)/i.test(label)?'rock':'ground';
        const scale=materialDepthScale(role??(kind==='paving'?'paving':undefined));
        return [kind==='paving'?road:natural,scale,parallaxRoles.indexOf(kind)];
    });
    const cols=Math.max(1,Math.round(Math.sqrt(textureNames.length)));
    const rows=Math.max(1,Math.ceil(Math.sqrt(textureNames.length)));
    const atlasWidth=2**Math.ceil(Math.log2(cols*258));
    const atlasHeight=2**Math.ceil(Math.log2(rows*258));
    const out=[];
    const cx=Math.floor(centerX/2),cz=Math.floor(centerZ/2);
    const reach=16;
    for (let z=Math.max(0,cz-reach);z<Math.min(height,cz+reach+1);z++) {
        for (let x=Math.max(0,cx-reach);x<Math.min(width,cx+reach+1);x++) {
            const i=x+z*width;
            const material=eligible[cellTexture[i]];
            if (!material?.[0]) continue;
            const [tileStrength,depthScale,materialIndex]=material;
            const dist=Math.hypot(x-cx,z-cz);
            if (dist>=reach||out.length>=850000) continue;
            usedMaterials.add(materialIndex);
            const strength=tileStrength*(1-clamp(0,1,(dist-11)/5));
            const k=i*8;
            const u=[cellAtlas[k],cellAtlas[k+2],cellAtlas[k+4],cellAtlas[k+6]];
            const v=[cellAtlas[k+1],cellAtlas[k+3],cellAtlas[k+5],cellAtlas[k+7]];
            // The client packs full image slots with a 1-texel border.
            // A ground face can show only part of that slot.
            const texture=cellTexture[i];
            const px=(texture%cols)*258+1,py=Math.floor(texture/cols)*258+1;
            const bounds=[px/atlasWidth,py/atlasHeight,(px+256)/atlasWidth,(py+256)/atlasHeight];
            for (const corner of [0,1,3,3,2,0]) {
                out.push((x+(corner&1))*2,cellHeights[i*4+corner],(z+(corner>>1))*2,
                    u[corner],v[corner],strength,...bounds,layers.get(cellTexture[i])??-1,depthScale,materialIndex);
            }
        }
    }
    return out;
}

export default function init(settings,api) {
    settings = { ...inGameDefaults, ...legacyLauncher, ...settings };
    const {relief,depths}=textureControls(settings,api);
    const buildings=buildingLayer(relief,depths);
    let map,program,buffer,vao,count=0,lastX,lastZ;
    let skyDirection=null,catalog={},generation=0,pendingAtlas=[],heightAtlas=null;
    const layers=new Map(),usedMaterials=new Set();
    const hardDepths=depths.subarray(0,3),softDepths=depths.subarray(3);
    const capture=createSurfaceCapture();
    const receiveLight=event=>{skyDirection=event.detail??null;};
    api.graphics.hook({
        name:'Textures+',
        init(gl,current){
            map=current;lastX=lastZ=undefined;
            globalThis.addEventListener(LIGHT_EVENT,receiveLight);
            buildings.init(current);
            const currentGeneration=++generation;
            void materialCatalog().then(async index=>{
                if(currentGeneration!==generation)return;
                catalog=index;
                const wanted=(current.textureNames??[]).map((name,i)=>[i,index[materialKey(name)]])
                    .filter(([,entry])=>entry?.[1]).slice(0,Math.min(192,gl.getParameter(gl.MAX_ARRAY_TEXTURE_LAYERS)));
                const ready=await Promise.all(wanted.map(async([i,entry])=>[i,await heightImage(entry)]));
                if(currentGeneration===generation)pendingAtlas=ready.filter(([,image])=>image);
                lastX=lastZ=undefined;
            });
        },
        render(stage,ctx) {
            if (stage==='models') {buildings.render(ctx,skyDirection);return;}
            if ((!relief.natural&&!relief.road)||stage!=='ground'||!map||!ctx.player||!ctx.gl.createVertexArray) return;
            const {gl,player,modelView,projection,fog}=ctx;
            const textures=map.groundTextures?.();
            if (!textures?.atlas) return;
            const oldVao=gl.getParameter(gl.VERTEX_ARRAY_BINDING),oldBuffer=gl.getParameter(gl.ARRAY_BUFFER_BINDING);
            if (!program) {
                program=ctx.createProgram(VERTEX,FRAGMENT);
                if (!program) return;
                buffer=gl.createBuffer();
                vao=gl.createVertexArray();
                gl.bindVertexArray(vao);
                gl.bindBuffer(gl.ARRAY_BUFFER,buffer);
                for(const [name,size,offset] of [['aPosition',3,0],['aUv',2,12],['aStrength',1,20],['aBounds',4,24],['aHeightLayer',1,40],['aDepthScale',1,44],['aMaterial',1,48]]) {
                    const at=program.attribute[name];
                    gl.enableVertexAttribArray(at);
                    gl.vertexAttribPointer(at,size,gl.FLOAT,false,52,offset);
                }
                gl.bindVertexArray(oldVao);
                gl.bindBuffer(gl.ARRAY_BUFFER,oldBuffer);
            }
            if(pendingAtlas){
                const unit=gl.getParameter(gl.ACTIVE_TEXTURE);
                gl.activeTexture(gl.TEXTURE1);
                const previous=gl.getParameter(gl.TEXTURE_BINDING_2D_ARRAY);
                heightAtlas=gl.createTexture();
                gl.bindTexture(gl.TEXTURE_2D_ARRAY,heightAtlas);
                const supported=pendingAtlas.filter(([,image])=>image.width===image.height&&[128,256,512].includes(image.width));
                const size=Math.max(128,...supported.map(([,image])=>image.width));
                gl.texStorage3D(gl.TEXTURE_2D_ARRAY,1,gl.R8,size,size,Math.max(1,supported.length));
                if(supported.length){
                    const canvas=document.createElement('canvas');
                    canvas.width=canvas.height=size;
                    const staging=canvas.getContext('2d',{willReadFrequently:true});
                    const channel=new Uint8Array(size*size);
                    for(const [layer,[index,image]] of supported.entries()){
                        staging.clearRect(0,0,size,size);
                        staging.drawImage(image,0,0,size,size);
                        const rgba=staging.getImageData(0,0,size,size).data;
                        for(let i=0;i<channel.length;i++)channel[i]=rgba[4*i];
                        gl.texSubImage3D(gl.TEXTURE_2D_ARRAY,0,0,0,layer,size,size,1,gl.RED,gl.UNSIGNED_BYTE,channel);
                        layers.set(index,layer);
                    }
                }
                gl.texParameteri(gl.TEXTURE_2D_ARRAY,gl.TEXTURE_MIN_FILTER,gl.LINEAR);
                gl.texParameteri(gl.TEXTURE_2D_ARRAY,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
                gl.bindTexture(gl.TEXTURE_2D_ARRAY,previous);
                gl.activeTexture(unit);
                pendingAtlas=null;
                lastX=lastZ=undefined;
            }
            const x=Math.floor(player[0]/8)*8+4,z=Math.floor(player[1]/8)*8+4;
            if (x!==lastX||z!==lastZ) {
                lastX=x;lastZ=z;
                usedMaterials.clear();
                const vertices=nearbySurfaces(map,x,z,1,1,catalog,layers,usedMaterials);
                count=vertices.length/13;
                gl.bindBuffer(gl.ARRAY_BUFFER,buffer);
                gl.bufferData(gl.ARRAY_BUFFER,new Float32Array(vertices),gl.STATIC_DRAW);
                gl.bindBuffer(gl.ARRAY_BUFFER,oldBuffer);
            }
            if (!count) return;
            const active=gl.getParameter(gl.ACTIVE_TEXTURE),oldProgram=gl.getParameter(gl.CURRENT_PROGRAM);
            const blend=gl.isEnabled(gl.BLEND),cull=gl.isEnabled(gl.CULL_FACE),depth=gl.isEnabled(gl.DEPTH_TEST);
            const depthMask=gl.getParameter(gl.DEPTH_WRITEMASK);
            const blendModes=[gl.BLEND_SRC_RGB,gl.BLEND_DST_RGB,gl.BLEND_SRC_ALPHA,gl.BLEND_DST_ALPHA].map(n=>gl.getParameter(n));
            const scene=[...usedMaterials].some(index=>depths[index]>0&&(index===1?relief.road:relief.natural)>0)?capture.take(gl):null;
            gl.useProgram(program);
            gl.bindVertexArray(vao);
            if(scene)gl.disable(gl.BLEND);else gl.enable(gl.BLEND);
            gl.blendFuncSeparate(gl.DST_COLOR,gl.ONE_MINUS_SRC_ALPHA,gl.ZERO,gl.ONE);
            gl.disable(gl.CULL_FACE);
            gl.enable(gl.DEPTH_TEST);
            gl.depthMask(false);
            const u=program.uniform;
            gl.activeTexture(gl.TEXTURE0);
            const bound=gl.getParameter(gl.TEXTURE_BINDING_2D);
            gl.bindTexture(gl.TEXTURE_2D,textures.atlas);
            gl.uniform1i(u.uTerrain,0);
            gl.activeTexture(gl.TEXTURE1);
            const originalArray=gl.getParameter(gl.TEXTURE_BINDING_2D_ARRAY);
            gl.bindTexture(gl.TEXTURE_2D_ARRAY,heightAtlas);
            gl.uniform1i(u.uHeightAtlas,1);
            gl.uniformMatrix4fv(u.uView,false,modelView);
            gl.uniformMatrix4fv(u.uProjection,false,projection);
            gl.uniform2f(u.uReliefStrength,relief.natural,relief.road);
            gl.uniform3fv(u.uDepthHard,hardDepths);
            gl.uniform3fv(u.uDepthSoft,softDepths);
            gl.uniform3fv(u.uLightDir,materialLight(skyDirection,ctx.light?.direction));
            gl.uniform3fv(u.uEye,materialEye(modelView));
            gl.uniform1i(u.uFog,Boolean(fog?.use&&fog.exist));
            gl.uniform2f(u.uFogRange,fog?.near??0,fog?.far??1);
            const restoreScene=bindSurfaceCapture(gl,program,u,scene,textures.atlas);
            gl.drawArrays(gl.TRIANGLES,0,count);
            restoreScene();
            gl.bindTexture(gl.TEXTURE_2D_ARRAY,originalArray);
            gl.activeTexture(gl.TEXTURE0);
            gl.bindTexture(gl.TEXTURE_2D,bound);
            gl.activeTexture(active);
            gl.depthMask(depthMask);
            gl.blendFuncSeparate(...blendModes);
            if(!blend)gl.disable(gl.BLEND);else gl.enable(gl.BLEND);
            if (cull) gl.enable(gl.CULL_FACE);
            if (!depth) gl.disable(gl.DEPTH_TEST);
            gl.bindVertexArray(oldVao);
            gl.useProgram(oldProgram);
        },
        free(gl) {
            globalThis.removeEventListener(LIGHT_EVENT,receiveLight);
            skyDirection=null;
            ++generation;
            catalog={};layers.clear();pendingAtlas=null;
            if(heightAtlas)gl.deleteTexture(heightAtlas);
            heightAtlas=null;
            buildings.free(gl);
            capture.free(gl);
            if (vao) gl.deleteVertexArray(vao);
            if (buffer) gl.deleteBuffer(buffer);
            if (program) gl.deleteProgram(program);
            vao=buffer=program=map=null;count=0;
        },
    });
}
