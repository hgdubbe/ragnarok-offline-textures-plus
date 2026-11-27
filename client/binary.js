// Little-endian readers and writers for the map formats.
//
// Strings in RO files are fixed-width, NUL-padded CP949 bytes. They are kept
// here as "binary strings" -- one char per byte, 0..255 -- exactly as
// roBrowser's BinaryReader keeps them, so a name read and written back is the
// same bytes whatever its encoding. cp949.js turns one into text for showing.

export class Reader {
	constructor(buffer) {
		const u8 = buffer instanceof Uint8Array ? buffer : new Uint8Array(buffer);
		this.u8 = u8;
		this.view = new DataView(u8.buffer, u8.byteOffset, u8.byteLength);
		this.offset = 0;
		this.length = u8.byteLength;
	}
	get remaining() { return this.length - this.offset; }
	need(n) {
		if (this.offset + n > this.length) throw new Error(`unexpected end of file at byte ${this.offset} (wanted ${n} more)`);
	}
	u8v() { this.need(1); return this.view.getUint8(this.offset++); }
	i8() { this.need(1); return this.view.getInt8(this.offset++); }
	u16() { this.need(2); const v = this.view.getUint16(this.offset, true); this.offset += 2; return v; }
	i16() { this.need(2); const v = this.view.getInt16(this.offset, true); this.offset += 2; return v; }
	u32() { this.need(4); const v = this.view.getUint32(this.offset, true); this.offset += 4; return v; }
	i32() { this.need(4); const v = this.view.getInt32(this.offset, true); this.offset += 4; return v; }
	f32() { this.need(4); const v = this.view.getFloat32(this.offset, true); this.offset += 4; return v; }
	/** A fixed-width string, cut at the first NUL. */
	str(n) {
		this.need(n);
		let s = '';
		for (let i = 0; i < n; i++) {
			const c = this.u8[this.offset + i];
			if (c === 0) break;
			s += String.fromCharCode(c);
		}
		this.offset += n;
		return s;
	}
	/** A fixed-width field kept whole, padding included, for byte-exact rewrites. */
	field(n) {
		this.need(n);
		const raw = this.u8.slice(this.offset, this.offset + n);
		this.offset += n;
		return raw;
	}
	bytes(n) {
		this.need(n);
		const out = this.u8.slice(this.offset, this.offset + n);
		this.offset += n;
		return out;
	}
	f32s(n) {
		const out = new Float32Array(n);
		for (let i = 0; i < n; i++) out[i] = this.f32();
		return out;
	}
}
