import { graphicsTab } from './graphics-enhanced.js';

const labels = {building:'Buildings',paving:'Roads and paving',rock:'Rocks',flora:'Plants',prop:'Props',ground:'Natural ground'};
export const parallaxRoles = Object.keys(labels);
const preference = 'parallax_by_material';
const toDepth = value => Math.min(.027,value/3700);

export function parallaxControl(configured, api) {
    const percent = (value, fallback) => Number.isFinite(value)
        ? Math.round(Math.min(100,Math.max(0,value))) : fallback;
    const baseline = percent(Number(configured ?? 55),55);
    const previous = percent(api.preferences?.get('surface_depth',null),baseline);
    const saved = api.preferences?.get(preference,null);
    const values = parallaxRoles.map(role=>percent(saved?.[role],previous));
    const depths = new Float32Array(values.map(toDepth));
    const panel = graphicsTab(api,'textures-plus','Textures+');
    if (!panel) return depths;

    panel.innerHTML = `
        <style>
            .textures-plus-settings{box-sizing:border-box;padding:8px 12px}
            .textures-plus-settings h3{margin:2px 0 6px;font-size:13px}
            .textures-plus-settings .row{display:grid;grid-template-columns:minmax(85px,1fr) minmax(70px,2fr) 42px;align-items:center;gap:8px}
            .textures-plus-settings input{width:100%;height:44px;margin:0;accent-color:#534590}
            .textures-plus-settings output{text-align:right;font-variant-numeric:tabular-nums}
            .textures-plus-settings p{margin:0;color:#4b4750}
            .textures-plus-settings p:empty{display:none}
        </style>
        <div class="textures-plus-settings">
            <h3>Parallax strength</h3>
            ` + parallaxRoles.map(role=>`
                <div class="row">
                    <label for="textures-plus-depth-${role}">${labels[role]}</label>
                    <input id="textures-plus-depth-${role}" type="range" min="0" max="100" step="1">
                    <output for="textures-plus-depth-${role}"></output>
                </div>`).join('') + `
            <p role="status"></p>
        </div>`;
    const status = panel.querySelector('[role=status]');
    const sliders = [...panel.querySelectorAll('input')];
    for (const [index,slider] of sliders.entries()) {
        const output = slider.nextElementSibling;
        const showValue = () => {
            output.value = values[index] === 0 ? 'Off' : values[index]+'%';
            slider.setAttribute('aria-valuetext',output.value);
        };
        slider.value = values[index];
        showValue();
        slider.addEventListener('input',()=>{
            values[index] = slider.valueAsNumber;
            depths[index] = toDepth(values[index]);
            showValue();
        });
        slider.addEventListener('change',()=>{
            try {
                api.preferences.set(preference,Object.fromEntries(parallaxRoles.map((role,index)=>[role,values[index]])));
                status.textContent = '';
            } catch {
                status.textContent = 'Parallax updated. The settings could not be saved.';
            }
        });
    }
    return depths;
}
