export function createSurfaceCapture(){
    let target=null;
    const free=gl=>{
        if(!target)return;
        gl.deleteFramebuffer(target.framebuffer);
        gl.deleteTexture(target.texture);
        target=null;
    };
    return {
        take(gl){
            const source=gl.getParameter(gl.DRAW_FRAMEBUFFER_BINDING);
            if(!source)return null;
            const read=gl.getParameter(gl.READ_FRAMEBUFFER_BINDING);
            const box=gl.getParameter(gl.VIEWPORT);
            const [x,y,w,h]=box;
            if(w<1||h<1)return null;
            if(!target||target.w!==w||target.h!==h){
                free(gl);
                const previous=gl.getParameter(gl.TEXTURE_BINDING_2D);
                const texture=gl.createTexture(),framebuffer=gl.createFramebuffer();
                gl.bindTexture(gl.TEXTURE_2D,texture);
                gl.texStorage2D(gl.TEXTURE_2D,1,gl.RGBA8,w,h);
                gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.NEAREST);
                gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.NEAREST);
                gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER,framebuffer);
                gl.framebufferTexture2D(gl.DRAW_FRAMEBUFFER,gl.COLOR_ATTACHMENT0,gl.TEXTURE_2D,texture,0);
                const status=gl.checkFramebufferStatus(gl.DRAW_FRAMEBUFFER);
                gl.bindTexture(gl.TEXTURE_2D,previous);
                gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER,source);
                target={texture,framebuffer,w,h};
                if(status!==gl.FRAMEBUFFER_COMPLETE){free(gl);return null;}
            }
            gl.bindFramebuffer(gl.READ_FRAMEBUFFER,source);
            gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER,target.framebuffer);
            gl.blitFramebuffer(x,y,x+w,y+h,0,0,w,h,gl.COLOR_BUFFER_BIT,gl.NEAREST);
            gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER,source);
            gl.bindFramebuffer(gl.READ_FRAMEBUFFER,read);
            return {texture:target.texture,box};
        },
        free,
    };
}

export function bindSurfaceCapture(gl,program,u,scene,fallback){
    const previous=gl.getParameter(gl.ACTIVE_TEXTURE);
    gl.activeTexture(gl.TEXTURE2);
    const saved=gl.getParameter(gl.TEXTURE_BINDING_2D);
    gl.bindTexture(gl.TEXTURE_2D,scene?.texture??fallback);
    gl.uniform1i(u.uSceneBeforeRelief,2);
    gl.uniform1i(u.uHaveScene,Boolean(scene));
    gl.uniform4fv(u.uSceneBox,scene?.box??[0,0,1,1]);
    gl.activeTexture(previous);
    return ()=>{
        const active=gl.getParameter(gl.ACTIVE_TEXTURE);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D,saved);
        gl.activeTexture(active);
    };
}
