import { readFileSync } from 'fs';
import vm from 'vm';
const code = readFileSync(new URL('../modules/journal.js', import.meta.url), 'utf8');
const monde = (fond, hote, passage = {}) => {
  const reserve = (store) => ({
      get: async (k) => Object.fromEntries([].concat(k).filter((x) => x in store).map((x) => [x, structuredClone(store[x])])),
      set: async (o) => { Object.assign(store, structuredClone(o)); },
      remove: async (k) => { for (const x of [].concat(k)) delete store[x]; } });
  const store = {}, recus = [], ecouteurs = [], envoyes = [];
  const chrome = {
    storage: { local: reserve(store), session: reserve(passage) },
    runtime: { getManifest: () => ({ version: '9.9' }), onMessage: { addListener: (f) => ecouteurs.push(f) },
      sendMessage: async (m) => { envoyes.push(m); },
      ...(hote ? { sendNativeMessage: async (_, m) => { if (hote.panne) throw Error('non'); recus.push(m); return { ok: true }; } } : {}) } };
  const g = { chrome, setTimeout, clearTimeout, Date, console, addEventListener() {} };
  if (fond) g.ServiceWorkerGlobalScope = class {};
  vm.createContext(g); vm.runInContext(code, g);
  return { g, store, recus, ecouteurs, envoyes };
};
const dort = (ms) => new Promise((r) => setTimeout(r, ms));
const ok = (c, t) => { console.log(c ? 'ok  ' : 'RATE', t); if (!c) process.exitCode = 1; };
const hote = { panne: true };
let m = monde(true, hote);
m.g.journal.ouvrir('essai');
m.g.journal.noter('saut', { de: 12.12345, url: 'https://a.b/c', x: 'va https://u:p@a.b/c?d vers moi@x.fr', ok: false, err: null });
m.g.journal.erreur('rate', { e: 1 }); await dort(50);
ok((await m.g.journal.lire()).length === 3, 'hôte absent : 3 lignes gardées');
hote.panne = false;
const m2 = monde(true, hote); Object.assign(m2.store, m.store);
m2.g.journal.ouvrir('essai'); await dort(50);
ok(m2.recus[0]?.lignes.length === 3 && !Object.keys(m2.store).length, 'hôte revenu : gardées envoyées, stockage vidé');
const d = m2.recus[0].lignes.find((l) => l.e === 'saut').d;
ok(d.de === 12.123 && d.url === '(caché)' && d.x === 'va https://a.b/… vers (e-mail)' && d.ok === false && d.err === null, 'nettoyage ' + JSON.stringify(d));
const passage = {};
const h = { };
for (let i = 0; i < 3; i++) { const e = monde(true, h, passage); e.g.journal.ouvrir('essai'); e.g.journal.noter('pas', { i }); e.g.journal.vider(); await dort(20); (h.tout ??= []).push(...e.recus.flatMap((r) => r.lignes)); }
ok(h.tout.length === 4 && new Set(h.tout.map((l) => l.s)).size === 1 && h.tout[0].s.length === 6, `réveils du service worker : ${h.tout.map((l) => l.e)}, une session`);
const p = monde(false);
for (let i = 0; i < 250; i++) p.g.journal.noter('pas', { i });
ok(p.envoyes.length === 2 && p.envoyes[0].journal.length === 100, 'page : paquets de 100');
await dort(1100);
ok(p.envoyes.length === 3 && p.envoyes[2].journal.length === 50, 'page : reste après 1 s');
const t = monde(true);
t.g.journal.ouvrir('tel');
for (let i = 0; i < 6000; i++) { t.g.journal.noter('n', { i }); if (i % 100 === 0) await dort(0); }
await t.g.journal.vider(); await t.g.journal.vider();
const l = await t.g.journal.lire();
ok(l.length <= 4100 && l.at(-1).d.i === 5999 && t.store['journal-index'].length <= 40, `téléphone : ${l.length} gardées, la dernière y est`);
const u = monde(true);
u.g.journal.ouvrir('tel');
for (let i = 0; i < 300; i++) { u.g.journal.noter('n', { i }); await u.g.journal.vider(); }
const lu = (await u.g.journal.lire()).filter((x) => x.e === 'n');
ok(lu.length === 300 && u.store['journal-index'].length < 5, `téléphone, une ligne par envoi : ${lu.length} gardées en ${u.store['journal-index'].length} paquets`);
const c0 = process.cpuUsage(); for (let i = 0; i < 10000; i++) p.g.journal.noter('vite', { i, a: 'texte court' });
const cpu = process.cpuUsage(c0);
console.log("coût :", ((cpu.user + cpu.system) / 10000).toFixed(1), "µs de processeur par ligne");
process.exit();
