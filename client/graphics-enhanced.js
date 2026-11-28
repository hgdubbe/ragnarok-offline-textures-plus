const key = Symbol.for('ragnarok.graphics-enhanced.tabs.v1');

// Graphics plugins can bundle this module to add a tab to the same window.
export function graphicsTab(api, id, title) {
    if (!api.ui?.window || !api.ui.menuButton) return null;
    let suite = globalThis[key];
    if (!suite) {
        const win = api.ui.window({id:'graphics-enhanced',title:'Graphics Enhanced',width:440,height:390,resizable:true});
        win.body.innerHTML = `
            <style>
                .graphics-enhanced{display:flex;flex-direction:column;height:100%;min-height:0;background:#f4f3f0;color:#24242a;font:13px Arial,sans-serif}
                .graphics-enhanced [role=tablist]{display:flex;flex:none;gap:4px;overflow:auto;padding:4px 8px 0;border-bottom:1px solid #b8b4c1}
                .graphics-enhanced [role=tab]{min-height:44px;padding:0 12px;border:1px solid #928a9c;border-radius:5px 5px 0 0;background:#edeaf1;color:#24242a;white-space:nowrap;cursor:pointer}
                .graphics-enhanced [role=tab][aria-selected=true]{background:#534590;color:white}
                .graphics-enhanced [role=tabpanel]{flex:1;min-height:0;overflow:auto}
                .graphics-enhanced :focus-visible{outline:2px solid #534590;outline-offset:2px}
            </style>
            <div class="graphics-enhanced">
                <div role="tablist" aria-label="Graphics mods"></div>
                <div class="graphics-enhanced-panels" style="display:contents"></div>
            </div>`;
        const tablist = win.body.querySelector('[role=tablist]');
        const panels = win.body.querySelector('.graphics-enhanced-panels');
        const tabs = new Map();
        const select = id => {
            for (const [key,{button,panel}] of tabs) {
                const active = key===id;
                panel.hidden = !active;
                button.tabIndex = active ? 0 : -1;
                button.setAttribute('aria-selected',String(active));
            }
        };
        tablist.addEventListener('keydown', event => {
            const buttons = [...tablist.querySelectorAll('button')];
            const index = buttons.indexOf(event.target);
            const next = {ArrowLeft:(index+buttons.length-1)%buttons.length,
                ArrowRight:(index+1)%buttons.length,Home:0,End:buttons.length-1}[event.key];
            if (index<0 || next===undefined) return;
            event.preventDefault();
            buttons[next].click();
            buttons[next].focus();
        });
        api.ui.menuButton({
            background:'esc_graphics_enhanced_a.bmp',hover:'esc_graphics_enhanced_b.bmp',
            down:'esc_graphics_enhanced_c.bmp',title:'Graphics Enhanced',onClick:()=>win.toggle(),
        });
        suite = globalThis[key] = {tablist,panels,tabs,select};
        api.cleanup?.(()=>{if(globalThis[key]===suite)delete globalThis[key];});
    }
    const {tabs,tablist,panels,select} = suite;
    if (tabs.has(id)) return tabs.get(id).panel;
    const doc = tablist.ownerDocument;
    const button = doc.createElement('button');
    button.type = 'button';
    button.id = 'graphics-enhanced-tab-'+id;
    button.textContent = title;
    button.setAttribute('role','tab');
    const panel = doc.createElement('section');
    panel.id = 'graphics-enhanced-panel-'+id;
    panel.tabIndex = 0;
    panel.setAttribute('role','tabpanel');
    panel.setAttribute('aria-labelledby',button.id);
    button.setAttribute('aria-controls',panel.id);
    button.addEventListener('click',()=>select(id));
    tabs.set(id,{button,panel});
    tablist.append(button);
    panels.append(panel);
    select(tablist.querySelector('[aria-selected=true]')?.id.slice('graphics-enhanced-tab-'.length) ?? id);
    api.cleanup?.(()=>{
        const wasSelected = button.getAttribute('aria-selected')==='true';
        tabs.delete(id);
        button.remove();
        panel.remove();
        if (wasSelected) select(tabs.keys().next().value);
    });
    return panel;
}
