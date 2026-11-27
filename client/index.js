import { buildingLayer } from './buildings.js';

const VERTEX = `#version 300 es
precision highp float;
in vec3 aPosition;
in vec4 aUv;
in float aEdge;
in float aStrength;
uniform mat4 uView;
uniform mat4 uProjection;
uniform sampler2D uTerrain;
uniform float uRelief;
out vec4 vUv;
out vec3 vWorld;
out float vEdge;
out float vStrength;

float heightField(vec3 rgb) {
    float luma=dot(rgb,vec3(0.2126,0.7152,0.0722));
    return smoothstep(0.18,0.76,luma);
}

void main() {
    vUv=aUv;
    vEdge=aEdge;
    vStrength=aStrength;
    vWorld=aPosition;
    float relief=heightField(textureLod(uTerrain,aUv.xy,0.0).rgb);
    vWorld.y-=0.013+aEdge*uRelief*relief*aStrength;
    gl_Position=uProjection*uView*vec4(vWorld,1.0);
}`;

const FRAGMENT = `#version 300 es
precision highp float;
in vec4 vUv;
in vec3 vWorld;
in float vEdge;
in float vStrength;
uniform sampler2D uTerrain;
uniform sampler2D uLightmap;
uniform bool uLightmapUse;
uniform vec3 uAmbient;
uniform vec3 uDiffuse;
uniform vec3 uSun;
uniform float uStrength;
uniform bool uFog;
uniform vec2 uFogRange;
uniform vec3 uFogColor;
out vec4 fragColor;

void main() {
    vec3 color=texture(uTerrain,vUv.xy).rgb;
    vec3 normal=normalize(cross(dFdx(vWorld),dFdy(vWorld)));
    if(normal.y>0.0)normal=-normal;
    float flatLight=max(0.0,-uSun.y);
    float reliefLight=max(0.0,dot(normal,uSun));
    vec3 shading=clamp(uAmbient+uDiffuse*flatLight+uDiffuse*(reliefLight-flatLight)*0.78,0.0,1.35);
    color*=shading;
    if(uLightmapUse) {
        vec4 baked=texture(uLightmap,vUv.zw);
        color=color*baked.a+baked.rgb;
    }
    if(uFog)color=mix(color,uFogColor,smoothstep(uFogRange.x,uFogRange.y,gl_FragCoord.z/gl_FragCoord.w));
    fragColor=vec4(color,uStrength*smoothstep(0.0,0.65,vEdge)*vStrength);
}`;

const materials=/(벽돌|바위|암석|절벽|자갈|맨땅|돌길|돌바닥|판자|brick|cobble|stone|rock|gravel|slate|plank)/i;
const roads=/(벽돌|돌길|돌바닥|포도|도로|길바닥|prt_도시|brick|cobble|road|path|street|pavement|plank)/i;
const excluded=/(용암|lava|water|aquatic|snow|벽지|carpet)/i;
const decoder=new TextDecoder('euc-kr');
const clamp=(a,b,v)=>Math.max(a,Math.min(b,v));
const mix=(a,b,t)=>a+(b-a)*t;

function textureName(raw) {
    const name=String(raw||'');
    return /[^\x00-\xff]/.test(name)?name:decoder.decode(Uint8Array.from(name,c=>c.charCodeAt(0)));
}

function matches(raw) {
    const name=textureName(raw);
    return (materials.test(name)||roads.test(name))&&!excluded.test(name);
}

function blend(points,i,stride,c,x,y) {
    return mix(mix(points[i+c],points[i+stride+c],x),mix(points[i+stride*2+c],points[i+stride*3+c],x),y);
}

export function subdivideNearby(map,centerX,centerZ,natural=1,road=1) {
    const {width,height,cellTexture,cellHeights,cellAtlas,cellLight,textureNames}=map;
    if (!cellTexture||!cellHeights||!cellAtlas||!cellLight||!textureNames) return [];
    const eligible=textureNames.map(name=>matches(name)?(roads.test(textureName(name))?road:natural):0);
    const out=[];
    const cx=Math.floor(centerX/2),cz=Math.floor(centerZ/2);
    const reach=16;
    for (let z=Math.max(0,cz-reach);z<Math.min(height,cz+reach+1);z++) {
        for (let x=Math.max(0,cx-reach);x<Math.min(width,cx+reach+1);x++) {
            const i=x+z*width;
            const tileStrength=eligible[cellTexture[i]];
            if (!tileStrength) continue;
            const dist=Math.hypot(x-cx,z-cz);
            if (dist>=reach||out.length>=850000) continue;
            const divisions=dist<8?4:2;
            const covered=1-clamp(0,1,(dist-11)/5);
            const vertex=(u,v)=>{
                const y=blend(cellHeights,i*4,1,0,u,v);
                const s=blend(cellAtlas,i*8,2,0,u,v),t=blend(cellAtlas,i*8,2,1,u,v);
                const ls=mix(cellLight[i*4],cellLight[i*4+2],u),lt=mix(cellLight[i*4+1],cellLight[i*4+3],v);
                const edge=Math.min(1,6*Math.min(u,v,1-u,1-v))*covered;
                return [(x+u)*2,y,(z+v)*2,s,t,ls,lt,edge,tileStrength];
            };
            for(let v=0;v<divisions;v++) for(let u=0;u<divisions;u++) {
                const a=vertex(u/divisions,v/divisions),b=vertex((u+1)/divisions,v/divisions);
                const c=vertex(u/divisions,(v+1)/divisions),d=vertex((u+1)/divisions,(v+1)/divisions);
                out.push(...a,...b,...c,...b,...d,...c);
            }
        }
    }
    return out;
}

export default function init(settings,api) {
    const natural=clamp(0,1,Number(settings?.terrain_strength??settings?.strength??46)/100);
    const road=clamp(0,1,Number(settings?.road_strength??settings?.strength??46)/100);
    const structure=clamp(0,1,Number(settings?.building_strength??42)/100);
    if (!(natural||road||structure)) return;
    const buildings=structure?buildingLayer(structure):null;
    let map,program,buffer,vao,count=0,lastX,lastZ;
    api.graphics.hook({
        name:'Terrain Relief',
        init(_gl,current){map=current;lastX=lastZ=undefined;buildings?.init(current);},
        render(stage,ctx) {
            if (stage==='models') {buildings?.render(ctx);return;}
            if ((!natural&&!road)||stage!=='ground'||!map||!ctx.player||!ctx.gl.createVertexArray) return;
            const {gl,player,modelView,projection,fog,light}=ctx;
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
                for(const [name,size,offset] of [['aPosition',3,0],['aUv',4,12],['aEdge',1,28],['aStrength',1,32]]) {
                    const at=program.attribute[name];
                    gl.enableVertexAttribArray(at);
                    gl.vertexAttribPointer(at,size,gl.FLOAT,false,36,offset);
                }
                gl.bindVertexArray(oldVao);
                gl.bindBuffer(gl.ARRAY_BUFFER,oldBuffer);
            }
            const x=Math.floor(player[0]/8)*8+4,z=Math.floor(player[1]/8)*8+4;
            if (x!==lastX||z!==lastZ) {
                lastX=x;lastZ=z;
                const vertices=subdivideNearby(map,x,z,natural,road);
                count=vertices.length/9;
                gl.bindBuffer(gl.ARRAY_BUFFER,buffer);
                gl.bufferData(gl.ARRAY_BUFFER,new Float32Array(vertices),gl.STATIC_DRAW);
                gl.bindBuffer(gl.ARRAY_BUFFER,oldBuffer);
            }
            if (!count) return;
            const active=gl.getParameter(gl.ACTIVE_TEXTURE),oldProgram=gl.getParameter(gl.CURRENT_PROGRAM);
            const blend=gl.isEnabled(gl.BLEND),cull=gl.isEnabled(gl.CULL_FACE),depth=gl.isEnabled(gl.DEPTH_TEST);
            const depthMask=gl.getParameter(gl.DEPTH_WRITEMASK);
            const blendModes=[gl.BLEND_SRC_RGB,gl.BLEND_DST_RGB,gl.BLEND_SRC_ALPHA,gl.BLEND_DST_ALPHA].map(n=>gl.getParameter(n));
            gl.useProgram(program);
            gl.bindVertexArray(vao);
            gl.enable(gl.BLEND);
            gl.blendFunc(gl.SRC_ALPHA,gl.ONE_MINUS_SRC_ALPHA);
            gl.disable(gl.CULL_FACE);
            gl.enable(gl.DEPTH_TEST);
            gl.depthMask(true);
            const u=program.uniform;
            const bound=[];
            for (const [unit,texture] of [textures.atlas,textures.lightmap||textures.atlas].entries()) {
                gl.activeTexture(gl.TEXTURE0+unit);
                bound[unit]=gl.getParameter(gl.TEXTURE_BINDING_2D);
                gl.bindTexture(gl.TEXTURE_2D,texture);
            }
            gl.uniform1i(u.uTerrain,0);
            gl.uniform1i(u.uLightmap,1);
            gl.uniform1i(u.uLightmapUse,Boolean(ctx.lightmap&&textures.lightmap));
            gl.uniformMatrix4fv(u.uView,false,modelView);
            gl.uniformMatrix4fv(u.uProjection,false,projection);
            gl.uniform1f(u.uRelief,0.23);
            gl.uniform1f(u.uStrength,0.74);
            gl.uniform3fv(u.uAmbient,light?.ambient||[0.35,0.35,0.35]);
            gl.uniform3fv(u.uDiffuse,light?.diffuse||[0.70,0.70,0.70]);
            gl.uniform3fv(u.uSun,light?.direction||[0,-1,0]);
            gl.uniform1i(u.uFog,Boolean(fog?.use&&fog.exist));
            gl.uniform2f(u.uFogRange,fog?.near??0,fog?.far??1);
            gl.uniform3fv(u.uFogColor,fog?.color||[1,1,1]);
            gl.drawArrays(gl.TRIANGLES,0,count);
            for (let i=0;i<bound.length;i++) {
                gl.activeTexture(gl.TEXTURE0+i);
                gl.bindTexture(gl.TEXTURE_2D,bound[i]);
            }
            gl.activeTexture(active);
            gl.depthMask(depthMask);
            gl.blendFuncSeparate(...blendModes);
            if (!blend) gl.disable(gl.BLEND);
            if (cull) gl.enable(gl.CULL_FACE);
            if (!depth) gl.disable(gl.DEPTH_TEST);
            gl.bindVertexArray(oldVao);
            gl.useProgram(oldProgram);
        },
        free(gl) {
            buildings?.free(gl);
            if (vao) gl.deleteVertexArray(vao);
            if (buffer) gl.deleteBuffer(buffer);
            if (program) gl.deleteProgram(program);
            vao=buffer=program=map=null;count=0;
        },
    });
}
