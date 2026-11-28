// Based on Ragnarok Offline tools/map-editor/lib/image.js.
export function decodeTga(u8) {
	if(u8.length<18||u8[1]!==0)throw new Error('Invalid TGA header');
	const idLength = u8[0], type = u8[2];
	const width = u8[12] | (u8[13] << 8), height = u8[14] | (u8[15] << 8);
	const bpp = u8[16], descriptor = u8[17];
	if (type !== 2 && type !== 10) throw new Error(`TGA type ${type} is not supported`);
	if (bpp !== 24 && bpp !== 32) throw new Error(`${bpp}-bit TGA is not supported`);
	if(!width||!height||width*height>16_777_216)throw new Error('Invalid TGA dimensions');
	const px = bpp / 8;
	const raw = new Uint8Array(width * height * px);
	let p = 18 + idLength;
	if (type === 2) {
        if(p+raw.length>u8.length)throw new Error('Truncated TGA pixels');
        raw.set(u8.subarray(p,p+raw.length));
    }
	else {
		let o = 0;
		while (o < raw.length) {
			if(p>=u8.length)throw new Error('Truncated TGA packet');
			const head = u8[p++];
			const n = (head & 127) + 1;
			if(o+n*px>raw.length||p+(head&128?px:n*px)>u8.length)throw new Error('Invalid TGA packet');
			if (head & 128) { for (let i = 0; i < n; i++) { raw.set(u8.subarray(p, p + px), o); o += px; } p += px; }
			else { raw.set(u8.subarray(p, p + n * px), o); o += n * px; p += n * px; }
		}
	}
	const topDown = (descriptor & 0x20) !== 0;
	const data = new Uint8ClampedArray(width * height * 4);
	for (let y = 0; y < height; y++) {
		const sy = topDown ? y : height - 1 - y;
		for (let x = 0; x < width; x++) {
			const sx = descriptor & 0x10 ? width - 1 - x : x;
			const s = (sy * width + sx) * px, o = (y * width + x) * 4;
			data[o] = raw[s + 2]; data[o + 1] = raw[s + 1]; data[o + 2] = raw[s]; data[o + 3] = px === 4 ? raw[s + 3] : 255;
		}
	}
	return { width, height, data };
}
