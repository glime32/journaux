// Essai de « journaux » sur de faux journaux : un jour normal, un jour avec bug. node tools/essai.mjs
import { execFileSync } from 'child_process';
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, readdirSync, rmSync } from 'fs';
import { tmpdir } from 'os';

const bin = new URL('../target/release/journaux', import.meta.url).pathname;
const base = mkdtempSync(`${tmpdir()}/essai-lecteur-`);
const faux = mkdtempSync(`${tmpdir()}/essai-faux-journald-`);
const maison = `${faux}/maison`;
mkdirSync(`${maison}/.config/journaux`, { recursive: true });
writeFileSync(`${maison}/.config/journaux/sources.conf`, 'service econome econome.service\n');
const env = { ...process.env, HOME: maison, JOURNAUX_DOSSIER: base, PATH: `${faux}:${process.env.PATH}` };
const lance = (...a) => {
  try {
    return execFileSync(bin, a, { env, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });
  } catch (e) {
    return `CODE ${e.status} ${e.stdout}${e.stderr}`;
  }
};
const p = (n, k = 2) => String(n).padStart(k, '0');
const iso = (d) => {
  const z = -d.getTimezoneOffset();
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}T${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}.${p(d.getMilliseconds(), 3)}${z < 0 ? '-' : '+'}${p(Math.abs(z) / 60)}:00`;
};
const jour = (n) => { const d = new Date(); d.setHours(0, 0, 0, 0); d.setDate(d.getDate() - n); return d; };
const ecrire = (appli, n, lignes) => {
  mkdirSync(`${base}/${appli}`, { recursive: true });
  writeFileSync(`${base}/${appli}/${iso(jour(n)).slice(0, 10)}.jsonl`, lignes.map((l) => JSON.stringify(l) + '\n').join(''));
};

const episodes = (n, version, bug) => {
  const l = [];
  for (let k = 0; k < 10; k++) {
    const t0 = jour(n).getTime() + (20 * 60 + k * 6) * 60000;
    const note = (s, e, d, niveau) => l.push({ t: iso(new Date(t0 + s * 1000)), a: 'essai', v: version, s: 'abc' + n, ...(niveau ? { n: niveau } : {}), e, d });
    note(0, 'lecture', { episode: k, lecteur: bug ? 'sibnet' : 'vidmoly' });
    note(1, 'prechargement', { ms: bug ? 5200 + k : 40 + k });
    if (!bug) note(2, 'suivant_pret', { episode: k + 1 });
    note(5, 'saut', { de: 12, a: 95, ms: 30 });
    if (bug && k % 2) note(6, 'saut_rate', { essais: 3, message: 'texte' }, 'erreur');
  }
  return l;
};
ecrire('essai', 2, episodes(2, '1.0', false));
ecrire('essai', 1, episodes(1, '1.1', true));

let rates = 0;
const ok = (c, t, sortie) => {
  console.log(c ? 'ok  ' : 'RATE', t);
  if (!c) { rates++; console.log(sortie); }
};
const j1 = iso(jour(1)).slice(0, 10), j2 = iso(jour(2)).slice(0, 10);

let s = lance('essai', '--hier', '--contre', 'avant-hier');
ok(/VERSION différente : A 1\.1, B 1\.0/.test(s), 'version', s);
ok(/SEULEMENT DANS A\n  E saut_rate  ×5/.test(s), 'événement nouveau, erreur', s);
ok(/MANQUE DANS A.*\n    suivant_pret  ×10/.test(s), 'événement qui manque', s);
ok(/prechargement\.ms  milieu 520\d contre 4\d/.test(s), 'durée', s);
ok(/lecture\.lecteur  A : sibnet 100 %  \|  B : vidmoly 100 %/.test(s), 'choix', s);
ok(!/saut\.ms|saut  \d/.test(s), 'rien sur ce qui n\'a pas changé', s);

s = lance('essai', '--bug', 'hier 20:07', '--normal', 'avant-hier 20:07', '--marge', '2');
ok(/^\+ .*E saut_rate/m.test(s) && /^- .*suivant_pret/m.test(s) && /^~ .*prechargement  ms 5201 \(B : 41\)/m.test(s), 'pas à pas', s);

s = lance('essai', '--hier', '--contre', 'hier');
ok(/Aucune différence nette/.test(s), 'un jour contre lui-même', s);
s = lance('essai', 'hier', '--erreurs');
ok(s.trim().split('\n').length === 5, 'seulement les erreurs', s);
s = lance('essai', '--le', `${j1} 20:00-20:10`, '--json');
ok(s.trim().split('\n').length === 7 && s.split('\n')[0].includes('"lecture"'), 'heures précises, JSON', s);
s = lance('essai');
ok(/rien pour aujourd'hui/.test(s) && s.includes(j1) && s.includes(j2), 'rien aujourd\'hui : jours gardés', s);
s = lance('essai', 'mardi');
ok(/CODE 2 .*période inconnue/s.test(s), 'période inconnue', s);

// Faux journalctl qui rend tout, même ce qu'on ne lui demande pas : un titre de page ne doit ressortir nulle part.
const TITRE = 'TITRE-SECRET';
const dit = (n, MESSAGE, plus) => JSON.stringify({ __REALTIME_TIMESTAMP: String((jour(n).getTime() + 60000 * (n ? 600 : 0) + 1000) * 1000), PRIORITY: '6', MESSAGE, ...plus });
const kwin = { SYSLOG_IDENTIFIER: 'kwin_wayland', _SYSTEMD_USER_UNIT: 'plasma-kwin_wayland.service' };
const service = (nom) => ({ SYSLOG_IDENTIFIER: nom, _SYSTEMD_USER_UNIT: `${nom}.service`, _PID: '42' });
const ligne = (o) => `js: JOURNAL ${JSON.stringify(o)}`;
writeFileSync(`${faux}/lignes`, [1, 0].flatMap((n) => [
  dit(n, `js: fenêtre ${TITRE} - Helium`, kwin),
  dit(n, `qml: ${TITRE}`, { SYSLOG_IDENTIFIER: 'plasmashell', _SYSTEMD_USER_UNIT: 'plasma-plasmashell.service' }),
  dit(n, ligne({ a: 'clavier-tablette', v: '1.0', e: 'ouvert', d: { ms: 38, cause: 'champ touché', titre: TITRE, fenetre: TITRE, avant: TITRE, apres: [TITRE], [TITRE]: 1 } }), kwin),
  dit(n, ligne({ a: 'clavier-tablette', e: TITRE, d: { ms: 1 } }), kwin),
  dit(n, ligne({ a: TITRE, e: 'ouvert', d: {} }), kwin),
  dit(n, ligne({ a: 'clavier-tablette', v: TITRE, s: TITRE, n: TITRE, e: 'ferme', d: TITRE }), kwin),
  dit(n, `laisse vert ${TITRE}`, service('tableau-fenetres')),
  dit(n, `${TITRE} ouvert`, service('fenetre-active')),
  dit(n, 'sur batterie : oui', service('econome')),
]).join('\n') + '\n');
writeFileSync(`${faux}/journalctl`, `#!/bin/sh\ncat ${faux}/lignes\n`, { mode: 0o755 });
const journal = (args, entree) => execFileSync(new URL('../target/release/journal', import.meta.url).pathname, args, { env, input: entree });
journal(['essai-titre', 'onglet', `titre=${TITRE}`, `page_title=${TITRE}`, 'ms=3']);
const m = Buffer.from(JSON.stringify({ a: 'essai-titre', v: '1', lignes: [{ e: 'onglet', d: { titre: TITRE, ici: { caption: TITRE }, ms: 4 } }] }));
const taille = Buffer.alloc(4);
taille.writeUInt32LE(m.length);
journal(['chrome-extension://essai/'], Buffer.concat([taille, m]));

writeFileSync(`${base}/.importe`, j2);
s = lance('ranger');
const f = readdirSync(`${base}/essai`);
ok(f.length === 2 && f.every((x) => x.endsWith('.jsonl.zst')), 'rangement : compressés', s + f);
s = lance('essai', '--hier', '--contre', 'avant-hier');
ok(/saut_rate  ×5/.test(s), 'lecture après compression', s);
ok(readdirSync(base).join() === 'clavier-tablette,econome,essai,essai-titre'.split(',').sort().join() || readdirSync(base).filter((a) => !a.startsWith('.') && a !== 'journaux').sort().join() === 'clavier-tablette,econome,essai,essai-titre', 'journald : seulement les applis attendues', readdirSync(base).join());
s = lance('clavier-tablette', 'hier', '--json');
// le faux journalctl répond pareil aux deux demandes (services, bureau) : chaque ligne arrive deux fois
ok(new Set(s.trim().split('\n')).size === 2 &&/"d":\{"ms":38,"cause":"champ touché"\}/.test(s), 'ligne JOURNAL : champs connus gardés, le reste jeté', s);
const tout = [];
for (const a of readdirSync(base)) {
  if (a.startsWith('.')) continue;
  for (const f of readdirSync(`${base}/${a}`)) tout.push(`${a}/${f}`, execFileSync('zstd', ['-dcqf', `${base}/${a}/${f}`], { encoding: 'utf8' }));
}
for (const args of [[], ['clavier-tablette'], ['clavier-tablette', 'hier'], ['clavier-tablette', '--hier', '--contre', 'auj'], ['clavier-tablette', '--bug', 'hier 10:00', '--normal', 'auj 00:00'], ['tableau-fenetres'], ['fenetre-active', 'hier'], ['kwin_wayland'], ['essai-titre', '--json']]) tout.push(lance(...args));
ok(tout.length > 12 && !tout.join('\n').toLowerCase().includes(TITRE.toLowerCase()), `faux titre de page : absent des ${tout.length} fichiers et affichages`, tout.filter((t) => t.toLowerCase().includes(TITRE.toLowerCase())).join('\n---\n'));

// Faux téléphone qui se tait au 2e fichier sur 5.
const surTel = (n) => `/storage/0000-0000/Android/data/org.exemple.essai/files/journaux/essai-tel/2026-01-0${n}.jsonl`;
writeFileSync(`${faux}/adb`, `#!/bin/sh
case "$*" in
*devices*) echo "faux device model:Essai_1" ;;
*shell*) printf '%s\\n' ${[1, 2, 3, 4, 5].map((n) => `"3 ${surTel(n)}"`).join(' ')} ;;
*pull*01.jsonl*) for f; do :; done; echo '{}' > "$f" ;;
*pull*) for f; do :; done; echo coupé > "$f"; exec sleep 100 ;;
esac
`, { mode: 0o755 });
const debut = Date.now();
s = execFileSync(bin, ['tel'], { env, encoding: 'utf8' });
if (/adb ne tourne pas/.test(s)) console.log('saut  téléphone qui se tait : adb ne tourne pas ici');
else {
  const duree = (Date.now() - debut) / 1000;
  ok(duree < 25 && readdirSync(`${base}/@essai-1/essai-tel`).filter((f) => f.endsWith('.jsonl')).join() === '2026-01-01.jsonl', `téléphone qui se tait : arrêt en ${duree.toFixed(0)} s, fichier coupé pas gardé`, s);
}

if (!rates) for (const d of [base, faux]) rmSync(d, { recursive: true });
console.log(rates ? `${rates} ratés, dossier gardé : ${base}` : 'tout est bon');
process.exit(rates ? 1 : 0);
