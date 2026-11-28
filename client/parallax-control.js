const preference = 'surface_depth';

export function parallaxControl(configured, api) {
    const percent = (value, fallback) => Number.isFinite(value)
        ? Math.round(Math.min(100, Math.max(0, value))) : fallback;
    const baseline = percent(Number(configured ?? 55), 55);
    let value = percent(api.preferences?.get(preference, null), baseline);
    const depth = () => Math.min(.027, value / 3700);
    if (!api.ui?.window || !api.ui.menuButton) return depth;

    const win = api.ui.window({ id: 'textures-plus', title: 'Textures+', width: 320, height: 132 });
    win.body.innerHTML = `
        <style>
            .textures-plus-settings{box-sizing:border-box;padding:10px 12px;background:#f4f3f0;color:#24242a;font:13px Arial,sans-serif}
            .textures-plus-settings label{font-weight:bold}
            .textures-plus-settings div{display:flex;align-items:center;gap:8px}
            .textures-plus-settings input{flex:1;min-width:0;height:44px;margin:0;accent-color:#534590}
            .textures-plus-settings input:focus-visible{outline:2px solid #534590;outline-offset:2px}
            .textures-plus-settings output{min-width:42px;text-align:right;font-variant-numeric:tabular-nums}
            .textures-plus-settings p{margin:0;color:#4b4750}
            .textures-plus-settings p:empty{display:none}
        </style>
        <div class="textures-plus-settings">
            <label for="textures-plus-depth">Parallax strength</label>
            <div>
                <input id="textures-plus-depth" type="range" min="0" max="100" step="1">
                <output for="textures-plus-depth"></output>
            </div>
            <p role="status"></p>
        </div>`;
    const slider = win.body.querySelector('input');
    const output = win.body.querySelector('output');
    const status = win.body.querySelector('[role=status]');
    const showValue = () => {
        output.value = value === 0 ? 'Off' : value + '%';
        slider.setAttribute('aria-valuetext', output.value);
    };
    slider.value = value;
    showValue();
    slider.addEventListener('input', () => {
        value = slider.valueAsNumber;
        showValue();
    });
    slider.addEventListener('change', () => {
        try {
            api.preferences.set(preference, value === baseline ? null : value);
            status.textContent = '';
        } catch {
            status.textContent = 'Parallax updated. The setting could not be saved.';
        }
    });
    api.ui.menuButton({
        background: 'esc_textures_plus_a.bmp',
        hover: 'esc_textures_plus_b.bmp',
        down: 'esc_textures_plus_c.bmp',
        title: 'Textures+',
        onClick: () => win.toggle(),
    });
    return depth;
}
