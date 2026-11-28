import { graphicsTab } from './graphics-enhanced.js';

const parallaxLabels = {building:'Buildings',paving:'Roads and paving',rock:'Rocks',flora:'Plants',prop:'Props',ground:'Natural ground'};
const reliefLabels = {natural:'Natural terrain',road:'Roads and paving',building:'Buildings',prop:'Rocks and props'};
export const parallaxRoles = Object.keys(parallaxLabels);
const toDepth = value => Math.min(.027,value/3700);
const percent = (value, fallback) => Number.isFinite(value)
    ? Math.round(Math.min(100,Math.max(0,value))) : fallback;

export function textureControls(settings,api) {
    const baseline = percent(Number(settings?.surface_depth??55),55);
    const previous = percent(api.preferences?.get('surface_depth',null),baseline);
    const {terrain_strength,road_strength,building_strength,prop_strength,strength} = settings??{};
    const groups = [
        {title:'Relief shading',type:'relief',key:'relief_strength',labels:reliefLabels,
            defaults:{natural:terrain_strength??strength??46,road:road_strength??strength??46,
                building:building_strength??42,prop:prop_strength??35}},
        {title:'Parallax strength',type:'depth',key:'parallax_by_material',labels:parallaxLabels,
            defaults:Object.fromEntries(parallaxRoles.map(role=>[role,previous]))},
    ];
    for(const group of groups){
        const saved=api.preferences?.get(group.key,null);
        group.values=Object.fromEntries(Object.keys(group.labels).map(role=>[role,percent(saved?.[role],group.defaults[role])]));
    }
    const relief=Object.fromEntries(Object.entries(groups[0].values).map(([role,value])=>[role,value/100]));
    const depths=new Float32Array(parallaxRoles.map(role=>toDepth(groups[1].values[role])));
    const panel=graphicsTab(api,'textures-plus','Textures+');
    if(!panel)return {relief,depths};

    panel.innerHTML = `
        <style>
            .textures-plus-settings{box-sizing:border-box;padding:8px 12px}
            .textures-plus-settings details{margin:0 0 5px}
            .textures-plus-settings summary{cursor:pointer;font-weight:bold;min-height:44px;line-height:44px}
            .textures-plus-settings .row{display:grid;grid-template-columns:minmax(85px,1fr) minmax(70px,2fr) 42px;align-items:center;gap:8px}
            .textures-plus-settings input{width:100%;height:44px;margin:0;accent-color:#534590}
            .textures-plus-settings output{text-align:right;font-variant-numeric:tabular-nums}
            .textures-plus-settings p{margin:0;color:#4b4750}
            .textures-plus-settings p:empty{display:none}
        </style>
        <div class="textures-plus-settings">
            ${groups.map(({title,type,labels})=>`
                <details name="textures-plus-controls" ${type==='relief'?'open':''}>
                    <summary>${title}</summary>
                    ${Object.entries(labels).map(([role,label])=>`
                        <div class="row">
                            <label for="textures-plus-${type}-${role}">${label}</label>
                            <input id="textures-plus-${type}-${role}" type="range" min="0" max="100" step="1">
                            <output for="textures-plus-${type}-${role}"></output>
                        </div>`).join('')}
                </details>`).join('')}
            <p role="status"></p>
        </div>`;
    const status=panel.querySelector('[role=status]');
    for(const {key,type,values} of groups){
        for(const [index,role] of Object.keys(values).entries()){
            const slider=panel.querySelector('#textures-plus-'+type+'-'+role);
            const output=slider.nextElementSibling;
            const show=()=>{
                output.value=values[role]===0?'Off':values[role]+'%';
                slider.setAttribute('aria-valuetext',output.value);
            };
            slider.value=values[role];
            show();
            slider.addEventListener('input',()=>{
                const value=values[role]=slider.valueAsNumber;
                if(type==='relief')relief[role]=value/100;
                else depths[index]=toDepth(value);
                show();
            });
            slider.addEventListener('change',()=>{
                try{
                    api.preferences.set(key,values);
                    status.textContent='';
                }catch{
                    status.textContent='Settings updated. They could not be saved.';
                }
            });
        }
    }
    return {relief,depths};
}
