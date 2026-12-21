// Extract Tunisia's outline (Natural Earth 1:10m, public domain, via the world-atlas package) as lon/lat rings.
import { readFileSync, writeFileSync } from 'node:fs';
import { feature } from 'topojson-client';
const topo = JSON.parse(readFileSync('node_modules/world-atlas/countries-10m.json', 'utf8'));
const tn = feature(topo, topo.objects.countries).features.find(f => f.id === '788');
const polys = tn.geometry.type === 'Polygon' ? [tn.geometry.coordinates] : tn.geometry.coordinates;
const rings = polys.map(p => p[0].map(([x, y]) => [Math.round(x * 1e4) / 1e4, Math.round(y * 1e4) / 1e4]));
rings.sort((a, b) => b.length - a.length);
writeFileSync(process.argv[2], JSON.stringify({ name: tn.properties.name, source: 'Natural Earth 1:10m Admin 0 countries (public domain), via world-atlas 2', rings }));
console.log(tn.properties.name, 'rings', rings.map(r => r.length).join(','), 'bbox', Math.min(...rings.flat().map(p => p[0])), Math.max(...rings.flat().map(p => p[0])), Math.min(...rings.flat().map(p => p[1])), Math.max(...rings.flat().map(p => p[1])));
