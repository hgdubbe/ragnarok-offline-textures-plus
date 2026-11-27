// .rsw: the world on the ground -- models, lights, sounds, effects, the
// global light and (before 2.6) the water.
//
// Read as roBrowser's Loaders/World.js reads it, keeping every field (and the
// padding of fixed-width names) so an unchanged map writes back byte for
// byte. Positions stay in file units: the renderer divides by 5 and moves the
// origin to the map's corner, as roBrowser's createInstance does.
//
// After the objects, 2.1+ files end in a quadtree of bounding boxes the
// official client culls with; roBrowser and rAthena ignore it. It is kept as
// read, and rebuilt (quadtree()) when the ground or the models change.

import { Reader } from './binary.js';

export const OBJECT = { MODEL: 1, LIGHT: 2, SOUND: 3, EFFECT: 4 };

/** A water level that means no water: far below any ground. */


const v3 = r => [r.f32(), r.f32(), r.f32()];



export function readRsw(bytes) {
	const r = new Reader(bytes);
	const magic = r.str(4);
	if (magic !== 'GRSW') throw new Error(`not a .rsw file (starts "${magic}")`);
	const major = r.u8v(), minor = r.u8v();
	const version = major + minor / 10;
	const rsw = { version: [major, minor], buildNumber: 0, unknownByte: 0, files: {}, fileFields: {}, water: null, light: null, ground: null, objects: [], quadtree: null };
	if (version >= 2.5) rsw.buildNumber = r.i32();
	if (version >= 2.2) rsw.unknownByte = r.u8v();
	for (const key of ['ini', 'gnd', 'gat']) { rsw.fileFields[key] = r.field(40); rsw.files[key] = text(rsw.fileFields[key]); }
	if (version >= 1.4) { rsw.fileFields.src = r.field(40); rsw.files.src = text(rsw.fileFields.src); }

	if (version < 2.6) {
		const water = { level: 0, type: 0, waveHeight: 1, waveSpeed: 2, wavePitch: 50, animSpeed: 3 };
		if (version >= 1.3) water.level = r.f32();
		if (version >= 1.8) { water.type = r.i32(); water.waveHeight = r.f32(); water.waveSpeed = r.f32(); water.wavePitch = r.f32(); }
		if (version >= 1.9) water.animSpeed = r.i32();
		rsw.water = water;
	}
	const light = { longitude: 45, latitude: 45, diffuse: [1, 1, 1], ambient: [0.3, 0.3, 0.3], opacity: 1 };
	if (version >= 1.5) {
		light.longitude = r.i32(); light.latitude = r.i32();
		light.diffuse = v3(r); light.ambient = v3(r);
		if (version >= 1.7) light.opacity = r.f32();
	}
	rsw.light = light;
	if (version >= 1.6) rsw.ground = { top: r.i32(), bottom: r.i32(), left: r.i32(), right: r.i32() };
	if (version >= 2.7) {
		const n = r.i32();
		rsw.extra27 = r.bytes(4 * n);
	}

	const count = r.i32();
	for (let i = 0; i < count; i++) {
		const type = r.i32();
		if (type === OBJECT.MODEL) {
			const o = { type };
			if (version >= 1.3) {
				o.nameField = r.field(40); o.name = text(o.nameField);
				o.animType = r.i32(); o.animSpeed = r.f32(); o.blockType = r.i32();
			} else { o.name = ''; o.animType = 0; o.animSpeed = 1; o.blockType = 0; }
			if (version >= 2.6 && rsw.buildNumber >= 186) o.unknownByte = r.u8v();
			if (version >= 2.7) o.unknown27 = r.i32();
			o.fileField = r.field(80); o.file = text(o.fileField);
			o.nodeField = r.field(80); o.node = text(o.nodeField);
			o.position = v3(r); o.rotation = v3(r); o.scale = v3(r);
			rsw.objects.push(o);
		} else if (type === OBJECT.LIGHT) {
			const o = { type };
			o.nameField = r.field(80); o.name = text(o.nameField);
			o.position = v3(r);
			// Three colour channels. roBrowser reads them as integers; the
			// official tools write floats from 0 to 1. Kept as raw bits so
			// either survives, and read as floats when they look like floats.
			o.colorBits = [r.u32(), r.u32(), r.u32()];
			o.range = r.f32();
			rsw.objects.push(o);
		} else if (type === OBJECT.SOUND) {
			const o = { type };
			o.nameField = r.field(80); o.name = text(o.nameField);
			o.fileField = r.field(80); o.file = text(o.fileField);
			o.position = v3(r);
			o.volume = r.f32(); o.width = r.i32(); o.height = r.i32(); o.range = r.f32();
			o.cycle = version >= 2.0 ? r.f32() : 0;
			rsw.objects.push(o);
		} else if (type === OBJECT.EFFECT) {
			const o = { type };
			o.nameField = r.field(80); o.name = text(o.nameField);
			o.position = v3(r);
			o.id = r.i32(); o.delay = r.f32();
			o.param = [r.f32(), r.f32(), r.f32(), r.f32()];
			rsw.objects.push(o);
		} else {
			throw new Error(`unknown .rsw object type ${type} at object ${i}`);
		}
	}
	if (r.remaining) rsw.quadtree = r.bytes(r.remaining);
	return rsw;
}

function text(raw) {
	let s = '';
	for (const c of raw) { if (c === 0) break; s += String.fromCharCode(c); }
	return s;
}
