export const LIGHT_EVENT = 'ragnarok-living-light:material-direction';

export function materialLight(source, fallback) {
    const d=source??fallback;
    if ((!Array.isArray(d)&&!ArrayBuffer.isView(d))||d.length!==3||
        !Array.from(d).every(Number.isFinite)||Math.hypot(...d)<1e-5) return [-.55,-.80,-.55];
    return [d[0],d[1],d[2]];
}

export function materialEye(view) {
    // Rotation is orthonormal in MapRenderer's view matrix.
    return [0,4,8].map(i=>-(view[i]*view[12]+view[i+1]*view[13]+view[i+2]*view[14]));
}

export const MATERIAL_DETAIL = `
float textureHeight(sampler2D material, vec2 uv, vec4 bounds) {
#ifdef GROUND_HEIGHTS
    if(vHeightLayer>=0.0){
        vec2 normalizedUv=clamp((uv-bounds.xy)/max(bounds.zw-bounds.xy,vec2(1e-6)),0.0,1.0);
        return textureLod(uHeightAtlas,vec3(normalizedUv,vHeightLayer),0.0).r;
    }
#else
    if(uHasHeight)return textureLod(uHeightMap,uv,0.0).r;
#endif
    return dot(textureLod(material,clamp(uv,bounds.xy,bounds.zw),0.0).rgb,vec3(.2126,.7152,.0722));
}

// Relief height is sampled in material coordinates. Trace from the raised
// face to the valley so the stone faces and joints shift with the view angle.
vec2 materialParallax(sampler2D material,vec2 uv,vec4 bounds,vec3 pos,vec3 eye,float strength) {
    vec3 dx=dFdx(pos),dy=dFdy(pos);
    vec2 ux=dFdx(uv),uy=dFdy(uv);
    float det=ux.x*uy.y-ux.y*uy.x;
    vec3 face=cross(dx,dy);
    if(abs(det)<1e-10||dot(face,face)<1e-12) return uv;
    vec3 normal=normalize(face),view=normalize(eye-pos);
    vec3 tangent=normalize((dx*uy.y-dy*ux.y)*sign(det));
    vec3 bitangent=normalize((dy*ux.x-dx*uy.x)*sign(det));
    float grazing=max(abs(dot(normal,view)),.32);
    vec2 whole=min(vec2(1.0),bounds.zw-bounds.xy);
    vec2 footprint=max(abs(ux),abs(uy));
    float distanceFade=1.0-smoothstep(.008,.027,max(footprint.x/whole.x,footprint.y/whole.y));
    vec2 ray=vec2(dot(tangent,view),dot(bitangent,view))/grazing*whole*min(strength,.065)*distanceFade;
    if(dot(ray,ray)<1e-12)return uv;
    vec2 stepUv=ray/12.0;
    vec2 at=uv;
    float depth=0.0;
    float nextHeight=1.0-smoothstep(.13,.70,textureHeight(material,at,bounds));
    for(int i=0;i<12;i++){
        if(depth>=nextHeight)break;
        at-=stepUv;
        depth+=1.0/12.0;
        nextHeight=1.0-smoothstep(.13,.70,textureHeight(material,at,bounds));
    }
    vec2 previous=at+stepUv;
    float behind=depth-nextHeight;
    float ahead=1.0-smoothstep(.13,.70,textureHeight(material,previous,bounds))-(depth-1.0/12.0);
    at=mix(at,previous,clamp(behind/max(behind+ahead,.0001),0.0,1.0));
    return clamp(at,bounds.xy,bounds.zw);
}

uniform sampler2D uSceneBeforeRelief;
uniform bool uHaveScene;
uniform vec4 uSceneBox;
vec4 reliefComposite(sampler2D material,vec2 uv,vec2 shifted,vec4 bounds,float shade) {
    if(!uHaveScene) return vec4(vec3(max(0.0,shade)),max(0.0,-shade));
    vec3 scene=texture(uSceneBeforeRelief,(gl_FragCoord.xy-uSceneBox.xy)/uSceneBox.zw).rgb;
    vec3 base=texture(material,uv).rgb;
    vec3 displaced=texture(material,clamp(shifted,bounds.xy,bounds.zw)).rgb;
    // Reuse the original lighting and fog from this pixel, with a protected
    // dark denominator. At zero shift the albedo correction cancels exactly.
    vec3 light=clamp((scene+.025)/(base+.025),0.0,2.0);
    vec3 result=(scene+(displaced-base)*light)*(1.0+shade);
    return vec4(clamp(result,0.0,1.0),1.0);
}

float materialDetail(sampler2D material,vec2 uv,vec2 sampleUv,vec4 bounds,vec3 position,vec3 lightDir) {
    vec3 dx=dFdx(position),dy=dFdy(position);
    vec2 ux=dFdx(uv),uy=dFdy(uv);
    float det=ux.x*uy.y-ux.y*uy.x;
    vec3 face=cross(dx,dy);
    if(abs(det)<1e-10||dot(face,face)<1e-12) return 0.0;
    vec3 normal=normalize(face);
    vec3 tangent=normalize((dx*uy.y-dy*ux.y)*sign(det));
    vec3 bitangent=normalize((dy*ux.x-dx*uy.x)*sign(det));
    vec2 stepSize=max(1.0/vec2(textureSize(material,0)),min(vec2(1.0),bounds.zw-bounds.xy)/192.0);
    vec2 du=vec2(stepSize.x,0.0),dv=vec2(0.0,stepSize.y);
    float l=textureHeight(material,sampleUv-du,bounds),r=textureHeight(material,sampleUv+du,bounds);
    float b=textureHeight(material,sampleUv-dv,bounds),t=textureHeight(material,sampleUv+dv,bounds);
    float c=textureHeight(material,sampleUv,bounds);
    vec3 bumped=normalize(normal-1.6*((r-l)*tangent+(t-b)*bitangent));
    vec3 light=normalize(lightDir);
    float direct=max(0.0,dot(bumped,light))-max(0.0,dot(normal,light));
    float recess=max(0.0,(l+r+b+t)*.25-c);
    float shade=direct*.75-recess*.36;
#ifdef MODEL_MATERIAL
    if(uHardSurface){
        vec2 along=vec2(dot(light,tangent),dot(light,bitangent));
        vec2 stepTowardLight=along/max(length(along),.25)/vec2(textureSize(uHeightMap,0));
        float raised=textureHeight(material,sampleUv+stepTowardLight*2.0,bounds);
        float bevel=clamp((c-raised)*1.20,-.30,.21);
        shade=direct*1.35-recess*.75+bevel;
    }
#endif
    float mip=max(length(ux/stepSize),length(uy/stepSize));
    return clamp(shade,-.38,.33)*(1.0-smoothstep(1.3,3.5,mip));
}
`;
